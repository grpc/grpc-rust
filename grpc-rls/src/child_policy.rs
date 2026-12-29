/*
 *
 * Copyright 2026 gRPC authors.
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to
 * deal in the Software without restriction, including without limitation the
 * rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
 * sell copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 * FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
 * IN THE SOFTWARE.
 *
 */

//! The child policies of the RLS LB policy.
//!
//! [`ChildPolicyMap`] owns one child policy per RLS target. Cache entries, and
//! the policy itself for the default target, hold a [`ChildStateRef`] for each
//! target they route to, which gives them the child's latest picker and keeps
//! the child in the map.
//!
//! In this module, the LB policy's lock is the mutex that guards the data cache
//! and the other state that the LB policy shares with its pickers. It doesn't
//! guard the [`ChildPolicyMap`], which only the LB policy's work loop uses.

use std::collections::BTreeMap;
use std::mem;
use std::sync::Arc;
use std::sync::Mutex;

use grpc::__unstable::client::load_balancing::ChannelController;
use grpc::__unstable::client::load_balancing::FailingPicker;
use grpc::__unstable::client::load_balancing::LbPolicyOptions;
use grpc::__unstable::client::load_balancing::LbState;
use grpc::__unstable::client::load_balancing::WorkData;
use grpc::__unstable::client::load_balancing::child_manager::Child;
use grpc::__unstable::client::load_balancing::graceful_switch::GracefulSwitchLbConfig;
use grpc::__unstable::client::load_balancing::graceful_switch::GracefulSwitchPolicy;
use grpc::__unstable::client::name_resolution::ResolverUpdate;
use grpc::client::ConnectivityState;

use crate::config::ChildPolicyConfig;

/// A counted reference to the latest state of the child policy for an RLS
/// target. Held by cache entries, and by the LB policy for the default target.
///
/// This doesn't give access to the child policy, which [`ChildPolicyMap`]
/// owns, but the map keeps the child for as long as a reference exists.
///
/// Intentionally not `Clone`: only [`ChildPolicyMap::get_or_create`] hands out
/// new references. A picker borrows the reference from the cache and copies
/// the [`LbState`] via [`Self::state`]. Keeping a counted reference past the
/// cache lock could prevent the work loop from removing an unused child.
///
/// Dropping a reference never drops the child policy, so it is safe while
/// holding the LB policy's lock. Call [`ChildPolicyMap::remove_unreferenced`]
/// afterwards.
#[derive(Debug)]
pub(crate) struct ChildStateRef(Arc<ChildState>);

impl ChildStateRef {
    /// Returns the RLS target.
    pub(crate) fn target(&self) -> &str {
        &self.0.target
    }

    /// Returns the connectivity state and picker to use for picks.
    pub(crate) fn state(&self) -> LbState {
        self.0.state.lock().unwrap().clone()
    }
}

/// The part of a child policy that is shared with pickers.
///
/// The methods that change it are private, because [`ChildPolicyMap::updated`]
/// must be set when it changes. Otherwise the LB policy wouldn't know to
/// publish a new picker.
#[derive(Debug)]
struct ChildState {
    target: Arc<str>,
    /// Never held while calling a child policy or a picker.
    state: Mutex<LbState>,
}

impl ChildState {
    fn new(target: &str) -> Self {
        Self {
            target: target.into(),
            state: Mutex::new(LbState::initial()),
        }
    }

    /// Records a state reported by the child policy, and returns true, unless
    /// it is CONNECTING after TRANSIENT_FAILURE. Then the failing picker is
    /// kept, so that RPCs fail instead of being queued while a child that can't
    /// connect alternates between the two states.
    fn record(&self, new: LbState) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.connectivity_state == ConnectivityState::TransientFailure
            && new.connectivity_state == ConnectivityState::Connecting
        {
            return false;
        }
        let old = mem::replace(&mut *state, new);
        // Unlock before dropping the old picker, which can run arbitrary code.
        drop(state);
        drop(old);
        true
    }

    /// Goes back to the initial state, for a new child policy that replaces an
    /// invalid config. Unlike with [`Self::record`], this clears
    /// TRANSIENT_FAILURE, because that was the config error, not a failure of the
    /// new child policy.
    fn reset(&self) {
        *self.state.lock().unwrap() = LbState::initial();
    }
}

/// The child policy for one RLS target.
#[derive(Debug)]
struct ChildPolicyWrapper {
    shared: Arc<ChildState>,
    /// `None` while the config for this target is invalid. `shared` then holds
    /// a picker that fails RPCs with the config error.
    policy: Option<Child<GracefulSwitchPolicy>>,
}

impl ChildPolicyWrapper {
    fn new(target: &str) -> Self {
        Self {
            shared: Arc::new(ChildState::new(target)),
            policy: None,
        }
    }

    /// Sends `update` to the child policy with `config` for this target. Builds
    /// the child policy first if there is none, using `options`.
    ///
    /// Returns the child policy's error if it rejects the update. An invalid
    /// config isn't an error: it drops the child policy, and RPCs to this
    /// target fail until there is a valid one.
    fn update(
        &mut self,
        update: ResolverUpdate,
        config: &ChildPolicyConfig,
        options: &LbPolicyOptions,
        channel_controller: &mut dyn ChannelController,
    ) -> Result<(), String> {
        let parsed = match config.parse_for_target(&self.shared.target) {
            Ok(parsed) => parsed,
            Err(err) => {
                self.policy = None;
                let error = format!(
                    "invalid child policy config for RLS target {:?}: {err}",
                    self.shared.target
                );
                self.shared.record(LbState {
                    connectivity_state: ConnectivityState::TransientFailure,
                    picker: Arc::new(FailingPicker { error }),
                });
                return Ok(());
            }
        };

        let policy = self.policy.get_or_insert_with(|| {
            // After an invalid config, queue RPCs until the new child policy
            // reports a state, rather than failing them with the old error.
            self.shared.reset();
            let options = LbPolicyOptions {
                work_scheduler: options.work_scheduler.clone(),
                runtime: options.runtime.clone(),
            };
            Child::from_fn("graceful_switch", options, |options| {
                GracefulSwitchPolicy::new(options.runtime, options.work_scheduler)
            })
        });
        let config = GracefulSwitchLbConfig::new(parsed.builder, parsed.config);
        let result = policy.resolver_update(update, &config, channel_controller);
        self.record_state();
        result
    }

    /// Records the state of the child policy if it reported one, and returns
    /// whether that changed the state or picker. Called after every call into
    /// the child policy.
    fn record_state(&mut self) -> bool {
        self.policy.as_mut().is_some_and(|policy| {
            policy.take_updated() && self.shared.record(policy.state().clone())
        })
    }
}

/// The child policies of the RLS LB policy, keyed by RLS target.
///
/// Only used on the LB policy's work loop, and without holding the LB policy's
/// lock, because its methods call into child policies or drop them. Pickers get
/// the state of a child through a [`ChildStateRef`].
///
/// Pickers reported by child policies aren't forwarded to the channel. The LB
/// policy should publish its own picker, with [`aggregate_state`], whenever
/// [`take_updated`] returns true.
///
/// [`aggregate_state`]: Self::aggregate_state
/// [`take_updated`]: Self::take_updated
#[derive(Debug)]
pub(crate) struct ChildPolicyMap {
    /// Ordered, so that children are updated and errors are reported in a
    /// predictable order.
    children: BTreeMap<Arc<str>, ChildPolicyWrapper>,
    config: ChildPolicyConfig,
    /// Sent to new children. The latest resolver update, but with the endpoints
    /// of the last update that had any, if the latest one had an error.
    latest_update: ResolverUpdate,
    /// See [`ChildPolicyMap::take_updated`].
    updated: bool,
    /// Used to build child policies.
    options: LbPolicyOptions,
}

impl ChildPolicyMap {
    /// Creates a map without children. New children get `update` and `config`,
    /// until [`ChildPolicyMap::update`] replaces them.
    pub(crate) fn new(
        options: LbPolicyOptions,
        update: ResolverUpdate,
        config: ChildPolicyConfig,
    ) -> Self {
        Self {
            children: BTreeMap::new(),
            config,
            latest_update: update,
            updated: false,
            options,
        }
    }

    /// Returns a reference to the state of the child for `target`, creating
    /// the child if there is none.
    pub(crate) fn get_or_create(
        &mut self,
        target: &str,
        channel_controller: &mut dyn ChannelController,
    ) -> ChildStateRef {
        if let Some(child) = self.children.get(target) {
            return ChildStateRef(child.shared.clone());
        }
        let mut child = ChildPolicyWrapper::new(target);
        let result = child.update(
            self.latest_update.clone(),
            &self.config,
            &self.options,
            channel_controller,
        );
        if result.is_err() {
            // There is no resolver update to return the error for, so ask for
            // a new one instead.
            channel_controller.request_resolution();
        }
        let state = ChildStateRef(child.shared.clone());
        self.children.insert(child.shared.target.clone(), child);
        self.updated = true;
        state
    }

    /// Sends `update` and `config` to every child, and uses them for new ones.
    ///
    /// If `update` has an error instead of endpoints, existing children get the
    /// error, and new children get the last endpoints.
    ///
    /// Returns the errors of all children that reject the update.
    pub(crate) fn update(
        &mut self,
        update: ResolverUpdate,
        config: ChildPolicyConfig,
        channel_controller: &mut dyn ChannelController,
    ) -> Result<(), String> {
        self.updated = true;
        self.config = config;
        self.latest_update = if update.endpoints.is_ok() {
            update.clone()
        } else {
            update.with_endpoints(self.latest_update.endpoints.clone())
        };

        let mut errors = Vec::new();
        for (target, child) in &mut self.children {
            let result = child.update(
                update.clone(),
                &self.config,
                &self.options,
                channel_controller,
            );
            if let Err(err) = result {
                errors.push(format!("target {target:?}: {err}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    /// Passes `data` to the child that scheduled it, or drops it if that child
    /// has been removed.
    ///
    /// The LB policy must handle its own work items first: `data` must have
    /// been scheduled by a child.
    pub(crate) fn work(
        &mut self,
        mut data: WorkData,
        channel_controller: &mut dyn ChannelController,
    ) {
        for child in self.children.values_mut() {
            let Some(policy) = &mut child.policy else {
                continue;
            };
            match policy.try_work(data, channel_controller) {
                Ok(()) => {
                    self.updated |= child.record_state();
                    return;
                }
                Err(unclaimed) => data = unclaimed,
            }
        }
    }

    /// Asks every child to leave IDLE.
    pub(crate) fn exit_idle(&mut self, channel_controller: &mut dyn ChannelController) {
        for child in self.children.values_mut() {
            if let Some(policy) = &mut child.policy {
                policy.exit_idle(channel_controller);
                self.updated |= child.record_state();
            }
        }
    }

    /// Removes the children that no [`ChildStateRef`] refers to.
    ///
    /// Dropping a reference doesn't remove its child, so the LB policy must call
    /// this after it may have dropped any: when cache entries are removed or
    /// their targets replaced, and when the default target changes.
    pub(crate) fn remove_unreferenced(&mut self) {
        let len = self.children.len();
        // A child whose only reference is the map's can't gain another one
        // here, because only `get_or_create` could add it.
        self.children
            .retain(|_, child| Arc::strong_count(&child.shared) > 1);
        self.updated |= self.children.len() != len;
    }

    /// Returns the connectivity state to report to the channel: the first of
    /// READY, CONNECTING, IDLE and TRANSIENT_FAILURE that a child is in, or
    /// IDLE if there are no children.
    pub(crate) fn aggregate_state(&self) -> ConnectivityState {
        self.children
            .values()
            .map(|child| child.shared.state.lock().unwrap().connectivity_state)
            .min_by_key(|state| match state {
                ConnectivityState::Ready => 0,
                ConnectivityState::Connecting => 1,
                ConnectivityState::Idle => 2,
                ConnectivityState::TransientFailure => 3,
            })
            .unwrap_or(ConnectivityState::Idle)
    }

    /// Returns true if the state or picker of a child changed, a child was added
    /// or removed, or [`ChildPolicyMap::update`] was called, since the last
    /// call.
    ///
    /// This doesn't cover the data cache: the LB policy must also publish a new
    /// picker when a cache change can affect queued RPCs.
    pub(crate) fn take_updated(&mut self) -> bool {
        mem::take(&mut self.updated)
    }
}

#[cfg(test)]
mod tests {
    use grpc::__unstable::client::load_balancing::GLOBAL_LB_REGISTRY;
    use grpc::__unstable::client::load_balancing::LbConfigJson;
    use grpc::__unstable::client::load_balancing::LbPolicy;
    use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
    use grpc::__unstable::client::load_balancing::Pick;
    use grpc::__unstable::client::load_balancing::PickOptions;
    use grpc::__unstable::client::load_balancing::PickResult;
    use grpc::__unstable::client::load_balancing::Picker;
    use grpc::__unstable::client::load_balancing::QueuingPicker;
    use grpc::__unstable::client::load_balancing::WorkScheduler;
    use grpc::__unstable::client::load_balancing::subchannel::Subchannel;
    use grpc::__unstable::client::load_balancing::subchannel::SubchannelState;
    use grpc::__unstable::client::load_balancing::subchannel::SubchannelUpdate;
    use grpc::__unstable::client::load_balancing::test_utils::TestEnv;
    use grpc::__unstable::client::load_balancing::test_utils::new_request_headers;
    use grpc::__unstable::client::load_balancing::test_utils::schedule_subchannel_update;
    use grpc::__unstable::client::load_balancing::test_utils::test_address;
    use grpc::__unstable::client::name_resolution::Endpoint;
    use grpc::__unstable::client::name_resolution::ResolverUpdateAttributes;
    use grpc::client::CallOptions;
    use grpc::metadata::MetadataMap;
    use grpc::rt::test_runtime;
    use serde::Deserialize;
    use serde_json::Value;
    use serde_json::json;

    use super::*;
    use crate::config::RlsLbConfig;

    /// Names of the child policies registered by [`child_config`].
    const CHILD_POLICY: &str = "rls_child_policy_test";
    const OTHER_CHILD_POLICY: &str = "rls_child_policy_test_other";

    /// Config of [`TestChild`].
    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TestChildConfig {
        target: String,
        /// The config is invalid if `target` is this.
        invalid_target: Option<String>,
    }

    /// Added to the subchannel addresses of a [`TestChild`] if present.
    #[derive(Debug)]
    struct TestAttribute(&'static str);

    #[derive(Debug)]
    struct TestChildBuilder(&'static str);

    impl LbPolicyBuilder for TestChildBuilder {
        type LbPolicy = TestChild;

        fn build(&self, options: LbPolicyOptions) -> TestChild {
            TestChild {
                work_scheduler: options.work_scheduler,
                subchannels: Vec::new(),
            }
        }

        fn name(&self) -> &'static str {
            self.0
        }

        fn parse_config(&self, config: &LbConfigJson) -> Result<TestChildConfig, String> {
            let config: TestChildConfig = config.convert_to().map_err(|err| err.to_string())?;
            if config.invalid_target.as_ref() == Some(&config.target) {
                return Err("rejected target".to_string());
            }
            Ok(config)
        }
    }

    /// A child policy that creates a subchannel for each address, named
    /// `<target>/<address>`, and reports the state of any subchannel as its own.
    /// Rejects updates without endpoints.
    #[derive(Debug)]
    struct TestChild {
        work_scheduler: Arc<dyn WorkScheduler>,
        subchannels: Vec<Arc<dyn Subchannel>>,
    }

    impl LbPolicy for TestChild {
        type LbConfig = TestChildConfig;

        fn resolver_update(
            &mut self,
            update: ResolverUpdate,
            config: &TestChildConfig,
            channel_controller: &mut dyn ChannelController,
        ) -> Result<(), String> {
            let suffix = match update.attributes.get::<TestAttribute>() {
                Some(TestAttribute(value)) => format!("/{value}"),
                None => String::new(),
            };
            self.subchannels = update
                .endpoints?
                .iter()
                .flat_map(|endpoint| &endpoint.addresses)
                .map(|address| {
                    let address = test_address(format!("{}/{address}{suffix}", config.target));
                    channel_controller
                        .new_subchannel(&address, self.work_scheduler.clone())
                        .0
                })
                .collect();
            Ok(())
        }

        fn work(&mut self, data: Option<WorkData>, channel_controller: &mut dyn ChannelController) {
            let SubchannelUpdate {
                subchannel, state, ..
            } = data.unwrap().downcast().unwrap();
            let picker: Arc<dyn Picker> = match state.connectivity_state {
                ConnectivityState::Ready => Arc::new(ReadyPicker(subchannel)),
                ConnectivityState::TransientFailure => Arc::new(FailingPicker {
                    error: state.last_connection_error.unwrap(),
                }),
                ConnectivityState::Connecting | ConnectivityState::Idle => Arc::new(QueuingPicker),
            };
            channel_controller.update_picker(LbState {
                connectivity_state: state.connectivity_state,
                picker,
            });
        }

        fn exit_idle(&mut self, _channel_controller: &mut dyn ChannelController) {
            for subchannel in &self.subchannels {
                subchannel.connect();
            }
        }
    }

    #[derive(Debug)]
    struct ReadyPicker(Arc<dyn Subchannel>);

    impl Picker for ReadyPicker {
        fn pick(&self, _options: PickOptions<'_>) -> PickResult {
            PickResult::Pick(Pick {
                subchannel: self.0.clone(),
                metadata: MetadataMap::new(),
                on_complete: None,
            })
        }
    }

    /// Returns a config for the child policy `name`, which must be one of the
    /// test policies, with `fields` as its static config.
    fn child_config(name: &str, fields: Value) -> ChildPolicyConfig {
        GLOBAL_LB_REGISTRY.add_builder(TestChildBuilder(CHILD_POLICY));
        GLOBAL_LB_REGISTRY.add_builder(TestChildBuilder(OTHER_CHILD_POLICY));
        let config: RlsLbConfig = serde_json::from_value(json!({
            "routeLookupConfig": {
                "grpcKeybuilders": [{ "names": [{ "service": "test.Service" }] }],
                "lookupService": "dns:///rls.example.com",
                "cacheSizeBytes": 1000,
            },
            "childPolicy": [{ name: fields }],
            "childPolicyConfigTargetFieldName": "target",
        }))
        .unwrap();
        config.child_policy
    }

    fn default_config() -> ChildPolicyConfig {
        child_config(CHILD_POLICY, json!({}))
    }

    /// Returns a config that is invalid for `target`.
    fn config_rejecting(target: &str) -> ChildPolicyConfig {
        child_config(CHILD_POLICY, json!({ "invalidTarget": target }))
    }

    /// Returns a resolver update with one endpoint, at `address`.
    fn update_with(address: &str) -> ResolverUpdate {
        let mut endpoint = Endpoint::default();
        endpoint.addresses = vec![test_address(address)];
        ResolverUpdate::default().with_endpoints(Ok(vec![endpoint]))
    }

    fn update_with_error(error: &str) -> ResolverUpdate {
        ResolverUpdate::default().with_endpoints(Err(error.to_string()))
    }

    type Env = TestEnv<ChildPolicyMap>;

    /// Returns a map without children, with the default config and a resolver
    /// update that has the address `addr`.
    fn new_env() -> Env {
        new_env_with(update_with("addr"), default_config())
    }

    fn new_env_with(update: ResolverUpdate, config: ChildPolicyConfig) -> Env {
        TestEnv::new(|work_scheduler| {
            let options = LbPolicyOptions {
                work_scheduler,
                runtime: test_runtime(),
            };
            ChildPolicyMap::new(options, update, config)
        })
    }

    fn get_or_create(env: &mut Env, target: &str) -> ChildStateRef {
        env.policy.get_or_create(target, &mut env.tcc)
    }

    /// Creates the child for `target`, and returns its state and subchannel.
    fn create_child(env: &mut Env, target: &str) -> (ChildStateRef, Arc<dyn Subchannel>) {
        let child = get_or_create(env, target);
        let subchannel = env.expect_new_subchannel_for(&format!("{target}/addr"));
        (child, subchannel)
    }

    /// Changes the state of `subchannel`, and delivers it to the map.
    fn set_state(env: &mut Env, subchannel: &Arc<dyn Subchannel>, state: SubchannelState) {
        schedule_subchannel_update(subchannel, state);
        let data = env.expect_schedule_work().unwrap();
        env.policy.work(data, &mut env.tcc);
    }

    /// Like [`set_state`], with TRANSIENT_FAILURE.
    fn fail(env: &mut Env, subchannel: &Arc<dyn Subchannel>, error: &str) {
        set_state(env, subchannel, SubchannelState::transient_failure(error));
    }

    fn pick(child: &ChildStateRef) -> PickResult {
        child.state().picker.pick(PickOptions::new(
            &new_request_headers(),
            &CallOptions::new(),
        ))
    }

    fn assert_queues(child: &ChildStateRef, want: ConnectivityState) {
        assert_eq!(child.state().connectivity_state, want);
        assert!(matches!(pick(child), PickResult::Queue));
    }

    fn assert_picks(child: &ChildStateRef, subchannel: &Arc<dyn Subchannel>) {
        assert_eq!(child.state().connectivity_state, ConnectivityState::Ready);
        assert_eq!(&pick(child).unwrap_pick().subchannel, subchannel);
    }

    fn assert_fails(child: &ChildStateRef, error: &str) {
        assert_eq!(
            child.state().connectivity_state,
            ConnectivityState::TransientFailure
        );
        let PickResult::Fail(status) = pick(child) else {
            panic!("expected the pick to fail");
        };
        assert_eq!(status.message(), error);
    }

    #[test]
    fn references_to_a_target_share_a_child() {
        let mut env = new_env();
        let (first, subchannel) = create_child(&mut env, "a");
        assert_eq!(first.target(), "a");
        let second = get_or_create(&mut env, "a");
        // The child isn't created or updated again.
        env.expect_no_events();

        set_state(&mut env, &subchannel, SubchannelState::ready());
        assert_picks(&first, &subchannel);
        assert_picks(&second, &subchannel);
    }

    #[test]
    fn child_is_removed_after_its_last_reference() {
        let mut env = new_env();
        let (first, old_subchannel) = create_child(&mut env, "a");
        let second = get_or_create(&mut env, "a");
        let (_b, _) = create_child(&mut env, "b");
        assert!(env.policy.take_updated());

        drop(first);
        env.policy.remove_unreferenced();
        assert_eq!(env.policy.children.len(), 2);
        assert!(!env.policy.take_updated());

        drop(second);
        env.policy.remove_unreferenced();
        assert_eq!(env.policy.children.len(), 1);
        assert!(env.policy.take_updated());
        // The other child is still there, so it isn't created again.
        get_or_create(&mut env, "b");
        env.expect_no_events();

        // The target gets a new child, which doesn't get work of the old one.
        let (new, new_subchannel) = create_child(&mut env, "a");
        assert_ne!(&new_subchannel, &old_subchannel);
        set_state(&mut env, &old_subchannel, SubchannelState::ready());
        assert_queues(&new, ConnectivityState::Connecting);
    }

    #[test]
    fn work_is_passed_to_the_child_that_scheduled_it() {
        let mut env = new_env();
        let (a, _subchannel_a) = create_child(&mut env, "a");
        let (b, subchannel_b) = create_child(&mut env, "b");
        let (c, _subchannel_c) = create_child(&mut env, "c");

        set_state(&mut env, &subchannel_b, SubchannelState::ready());
        assert_queues(&a, ConnectivityState::Connecting);
        assert_picks(&b, &subchannel_b);
        assert_queues(&c, ConnectivityState::Connecting);
    }

    #[test]
    fn state_after_transient_failure() {
        // CONNECTING is ignored, along with its picker.
        let mut env = new_env();
        let (child, subchannel) = create_child(&mut env, "a");
        fail(&mut env, &subchannel, "first");
        assert_fails(&child, "first");
        assert!(env.policy.take_updated());
        set_state(&mut env, &subchannel, SubchannelState::connecting());
        assert_fails(&child, "first");
        assert!(!env.policy.take_updated());
        assert_eq!(
            env.policy.aggregate_state(),
            ConnectivityState::TransientFailure
        );

        // A new failure replaces the error, and CONNECTING is still ignored.
        fail(&mut env, &subchannel, "second");
        assert_fails(&child, "second");
        assert!(env.policy.take_updated());
        set_state(&mut env, &subchannel, SubchannelState::connecting());
        assert_fails(&child, "second");

        // READY and IDLE are not ignored, and CONNECTING isn't after them.
        for state in [SubchannelState::ready(), SubchannelState::idle()] {
            fail(&mut env, &subchannel, "again");
            set_state(&mut env, &subchannel, state.clone());
            assert_eq!(child.state().connectivity_state, state.connectivity_state);
            assert!(env.policy.take_updated());
            set_state(&mut env, &subchannel, SubchannelState::connecting());
            assert_queues(&child, ConnectivityState::Connecting);
        }
    }

    #[test]
    fn aggregate_state_cases() {
        let ready = SubchannelState::ready;
        let connecting = SubchannelState::connecting;
        let idle = SubchannelState::idle;
        let failure = || SubchannelState::transient_failure("error");
        let cases = [
            (vec![], ConnectivityState::Idle),
            (
                vec![failure(), idle(), connecting(), ready()],
                ConnectivityState::Ready,
            ),
            (
                vec![failure(), idle(), connecting()],
                ConnectivityState::Connecting,
            ),
            (vec![failure(), idle()], ConnectivityState::Idle),
            (
                vec![failure(), failure()],
                ConnectivityState::TransientFailure,
            ),
        ];
        for (states, want) in cases {
            let mut env = new_env();
            let mut children = Vec::new();
            for (i, state) in states.iter().enumerate() {
                let (child, subchannel) = create_child(&mut env, &format!("target{i}"));
                set_state(&mut env, &subchannel, state.clone());
                children.push(child);
            }
            assert_eq!(env.policy.aggregate_state(), want, "states: {states:?}");
        }
    }

    #[test]
    fn invalid_config_fails_only_its_target() {
        const ERROR: &str = "invalid child policy config for RLS target \"bad\": rejected target";

        let mut env = new_env_with(update_with("addr"), config_rejecting("bad"));
        let bad = get_or_create(&mut env, "bad");
        // No child policy was built, and the error isn't one that a new
        // resolver update could fix.
        env.expect_no_events();
        assert_fails(&bad, ERROR);
        let (good, _) = create_child(&mut env, "good");
        assert_queues(&good, ConnectivityState::Connecting);
        env.policy.exit_idle(&mut env.tcc);
        env.expect_connect_to("good/addr");
        env.expect_no_events();

        // A valid config builds the child policy. RPCs are queued until it
        // reports a state.
        env.policy.take_updated();
        env.policy
            .update(update_with("addr"), default_config(), &mut env.tcc)
            .unwrap();
        let subchannel = env.expect_new_subchannel_for("bad/addr");
        env.expect_new_subchannel_for("good/addr");
        assert!(env.policy.take_updated());
        assert_queues(&bad, ConnectivityState::Connecting);
        set_state(&mut env, &subchannel, SubchannelState::ready());
        assert_picks(&bad, &subchannel);

        // An invalid config drops the child policy, even if it was READY.
        env.policy.take_updated();
        env.policy
            .update(update_with("addr"), config_rejecting("bad"), &mut env.tcc)
            .unwrap();
        env.expect_new_subchannel_for("good/addr");
        env.expect_no_events();
        assert!(env.policy.take_updated());
        assert_fails(&bad, ERROR);
        set_state(&mut env, &subchannel, SubchannelState::ready());
        assert_fails(&bad, ERROR);
    }

    #[test]
    fn update_reaches_existing_and_new_children() {
        let mut env = new_env();
        let _a = create_child(&mut env, "a");
        let _b = create_child(&mut env, "b");

        let mut update = update_with("new");
        update.attributes = ResolverUpdateAttributes::new().add(TestAttribute("attribute"));
        env.policy
            .update(update, default_config(), &mut env.tcc)
            .unwrap();
        env.expect_new_subchannels(&["a/new/attribute", "b/new/attribute"]);

        let _c = get_or_create(&mut env, "c");
        env.expect_new_subchannel_for("c/new/attribute");
        env.expect_no_events();
    }

    #[test]
    fn resolver_error_reaches_only_existing_children() {
        let mut env = new_env();
        let _a = create_child(&mut env, "a");
        let _b = create_child(&mut env, "b");

        let result = env.policy.update(
            update_with_error("no such host"),
            default_config(),
            &mut env.tcc,
        );
        assert_eq!(
            result,
            Err("target \"a\": no such host; target \"b\": no such host".to_string())
        );
        env.expect_no_events();

        // A new child gets the last endpoints.
        let _c = create_child(&mut env, "c");
        env.expect_no_events();
    }

    #[test]
    fn new_child_that_rejects_the_update_requests_resolution() {
        // There are no earlier endpoints to use.
        let mut env = new_env_with(update_with_error("no such host"), default_config());
        let child = get_or_create(&mut env, "a");
        env.expect_request_resolution();
        env.expect_no_events();
        assert_queues(&child, ConnectivityState::Connecting);

        // The child gets the next update.
        env.policy
            .update(update_with("addr"), default_config(), &mut env.tcc)
            .unwrap();
        env.expect_new_subchannel_for("a/addr");
    }

    #[test]
    fn child_policy_change_keeps_the_old_child_until_the_new_one_is_ready() {
        let mut env = new_env();
        let (child, old_subchannel) = create_child(&mut env, "a");
        set_state(&mut env, &old_subchannel, SubchannelState::ready());

        env.policy
            .update(
                update_with("addr"),
                child_config(OTHER_CHILD_POLICY, json!({})),
                &mut env.tcc,
            )
            .unwrap();
        let new_subchannel = env.expect_new_subchannel_for("a/addr");
        assert_picks(&child, &old_subchannel);
        set_state(&mut env, &new_subchannel, SubchannelState::connecting());
        assert_picks(&child, &old_subchannel);
        set_state(&mut env, &new_subchannel, SubchannelState::ready());
        assert_picks(&child, &new_subchannel);
    }

    #[test]
    fn exit_idle_reaches_every_child() {
        let mut env = new_env();
        let _a = create_child(&mut env, "a");
        let _b = create_child(&mut env, "b");
        env.policy.exit_idle(&mut env.tcc);
        env.expect_connect_to("a/addr");
        env.expect_connect_to("b/addr");
    }
}
