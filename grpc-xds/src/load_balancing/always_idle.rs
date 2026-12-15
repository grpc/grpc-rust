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

//! A no-op load balancing policy that stays permanently in
//! [`ConnectivityState::Idle`].
//!
//! This policy is intentionally not registered in the global LB policy
//! registry; it is constructed directly via
//! `GracefulSwitchLbConfig::from_builder` to shut down an active child policy
//! inside a `GracefulSwitchPolicy`. Because `always_idle` immediately reports
//! `Idle` (not `Connecting`), `GracefulSwitchPolicy` promotes it right away and
//! drops the previous child, and because its state is not `Ready`, any
//! subsequent real child policy is promoted on its first picker update.

use std::sync::Arc;

use grpc::__unstable::client::load_balancing::ChannelController;
use grpc::__unstable::client::load_balancing::LbConfigJson;
use grpc::__unstable::client::load_balancing::LbPolicy;
use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
use grpc::__unstable::client::load_balancing::LbPolicyOptions;
use grpc::__unstable::client::load_balancing::LbState;
use grpc::__unstable::client::load_balancing::QueuingPicker;
use grpc::__unstable::client::load_balancing::WorkData;
use grpc::__unstable::client::name_resolution::ResolverUpdate;
use grpc::client::ConnectivityState;

static POLICY_NAME: &str = "always_idle";

/// Configuration for the `always_idle` LB policy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AlwaysIdleConfig;

#[derive(Debug, Default)]
pub(crate) struct AlwaysIdleBuilder;

impl LbPolicyBuilder for AlwaysIdleBuilder {
    type LbPolicy = AlwaysIdlePolicy;

    fn build(&self, _options: LbPolicyOptions) -> Self::LbPolicy {
        AlwaysIdlePolicy
    }

    fn name(&self) -> &'static str {
        POLICY_NAME
    }

    fn parse_config(&self, _config: &LbConfigJson) -> Result<AlwaysIdleConfig, String> {
        Ok(AlwaysIdleConfig)
    }
}

#[derive(Debug)]
pub(crate) struct AlwaysIdlePolicy;

impl LbPolicy for AlwaysIdlePolicy {
    type LbConfig = AlwaysIdleConfig;

    fn resolver_update(
        &mut self,
        _update: ResolverUpdate,
        _config: &Self::LbConfig,
        channel_controller: &mut dyn ChannelController,
    ) -> Result<(), String> {
        channel_controller.update_picker(LbState {
            connectivity_state: ConnectivityState::Idle,
            picker: Arc::new(QueuingPicker),
        });
        Ok(())
    }

    fn work(&mut self, _data: Option<WorkData>, _channel_controller: &mut dyn ChannelController) {}

    fn exit_idle(&mut self, _channel_controller: &mut dyn ChannelController) {}
}

#[cfg(test)]
mod tests {
    use grpc::__unstable::client::load_balancing::GLOBAL_LB_REGISTRY;
    use grpc::__unstable::client::load_balancing::PickOptions;
    use grpc::__unstable::client::load_balancing::PickResult;
    use grpc::__unstable::client::load_balancing::test_utils::TestEnv;
    use grpc::__unstable::client::load_balancing::test_utils::new_request_headers;
    use grpc::client::CallOptions;
    use grpc::rt::test_runtime;

    use super::*;

    #[test]
    fn not_registered_globally_and_parses_config() {
        assert!(GLOBAL_LB_REGISTRY.get_policy(POLICY_NAME).is_none());
        assert_eq!(AlwaysIdleBuilder.name(), POLICY_NAME);
        assert_eq!(
            AlwaysIdleBuilder
                .parse_config(&LbConfigJson::new("{}").unwrap())
                .unwrap(),
            AlwaysIdleConfig
        );
    }

    #[test]
    fn reports_idle_queuing_picker_and_ignores_work_and_exit_idle() {
        let mut env = TestEnv::new(|work_scheduler| {
            AlwaysIdleBuilder.build(LbPolicyOptions {
                work_scheduler,
                runtime: test_runtime(),
            })
        });

        env.expect_no_events();
        env.send_resolver_update(vec![]).unwrap();

        let picker = env.expect_picker_state(ConnectivityState::Idle);
        let req = new_request_headers();
        let opts = CallOptions::default();
        assert!(matches!(
            picker.pick(PickOptions::new(&req, &opts)),
            PickResult::Queue
        ));

        env.policy.work(None, &mut env.tcc);
        env.policy.exit_idle(&mut env.tcc);
        env.expect_no_events();
    }
}
