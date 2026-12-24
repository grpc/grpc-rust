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
//! The xDS resolver (gRFC A27, A28, A31).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::Weak;

use grpc::__unstable::client::name_resolution::ChannelController;
use grpc::__unstable::client::name_resolution::Resolver;
use grpc::__unstable::client::name_resolution::ResolverBuilder;
use grpc::__unstable::client::name_resolution::ResolverOptions;
use grpc::__unstable::client::name_resolution::ResolverUpdate;
use grpc::__unstable::client::name_resolution::Target;
use grpc::__unstable::client::name_resolution::WorkScheduler;
use grpc::__unstable::client::name_resolution::registry::global_registry;
use grpc::client::CallOptions;

use crate::bootstrap::BootstrapConfig;
use crate::bootstrap::BootstrapError;
use crate::client_pool::GLOBAL_XDS_CLIENT_POOL;
use crate::dependency_manager::ClusterSubscription;
use crate::dependency_manager::DependencyManagerOptions;
use crate::dependency_manager::XdsConfigUpdate;
use crate::dependency_manager::XdsConfigWatcher;
use crate::dependency_manager::XdsDependencyManager;
use crate::resolver::config_selector::ClusterInterceptor;
use crate::resolver::config_selector::SelectorRoute;
use crate::resolver::config_selector::XdsConfigSelector;
pub(crate) use crate::resolver::nop_resolver::NopResolver;
use crate::resolver::service_config::cds_cluster_manager_service_config;
use crate::resolver::service_config::cluster_child_name;
use crate::resource::RouteAction;
use crate::sampling::WeightedSamplerBuilder;
use crate::xds_config::XdsConfig;

mod config_selector;
mod nop_resolver;
mod service_config;

/// The bootstrap config, loaded from the environment the first time a
/// resolver is built and then shared by every xDS channel in the process. A
/// failure to load it is kept as well, so later channels report the same
/// error without reading the environment again.
static BOOTSTRAP: LazyLock<Result<BootstrapConfig, BootstrapError>> =
    LazyLock::new(BootstrapConfig::from_env);

/// Registers the xDS resolver, for the "xds" scheme, in the gRPC global
/// resolver registry.
// TODO: call this from the same place that calls
// `load_balancing::register()` for the LB policies named in the resolver's
// service config.
#[allow(dead_code, reason = "no caller yet.")]
pub(crate) fn reg() {
    global_registry().add_builder(Box::new(Builder));
}

struct Builder;

impl ResolverBuilder for Builder {
    fn build(&self, target: &Target, options: ResolverOptions) -> Box<dyn Resolver> {
        let lds_resource_name = match listener_resource_name(target) {
            Ok(name) => name.to_owned(),
            Err(err) => return NopResolver::new_with_err(err, options),
        };
        let bootstrap = match &*BOOTSTRAP {
            Ok(bootstrap) => bootstrap,
            Err(err) => {
                return NopResolver::new_with_err(
                    format!("xds: failed to load the bootstrap config: {err}"),
                    options,
                );
            }
        };
        // Channels with the same target share an xDS client.
        let xds_client = GLOBAL_XDS_CLIENT_POOL.get_or_create(
            &target.to_string(),
            bootstrap,
            options.runtime.clone(),
            None,
        );
        let node_id = bootstrap.node_id().map(Arc::from);
        Box::new(XdsResolver::new(options.work_scheduler, |watcher| {
            XdsDependencyManager::start(DependencyManagerOptions {
                xds_client,
                listener_name: lds_resource_name,
                data_plane_authority: options.authority,
                node_id,
                runtime: options.runtime,
                watcher,
            })
        }))
    }

    fn scheme(&self) -> &str {
        "xds"
    }

    fn is_valid_uri(&self, uri: &Target) -> bool {
        match listener_resource_name(uri) {
            Ok(_) => true,
            Err(err) => {
                eprintln!("{err}");
                false
            }
        }
    }
}

/// Returns the name of the Listener resource to watch for `target`: the
/// target path without its leading "/" (gRFC A27). The target's authority is
/// ignored.
fn listener_resource_name(target: &Target) -> Result<&str, String> {
    let path = target.path();
    let name = path.strip_prefix('/').unwrap_or(path);
    if name.is_empty() || name.ends_with('/') {
        return Err(format!(
            "xds: target {target} path does not contain a valid data plane authority"
        ));
    }
    Ok(name)
}

struct XdsResolver {
    /// Watches the xDS resources the channel depends on, and stores each
    /// `XdsConfig` update in `xds_config`. It holds the channel's xDS client,
    /// and stops when the resolver is dropped.
    dependency_manager: XdsDependencyManager,
    /// Clusters that must stay in the LB policy config, keyed by cluster name.
    /// Weak, so the map doesn't keep clusters in use. An entry lives until the
    /// last ref to its cluster is dropped and `work()` prunes it.
    active_clusters: HashMap<String, Weak<ClusterRef>>,
    /// The dependency manager's latest update that `work()` hasn't applied
    /// yet. Written by the dependency manager's task; `work()` takes it.
    xds_config: Arc<Mutex<Option<XdsConfigUpdate>>>,
    /// The config selector for the latest `XdsConfig`. `None` before the
    /// first one arrives and after an error.
    current_config_selector: Option<Arc<XdsConfigSelector>>,
    work_scheduler: Arc<dyn WorkScheduler>,
}

impl XdsResolver {
    /// Creates the resolver. `start_dependency_manager` starts the dependency
    /// manager that watches the channel's xDS resources and reports each
    /// `XdsConfig` update to the watcher it is given.
    fn new(
        work_scheduler: Arc<dyn WorkScheduler>,
        start_dependency_manager: impl FnOnce(Box<dyn XdsConfigWatcher>) -> XdsDependencyManager,
    ) -> Self {
        let xds_config = Arc::new(Mutex::new(None));
        let dependency_manager = start_dependency_manager(Box::new(DependencyManagerWatcher {
            xds_config: xds_config.clone(),
            work_scheduler: work_scheduler.clone(),
        }));
        Self {
            dependency_manager,
            active_clusters: HashMap::new(),
            xds_config,
            current_config_selector: None,
            work_scheduler,
        }
    }

    /// Returns a ref to cluster `name`, subscribing to the cluster if no live
    /// ref exists.
    fn get_or_create_cluster_ref(&mut self, name: &str) -> Arc<ClusterRef> {
        if let Some(cluster_ref) = self.active_clusters.get(name).and_then(Weak::upgrade) {
            return cluster_ref;
        }
        // Either the cluster is new, or its last ref was dropped (which
        // unsubscribed) and `work()` hasn't pruned it yet. Start a new ref,
        // replacing any dead entry.
        let cluster_ref = Arc::new(ClusterRef {
            _subscription: self
                .dependency_manager
                .subscriber()
                .subscribe_to_cluster(name),
            work_scheduler: self.work_scheduler.clone(),
        });
        self.active_clusters
            .insert(name.to_owned(), Arc::downgrade(&cluster_ref));
        cluster_ref
    }

    /// Returns a config selector for `xds_config`'s routes. It holds one ref
    /// to each cluster the routes can send RPCs to.
    fn new_config_selector(&mut self, xds_config: &XdsConfig) -> Arc<XdsConfigSelector> {
        // One interceptor per cluster, shared by every route that names it.
        let mut interceptors = HashMap::new();
        let sampler_builder = WeightedSamplerBuilder::default();
        let virtual_host_routes = &xds_config.virtual_host().routes;
        let mut routes = Vec::with_capacity(virtual_host_routes.len());
        for route in virtual_host_routes {
            // A route to a single cluster is a weighted route with one entry.
            let clusters: Vec<_> = match &route.action {
                RouteAction::Cluster(name) => {
                    vec![(self.cluster_interceptor(&mut interceptors, name), 1)]
                }
                RouteAction::WeightedClusters(clusters) => clusters
                    .iter()
                    .map(|c| {
                        let interceptor = self.cluster_interceptor(&mut interceptors, &c.name);
                        (interceptor, c.weight)
                    })
                    .collect(),
            };
            routes.push(SelectorRoute {
                route_match: route.route_match.clone(),
                clusters: sampler_builder.build(clusters),
            });
        }
        Arc::new(XdsConfigSelector::new(routes))
    }

    /// Returns the interceptor for cluster `name` from `interceptors`,
    /// creating it, and subscribing to the cluster if needed, if it isn't
    /// there yet.
    fn cluster_interceptor<'a>(
        &mut self,
        interceptors: &mut HashMap<&'a str, Arc<ClusterInterceptor>>,
        name: &'a str,
    ) -> Arc<ClusterInterceptor> {
        if let Some(interceptor) = interceptors.get(name) {
            return interceptor.clone();
        }
        let interceptor = Arc::new(ClusterInterceptor::new(
            &cluster_child_name(name),
            self.get_or_create_cluster_ref(name),
        ));
        interceptors.insert(name, interceptor.clone());
        interceptor
    }

    /// Removes the clusters whose last ref was dropped. Returns whether any
    /// cluster was removed.
    fn remove_unused_clusters(&mut self) -> bool {
        let num_clusters = self.active_clusters.len();
        // Dropping a dead `Weak` never runs `ClusterRef::drop`; that
        // already happened when its last ref was dropped.
        self.active_clusters
            .retain(|_, cluster_ref| cluster_ref.strong_count() > 0);
        self.active_clusters.len() != num_clusters
    }

    /// Sends the channel a service config for the active clusters, along with
    /// the current config selector. Does nothing without a current config
    /// selector, i.e. before the first `XdsConfig` and after an error.
    fn update_channel(&self, channel_controller: &mut dyn ChannelController) {
        let Some(config_selector) = &self.current_config_selector else {
            return;
        };
        let mut update = ResolverUpdate::default();
        update.service_config = channel_controller
            .parse_service_config(&self.service_config_json())
            .map(Some);
        // The channel falls back to its default config selector for updates
        // without one, so every update must carry the current selector.
        let update = update.with_config_selector(config_selector.clone());
        // The result is ignored: the channel applies the update, including its
        // config selector, even if the LB policy rejects it, and LB policies
        // request re-resolution themselves, which calls `resolve_now`.
        let _ = channel_controller.update(update);
    }

    /// Stops using the previous xDS resources (gRFC A74) and reports `error`
    /// to the channel: clears `current_config_selector`, prunes unused
    /// clusters, and sends an empty service config with `error` as the
    /// resolution note. The empty service config selects the default LB policy,
    /// which fails RPCs because there are no endpoints, adding `error` to their
    /// status. The update carries no config selector, so the channel goes back
    /// to its default one and drops the previous selector, which releases its
    /// clusters.
    fn report_error(&mut self, channel_controller: &mut dyn ChannelController, error: String) {
        self.current_config_selector = None;
        self.remove_unused_clusters();
        let mut update = ResolverUpdate::default();
        update.service_config = channel_controller.parse_service_config("{}").map(Some);
        update.resolution_note = Some(error);
        // See `update_channel` for why the result is ignored.
        let _ = channel_controller.update(update);
    }

    /// Returns the service config for the active clusters. See
    /// [`cds_cluster_manager_service_config`].
    fn service_config_json(&self) -> String {
        cds_cluster_manager_service_config(self.active_clusters.keys().map(String::as_str))
    }
}

/// Watches the resolver's dependency manager: stores each of its updates for
/// the resolver's `work()` method, and asks the channel to call it.
struct DependencyManagerWatcher {
    /// See [`XdsResolver::xds_config`].
    xds_config: Arc<Mutex<Option<XdsConfigUpdate>>>,
    work_scheduler: Arc<dyn WorkScheduler>,
}

impl XdsConfigWatcher for DependencyManagerWatcher {
    fn on_update(&mut self, update: XdsConfigUpdate) {
        // An update that `work()` hasn't taken yet is replaced: only the latest
        // one matters.
        *self.xds_config.lock().unwrap() = Some(update);
        self.work_scheduler.schedule_work();
    }
}

impl Resolver for XdsResolver {
    fn resolve_now(&mut self) {
        self.dependency_manager.request_resolution();
    }

    fn work(&mut self, channel_controller: &mut dyn ChannelController) {
        let pending = self.xds_config.lock().unwrap().take();
        let new_config = match pending {
            Some(Ok(xds_config)) => {
                // Build the new selector before dropping the old one, so that
                // clusters used by both keep their refs instead of being
                // unsubscribed and subscribed again.
                self.current_config_selector = Some(self.new_config_selector(&xds_config));
                true
            }
            Some(Err(error)) => {
                self.report_error(channel_controller, error.to_string());
                return;
            }
            None => false,
        };
        // Prune after replacing the selector and before building the update,
        // so that the update doesn't name a cluster the dependency manager may
        // have stopped watching. The channel still holds the previous
        // selector, so its clusters stay in the service config until the
        // channel drops it (gRFC A31).
        let removed = self.remove_unused_clusters();
        if new_config || removed {
            self.update_channel(channel_controller);
        }
    }
}

/// The cluster the config selector routed an RPC to. The config selector's
/// cluster interceptors store an `Arc<PickedCluster>` in the RPC's
/// `CallOptions`, keyed by its type, where it tells the cluster manager picker
/// which child to pick from.
#[derive(Debug)]
struct PickedCluster {
    /// Name of the cluster manager child for the cluster (`"cluster:<name>"`).
    name: String,
    /// Keeps the cluster in use, i.e. subscribed and in the resolver's
    /// service config, while this pick is alive. Shared by every pick of the
    /// cluster, so that the cluster stays in use until the last one is
    /// dropped.
    _cluster_ref: Arc<ClusterRef>,
}

/// Keeps a cluster in use. There is one per cluster, shared by the
/// `ClusterInterceptor` of every config selector whose routes can send RPCs
/// to the cluster, and through it by every RPC routed to the cluster.
///
/// While any `Arc<ClusterRef>` for a cluster is alive, the cluster stays in
/// the resolver's service config and the dependency manager stays subscribed
/// to it. Each RPC holds the interceptor of the cluster it was routed to until
/// the channel's `invoke` for the RPC returns, i.e. until the RPC is
/// committed, and holds its `Arc<PickedCluster>` through its `CallOptions`.
struct ClusterRef {
    /// Keeps the dependency manager subscribed to the cluster. Dropped, which
    /// unsubscribes, together with the last ref.
    _subscription: ClusterSubscription,
    work_scheduler: Arc<dyn WorkScheduler>,
}

impl fmt::Debug for ClusterRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClusterRef").finish_non_exhaustive()
    }
}

impl Drop for ClusterRef {
    fn drop(&mut self) {
        // Notify the channel to call the resolver's `work()`, which removes
        // the cluster from `active_clusters` and the service config. The
        // subscription is dropped right after this returns.
        self.work_scheduler.schedule_work();
    }
}

/// Returns the name of the cluster manager child that the RPC with
/// `call_options` was routed to, or `None` if the config selector didn't
/// route it.
pub(crate) fn picked_cluster(call_options: &CallOptions) -> Option<&str> {
    call_options
        .get_option::<Arc<PickedCluster>>()
        .map(|picked| picked.name.as_str())
}

/// Routes the RPC with `call_options` to the cluster manager child named
/// `child_name`, as the config selector would. The pick's cluster ref isn't
/// tracked by any resolver.
#[cfg(test)]
pub(crate) fn set_picked_cluster(call_options: &mut CallOptions, child_name: &str) {
    call_options.set_option(Arc::new(PickedCluster {
        name: child_name.to_owned(),
        _cluster_ref: ClusterRef::untracked(child_name),
    }));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use grpc::__internal::client::name_resolution::config_selector::ConfigSelector;
    use grpc::__internal::client::name_resolution::config_selector::RpcConfig;
    use grpc::__internal::client::name_resolution::config_selector::SelectConfigOptions;
    use grpc::__unstable::client::service_config::ParseResult;
    use grpc::client::RequestHeaders;
    use tokio::sync::mpsc;
    use xds_test_util::config::AdsTypeUrl;

    use super::*;
    use crate::dependency_manager::FakeDns;
    use crate::resolver::config_selector::test_utils::route_rpc;
    use crate::resource::DomainMatcher;
    use crate::resource::ListenerResource;
    use crate::resource::PathSpecifier;
    use crate::resource::Route;
    use crate::resource::RouteConfigResource;
    use crate::resource::RouteMatch;
    use crate::resource::RouteSource;
    use crate::resource::VirtualHost;
    use crate::resource::WeightedCluster;
    use crate::test_utils::TIMEOUT;
    use crate::test_utils::TestControlPlane;
    use crate::test_utils::eventually;

    impl ClusterRef {
        /// Returns a ref to cluster `name` that no resolver tracks. Its
        /// subscription is to a dependency manager that watches nothing.
        pub(super) fn untracked(name: &str) -> Arc<Self> {
            /// A work scheduler that ignores requests.
            struct NopWorkScheduler;

            impl WorkScheduler for NopWorkScheduler {
                fn schedule_work(&self) {}
            }

            // The subscription outlives the dependency manager, which is safe.
            let subscriber = XdsDependencyManager::detached().subscriber();
            Arc::new(Self {
                _subscription: subscriber.subscribe_to_cluster(name),
                work_scheduler: Arc::new(NopWorkScheduler),
            })
        }
    }

    /// Name of the Listener of the channels in these tests.
    const LISTENER: &str = "listener";
    /// Name of the RouteConfiguration that [`LISTENER`] uses.
    const ROUTES: &str = "routes";
    /// The data-plane authority of the channels in the control plane tests.
    const AUTHORITY: &str = "example.com";
    /// A virtual host domain that doesn't match [`AUTHORITY`].
    const OTHER_DOMAIN: &str = "other.example.com";

    #[test]
    fn target_names_the_listener() {
        let cases = [
            // (target, listener name, or `None` if the target is invalid)
            ("xds:///foo.example.com", Some("foo.example.com")),
            ("xds:///foo.example.com:8080", Some("foo.example.com:8080")),
            ("xds:///foo/bar", Some("foo/bar")),
            // The authority is ignored.
            ("xds://auth.com/svc", Some("svc")),
            ("xds:///", None),
            ("xds:///foo/", None),
        ];
        for (target, want) in cases {
            let target: Target = target.parse().unwrap();
            assert_eq!(
                listener_resource_name(&target).ok(),
                want,
                "target: {target}"
            );
            assert_eq!(
                Builder.is_valid_uri(&target),
                want.is_some(),
                "target: {target}"
            );
        }
    }

    /// Notifies `tx` each time work is scheduled.
    struct TestWorkScheduler {
        tx: mpsc::UnboundedSender<()>,
    }

    impl WorkScheduler for TestWorkScheduler {
        fn schedule_work(&self) {
            let _ = self.tx.send(());
        }
    }

    /// Stands in for the channel: records what the resolver sends it.
    #[derive(Default)]
    struct FakeChannel {
        /// The service config of the last update.
        service_config: Mutex<Option<serde_json::Value>>,
        /// The number of updates received.
        updates: usize,
        /// The last update, without its config selector.
        last_update: Option<ResolverUpdate>,
        /// The config selector of the last update. Like a channel, this keeps
        /// the selector, and so its clusters, alive until the next update
        /// replaces it.
        selector: Option<Arc<dyn ConfigSelector>>,
    }

    impl FakeChannel {
        /// Returns the names of the cluster manager children in the last
        /// service config, sorted, or none before the first update.
        fn children(&self) -> Vec<String> {
            let service_config = self.service_config.lock().unwrap();
            let Some(service_config) = &*service_config else {
                return Vec::new();
            };
            let children = &service_config["loadBalancingConfig"][0]["xds_cluster_manager_experimental"]
                ["children"];
            let mut names: Vec<String> = children
                .as_object()
                .map(|children| children.keys().cloned().collect())
                .unwrap_or_default();
            names.sort_unstable();
            names
        }

        /// Returns the resolution note of the last update, if it has one.
        fn resolution_note(&self) -> Option<&str> {
            self.last_update.as_ref()?.resolution_note.as_deref()
        }

        /// Returns whether the last update carried a config selector.
        fn has_config_selector(&self) -> bool {
            self.selector.is_some()
        }

        /// Returns whether the last update's config selector routes RPCs to
        /// `method`.
        fn routes(&self, method: &str) -> bool {
            let headers = RequestHeaders::new().with_method_name(method);
            self.selector.as_ref().is_some_and(|selector| {
                selector
                    .select_config(SelectConfigOptions::new(&headers))
                    .is_ok()
            })
        }
    }

    impl ChannelController for FakeChannel {
        fn update(&mut self, mut update: ResolverUpdate) -> Result<(), String> {
            self.updates += 1;
            // As the channel does: take the update's selector, or go back to
            // having none. This drops the previous selector.
            self.selector = update.take_config_selector();
            self.last_update = Some(update);
            Ok(())
        }

        fn parse_service_config(&self, config: &str) -> ParseResult {
            *self.service_config.lock().unwrap() = Some(serde_json::from_str(config).unwrap());
            // `ServiceConfig` can't be constructed outside of grpc.
            Err("not supported by FakeChannel".to_string())
        }
    }

    /// A resolver, driven the way a channel and a dependency manager drive
    /// it.
    struct Harness {
        resolver: XdsResolver,
        /// The watcher the resolver gave to its dependency manager, for
        /// delivering configs. `None` when a real dependency manager has it.
        watcher: Option<Box<dyn XdsConfigWatcher>>,
        channel: FakeChannel,
        /// Receives one message per request to call the resolver's `work()`.
        work_rx: mpsc::UnboundedReceiver<()>,
    }

    impl Harness {
        /// Returns a resolver whose dependency manager watches nothing: the
        /// test delivers the configs, with [`Self::deliver`].
        fn scripted() -> Self {
            let (work_tx, work_rx) = mpsc::unbounded_channel();
            let mut watcher = None;
            let resolver = XdsResolver::new(Arc::new(TestWorkScheduler { tx: work_tx }), |w| {
                watcher = Some(w);
                XdsDependencyManager::detached()
            });
            Self {
                resolver,
                watcher,
                channel: FakeChannel::default(),
                work_rx,
            }
        }

        /// Returns a resolver for a channel to [`AUTHORITY`], whose dependency
        /// manager watches `control_plane`'s Listener.
        fn with_control_plane(control_plane: &TestControlPlane) -> Self {
            Self::with_manager(control_plane, XdsDependencyManager::start)
        }

        fn with_manager(
            control_plane: &TestControlPlane,
            start: impl FnOnce(DependencyManagerOptions) -> XdsDependencyManager,
        ) -> Self {
            let (work_tx, work_rx) = mpsc::unbounded_channel();
            let xds_client = control_plane.xds_client();
            let resolver =
                XdsResolver::new(Arc::new(TestWorkScheduler { tx: work_tx }), |watcher| {
                    start(DependencyManagerOptions {
                        xds_client,
                        listener_name: LISTENER.to_owned(),
                        data_plane_authority: AUTHORITY.to_owned(),
                        node_id: None,
                        runtime: grpc_tokio::runtime(),
                        watcher,
                    })
                });
            Self {
                resolver,
                watcher: None,
                channel: FakeChannel::default(),
                work_rx,
            }
        }

        /// Delivers `config` to the resolver, as its dependency manager
        /// would.
        fn deliver(&mut self, config: XdsConfig) {
            self.watcher
                .as_mut()
                .expect("only a scripted harness delivers configs")
                .on_update(Ok(Arc::new(config)));
        }

        /// Calls the resolver's `work()` for as long as work is scheduled, as
        /// a channel would.
        fn run_work(&mut self) {
            while self.work_rx.try_recv().is_ok() {
                // One call serves every request made before it.
                while self.work_rx.try_recv().is_ok() {}
                self.resolver.work(&mut self.channel);
            }
        }

        /// Delivers `config` and runs the work it causes.
        fn apply(&mut self, config: XdsConfig) {
            self.deliver(config);
            self.run_work();
        }

        /// Calls the resolver's `work()` each time work is scheduled, until
        /// `done` returns true for the channel. Panics if `what` doesn't
        /// happen in time.
        async fn work_until(&mut self, what: &str, done: impl Fn(&FakeChannel) -> bool) {
            let work = async {
                while !done(&self.channel) {
                    self.work_rx.recv().await.expect("work scheduler dropped");
                    self.resolver.work(&mut self.channel);
                }
            };
            tokio::time::timeout(TIMEOUT, work)
                .await
                .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
        }

        /// Returns the config selector the channel uses. Panics if the last
        /// update didn't carry one.
        fn selector(&self) -> &dyn ConfigSelector {
            self.channel
                .selector
                .as_deref()
                .expect("the channel should have a config selector")
        }

        /// Starts an RPC to `method` and returns its config. Like a channel
        /// holds it until the RPC's `invoke` returns, holding the config
        /// keeps the RPC uncommitted. Panics if the selector fails the RPC.
        fn start_rpc(&self, method: &str) -> RpcConfig {
            let headers = RequestHeaders::new().with_method_name(method);
            self.selector()
                .select_config(SelectConfigOptions::new(&headers))
                .expect("selector should route the RPC")
        }

        /// Returns the cluster manager child that an RPC to `method` is
        /// routed to. Panics if the selector fails the RPC.
        async fn route(&self, method: &str) -> String {
            let headers = RequestHeaders::new().with_method_name(method);
            route_rpc(self.selector(), headers)
                .await
                .expect("selector should route the RPC")
        }
    }

    /// Returns an `XdsConfig` whose virtual host has `routes`, which are
    /// `(path prefix, action)` pairs.
    fn config_with_routes(routes: Vec<(&str, RouteAction)>) -> XdsConfig {
        let routes = routes
            .into_iter()
            .map(|(prefix, action)| Route {
                route_match: RouteMatch {
                    path_specifier: PathSpecifier::Prefix(prefix.to_owned()),
                    headers: Vec::new(),
                    case_sensitive: true,
                    match_fraction: None,
                },
                action,
            })
            .collect();
        let route_config = Arc::new(RouteConfigResource {
            name: ROUTES.to_string(),
            virtual_hosts: vec![VirtualHost {
                name: "vhost".to_string(),
                domains: vec![DomainMatcher::Universal],
                routes,
            }],
        });
        let listener = Arc::new(ListenerResource {
            name: LISTENER.to_string(),
            route_source: RouteSource::Inline(route_config.clone()),
        });
        XdsConfig::try_new(listener, route_config, 0, HashMap::new()).expect("valid XdsConfig")
    }

    /// Returns an `XdsConfig` that routes the RPCs whose path starts with
    /// "/\<cluster\>" to that cluster, for each of `clusters`. This is the
    /// shape of the routes that [`control_plane`] serves.
    fn config(clusters: &[&str]) -> XdsConfig {
        let prefixes: Vec<String> = clusters.iter().map(|c| format!("/{c}")).collect();
        let routes = prefixes
            .iter()
            .zip(clusters)
            .map(|(prefix, cluster)| (prefix.as_str(), RouteAction::Cluster(cluster.to_string())))
            .collect();
        config_with_routes(routes)
    }

    /// Returns a route action that splits RPCs between `clusters`, which are
    /// `(cluster, weight)` pairs.
    fn weighted(clusters: &[(&str, u32)]) -> RouteAction {
        RouteAction::WeightedClusters(
            clusters
                .iter()
                .map(|(name, weight)| WeightedCluster {
                    name: name.to_string(),
                    weight: *weight,
                })
                .collect(),
        )
    }

    /// Returns the name of the cluster manager child for `cluster`.
    fn child(cluster: &str) -> String {
        cluster_child_name(cluster)
    }

    /// Returns the names of the cluster manager children for `clusters`, as
    /// [`FakeChannel::children`] reports them for a service config with
    /// those clusters. `clusters` must be sorted.
    fn children(clusters: &[&str]) -> Vec<String> {
        clusters.iter().map(|cluster| child(cluster)).collect()
    }

    /// Starts a control plane that serves [`LISTENER`], which fetches
    /// [`ROUTES`], and the clusters "a", "b" and "c". It serves no routes
    /// yet.
    async fn start_control_plane() -> TestControlPlane {
        TestControlPlane::start(LISTENER, ROUTES, &["a", "b", "c"]).await
    }

    /// Starts a control plane like [`start_control_plane`], whose routes
    /// match every authority and send the RPCs whose path starts with
    /// "/\<cluster\>" to that cluster, for each of `route_clusters`.
    async fn control_plane(route_clusters: &[&str]) -> TestControlPlane {
        let control_plane = start_control_plane().await;
        control_plane.set_route_clusters(route_clusters);
        control_plane
    }

    #[tokio::test]
    async fn config_sends_service_config_and_routes_rpcs() {
        let mut harness = Harness::scripted();

        harness.apply(config_with_routes(vec![
            ("/a", RouteAction::Cluster("a".to_string())),
            ("/split", weighted(&[("b", 1), ("c", 1)])),
            // A second route to a cluster that already has one.
            ("/also-a", RouteAction::Cluster("a".to_string())),
        ]));

        // One update, with each cluster once.
        assert_eq!(harness.channel.updates, 1);
        assert_eq!(harness.channel.children(), children(&["a", "b", "c"]));
        assert!(harness.channel.has_config_selector());
        let update = harness.channel.last_update.as_ref().unwrap();
        assert_eq!(update.endpoints, Ok(Vec::new()));
        assert_eq!(update.resolution_note, None);
        assert_eq!(harness.route("/a/Method").await, child("a"));
        assert_eq!(harness.route("/also-a/Method").await, child("a"));
        let split = harness.route("/split/Method").await;
        assert!(
            split == child("b") || split == child("c"),
            "unexpected child: {split}"
        );
    }

    #[tokio::test]
    async fn zero_weight_cluster_gets_no_rpcs() {
        let mut harness = Harness::scripted();

        harness.apply(config_with_routes(vec![(
            "/",
            weighted(&[("b", 0), ("c", 1)]),
        )]));

        // If the weights were ignored, "b" would get about half of these.
        for _ in 0..20 {
            assert_eq!(harness.route("/pkg.Service/Method").await, child("c"));
        }
    }

    #[test]
    fn work_without_pending_config_sends_nothing() {
        let mut harness = Harness::scripted();

        // Before the first config.
        harness.resolver.work(&mut harness.channel);
        assert_eq!(harness.channel.updates, 0);

        // A config is applied once.
        harness.apply(config(&["a"]));
        assert_eq!(harness.channel.updates, 1);
        harness.resolver.work(&mut harness.channel);
        assert_eq!(harness.channel.updates, 1);
    }

    #[test]
    fn latest_pending_config_wins() {
        let mut harness = Harness::scripted();

        harness.deliver(config(&["a"]));
        harness.deliver(config(&["b"]));
        harness.run_work();

        // The first config never reached the channel.
        assert_eq!(harness.channel.updates, 1);
        assert_eq!(harness.channel.children(), children(&["b"]));
    }

    #[test]
    fn removed_cluster_leaves_after_channel_switches_selector() {
        let mut harness = Harness::scripted();
        harness.apply(config(&["a", "b"]));

        // The channel uses the old selector, which can route to "b", until
        // it gets the update with the new one. So that update still has "b"
        // (gRFC A31).
        harness.deliver(config(&["a", "c"]));
        harness.resolver.work(&mut harness.channel);
        assert_eq!(harness.channel.children(), children(&["a", "b", "c"]));

        // Getting that update made the channel drop the old selector.
        harness.run_work();
        assert_eq!(harness.channel.children(), children(&["a", "c"]));
    }

    #[test]
    fn rpc_keeps_its_cluster_until_committed() {
        let mut harness = Harness::scripted();
        harness.apply(config(&["a"]));
        let rpc = harness.start_rpc("/a/Method");

        harness.apply(config(&["b"]));

        // The channel dropped the old selector, but the RPC still holds "a".
        assert_eq!(harness.channel.children(), children(&["a", "b"]));

        // The channel drops the RPC's config once the RPC is committed.
        drop(rpc);
        harness.run_work();
        assert_eq!(harness.channel.children(), children(&["b"]));
    }

    #[test]
    fn rpc_keeps_only_its_own_cluster() {
        let mut harness = Harness::scripted();
        harness.apply(config(&["a", "b"]));
        let rpc = harness.start_rpc("/a/Method");

        harness.apply(config(&["c"]));

        // "b" left with the old selector, but the RPC still holds "a".
        assert_eq!(harness.channel.children(), children(&["a", "c"]));

        drop(rpc);
        harness.run_work();
        assert_eq!(harness.channel.children(), children(&["c"]));
    }

    #[tokio::test]
    async fn cluster_readded_before_work_is_kept() {
        let mut harness = Harness::scripted();
        harness.apply(config(&["a"]));

        // "a" leaves the routes. Applying that config makes the channel drop
        // the last selector that can route to "a", which schedules the work
        // that would remove "a".
        harness.deliver(config(&[]));
        harness.resolver.work(&mut harness.channel);
        assert_eq!(harness.channel.children(), children(&["a"]));
        // "a" comes back before that work runs.
        harness.apply(config(&["a"]));

        assert_eq!(harness.channel.children(), children(&["a"]));
        assert_eq!(harness.route("/a/Method").await, child("a"));
    }

    #[tokio::test]
    async fn resolve_now_reaches_a_shared_logical_dns_target_once() {
        let control_plane = TestControlPlane::start(LISTENER, ROUTES, &[]).await;
        control_plane.set_dns_clusters(&[
            ("a", "shared.example.com", 443),
            ("b", "shared.example.com", 443),
        ]);
        control_plane.set_route_clusters(&["a", "b"]);
        let dns = FakeDns::new();
        let target = "shared.example.com:443";
        dns.schedule_on_build(target, FakeDns::update_with_addrs(&["10.0.0.1:443"], None));
        let mut harness = Harness::with_manager(&control_plane, |options| {
            XdsDependencyManager::start_with_dns(options, Some(dns.clone()))
        });
        harness
            .work_until("the first config", FakeChannel::has_config_selector)
            .await;
        assert_eq!(harness.channel.children(), children(&["a", "b"]));
        assert_eq!(dns.resolve_now_count(target), 0);

        harness.resolver.resolve_now();
        eventually(|| dns.resolve_now_count(target) > 0).await;
        assert_eq!(dns.resolve_now_count(target), 1);
    }

    #[tokio::test]
    async fn applies_configs_from_control_plane() {
        let control_plane = control_plane(&["a", "b"]).await;
        let mut harness = Harness::with_control_plane(&control_plane);

        harness
            .work_until("the first config", FakeChannel::has_config_selector)
            .await;
        assert_eq!(harness.channel.children(), children(&["a", "b"]));
        assert_eq!(harness.channel.resolution_note(), None);
        assert_eq!(harness.route("/b/Method").await, child("b"));

        // The routes stop using "a" while an RPC routed to it isn't committed
        // yet: the cluster stays in the service config, and subscribed.
        let rpc = harness.start_rpc("/a/Method");
        control_plane.set_route_clusters(&["b"]);
        harness
            .work_until("the routes without \"a\"", |channel| {
                !channel.routes("/a/Method")
            })
            .await;
        assert_eq!(harness.channel.children(), children(&["a", "b"]));
        let service = control_plane.service();
        assert!(service.has_subscriber_for(&AdsTypeUrl::Cds, "a"));

        // The channel drops the RPC's config once the RPC is committed.
        drop(rpc);
        harness
            .work_until("\"a\" to leave the service config", |channel| {
                channel.children() == children(&["b"])
            })
            .await;
        // The control plane sees "a" unsubscribed.
        eventually(|| !service.has_subscriber_for(&AdsTypeUrl::Cds, "a")).await;
        assert!(service.has_subscriber_for(&AdsTypeUrl::Cds, "b"));
    }

    #[tokio::test]
    async fn error_before_first_config_is_reported() {
        // No virtual host matches the channel's authority.
        let control_plane = start_control_plane().await;
        control_plane.set_route_domain(OTHER_DOMAIN, &["a"]);
        let mut harness = Harness::with_control_plane(&control_plane);

        harness
            .work_until("the error", |channel| channel.updates > 0)
            .await;
        let note = harness
            .channel
            .resolution_note()
            .expect("a resolution note");
        assert!(
            note.contains("could not find VirtualHost for example.com"),
            "unexpected resolution note: {note}"
        );
        // The empty service config makes the channel stop using the xDS LB
        // policies.
        assert_eq!(
            *harness.channel.service_config.lock().unwrap(),
            Some(serde_json::json!({}))
        );
        assert!(!harness.channel.has_config_selector());
        let update = harness.channel.last_update.as_ref().unwrap();
        assert_eq!(update.endpoints, Ok(Vec::new()));

        // The control plane fixes the routes.
        control_plane.set_route_clusters(&["a"]);
        harness
            .work_until("the first config", FakeChannel::has_config_selector)
            .await;
        assert_eq!(harness.channel.children(), children(&["a"]));
        assert_eq!(harness.channel.resolution_note(), None);
        assert_eq!(harness.route("/a/Method").await, child("a"));
    }

    #[tokio::test]
    async fn error_after_config_releases_clusters() {
        let control_plane = control_plane(&["a"]).await;
        let mut harness = Harness::with_control_plane(&control_plane);
        harness
            .work_until("the first config", FakeChannel::has_config_selector)
            .await;
        let rpc = harness.start_rpc("/a/Method");

        // The routes stop matching the channel's authority.
        control_plane.set_route_domain(OTHER_DOMAIN, &["a"]);
        harness
            .work_until("the error", |channel| channel.resolution_note().is_some())
            .await;
        // The channel stops using the previous resources (gRFC A74).
        assert!(!harness.channel.has_config_selector());
        assert!(harness.channel.children().is_empty());

        // The RPC commits, which releases the last cluster. The channel uses
        // no cluster already, so there is nothing to tell it.
        let updates = harness.channel.updates;
        drop(rpc);
        harness.run_work();
        assert_eq!(harness.channel.updates, updates);
        // The resolver no longer needs "a", but the dependency manager keeps
        // its watches while there is an error, so the control plane still has
        // a subscriber for it. Nothing signals that an unsubscribe did not
        // happen, so give one time to arrive before checking.
        tokio::time::sleep(Duration::from_millis(10)).await;
        let service = control_plane.service();
        assert!(service.has_subscriber_for(&AdsTypeUrl::Cds, "a"));

        // The control plane fixes the routes, which now use another cluster.
        control_plane.set_route_clusters(&["b"]);
        harness
            .work_until("routing to be restored", FakeChannel::has_config_selector)
            .await;
        assert_eq!(harness.channel.children(), children(&["b"]));
        assert_eq!(harness.channel.resolution_note(), None);
        assert_eq!(harness.route("/b/Method").await, child("b"));
        // With a config again, the dependency manager stops watching "a".
        eventually(|| !service.has_subscriber_for(&AdsTypeUrl::Cds, "a")).await;
        assert!(service.has_subscriber_for(&AdsTypeUrl::Cds, "b"));
    }
}
