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

//! Implementation of the `cds_experimental` Load Balancing policy.
//!
//! The `cds` LB policy ([gRFC A27], [gRFC A37], [gRFC A74], [gRFC A75]) is the
//! per-cluster entry point of the xDS LB policy tree. It is created by
//! `xds_cluster_manager_experimental` for each cluster a route may select,
//! and by an aggregate cluster's `priority_experimental` policy for each of
//! the aggregate's underlying leaf clusters.
//!
//! The policy reads its cluster from the [`XdsConfig`] resolver attribute
//! and builds the rest of the tree from it:
//! - For a leaf (EDS or `LOGICAL_DNS`) cluster:
//!   `xds_cluster_impl` -> `priority` (one child per EDS priority) -> the
//!   cluster's LB policy. The cluster's endpoints are flattened into the
//!   update passed to the child, tagged with hierarchical paths that route
//!   them to the right priority and locality.
//! - For an aggregate cluster: `priority` with one `cds` child per
//!   underlying leaf cluster, in priority order.
//!
//! [gRFC A27]: https://github.com/grpc/proposal/blob/master/A27-xds-global-load-balancing.md
//! [gRFC A37]: https://github.com/grpc/proposal/blob/master/A37-xds-aggregate-and-logical-dns-clusters.md
//! [gRFC A74]: https://github.com/grpc/proposal/blob/master/A74-xds-config-tears.md
//! [gRFC A75]: https://github.com/grpc/proposal/blob/master/A75-xds-aggregate-cluster-behavior-fixes.md
// TODO: wrap the leaf cluster's child policy in `outlier_detection_experimental`
// (gRFC A50) and `xds_override_host_experimental` (gRFC A55) once those
// policies are implemented. Once `xds_override_host` exists, also pass DRAINING
// endpoints through so it can filter them.
// TODO: use the cluster's `lb_policy_config` (gRFC A52) once `ClusterResource`
// models it; until then every leaf cluster uses the default
// `xds_wrr_locality` + `round_robin` policy.
// TODO: once the corresponding fields are modeled, set the effective endpoint
// weight (gRFC A42), endpoint hostname (gRFC A81), hash key (gRFC A76) and
// HTTP CONNECT proxy address (gRFC A86) on each endpoint.
// TODO: record the `grpc.lb.backend_service` (gRFC A89) and `grpc.lb.locality`
// (gRFC A94) metric labels once the OTel metrics plugin infrastructure exists.

use std::collections::HashMap;
use std::sync::Arc;

use grpc::__unstable::client::load_balancing::ChannelController;
use grpc::__unstable::client::load_balancing::LbConfigJson;
use grpc::__unstable::client::load_balancing::LbPolicy;
use grpc::__unstable::client::load_balancing::LbPolicyBuilder;
use grpc::__unstable::client::load_balancing::LbPolicyOptions;
use grpc::__unstable::client::load_balancing::LbState;
use grpc::__unstable::client::load_balancing::ParsedLbConfig;
use grpc::__unstable::client::load_balancing::PickOptions;
use grpc::__unstable::client::load_balancing::PickResult;
use grpc::__unstable::client::load_balancing::Picker;
use grpc::__unstable::client::load_balancing::WorkData;
use grpc::__unstable::client::load_balancing::WorkScheduler;
use grpc::__unstable::client::load_balancing::child_manager::Child;
use grpc::__unstable::client::load_balancing::endpoint_filtering::set_path_in_endpoint;
use grpc::__unstable::client::load_balancing::graceful_switch::GracefulSwitchLbConfig;
use grpc::__unstable::client::load_balancing::graceful_switch::GracefulSwitchPolicy;
use grpc::__unstable::client::load_balancing::priority::POLICY_NAME as PRIORITY_POLICY_NAME;
use grpc::__unstable::client::load_balancing::registry::GLOBAL_LB_REGISTRY;
use grpc::__unstable::client::load_balancing::round_robin::POLICY_NAME as RR_POLICY_NAME;
use grpc::__unstable::client::name_resolution::Endpoint;
use grpc::__unstable::client::name_resolution::ResolverUpdate;
use grpc::StatusCodeError;
use grpc::StatusError;
use grpc::attributes::Attributes;
use grpc::client::ConnectivityState;
use grpc::core::Address;
use grpc::rt::GrpcRuntime;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;

use crate::dependency_manager::ClusterSubscriber;
use crate::dependency_manager::ClusterSubscription;
use crate::load_balancing::wrr_locality::set_locality_weight;
use crate::resource::ClusterDiscovery;
use crate::resource::EndpointAddress;
use crate::resource::HealthStatus;
use crate::resource::Locality;
use crate::xds_config::ClusterChildren;
use crate::xds_config::ClusterConfig;
use crate::xds_config::LeafEndpointSource;
use crate::xds_config::LeafEndpoints;
use crate::xds_config::XdsConfig;

static POLICY_NAME: &str = "cds_experimental";
static CLUSTER_IMPL_POLICY_NAME: &str = "xds_cluster_impl_experimental";
static WRR_LOCALITY_POLICY_NAME: &str = "xds_wrr_locality_experimental";

/// Validated configuration for `cds_experimental` (gRFC A27, gRFC A74).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CdsConfig {
    /// The name of the CDS resource. Never changes for a policy instance.
    cluster: String,
    /// Whether the cluster was chosen dynamically (e.g. by a
    /// `ClusterSpecifierPlugin`) rather than referenced by the route config,
    /// in which case this policy must subscribe to it (gRFC A74).
    #[serde(default)]
    is_dynamic: bool,
}

#[derive(Debug, Default)]
struct CdsBuilder;

impl LbPolicyBuilder for CdsBuilder {
    type LbPolicy = CdsPolicy;

    fn build(&self, options: LbPolicyOptions) -> Self::LbPolicy {
        CdsPolicy::new(options, ChildPolicyNames::default())
    }

    fn name(&self) -> &'static str {
        POLICY_NAME
    }

    fn parse_config(&self, config: &LbConfigJson) -> Result<CdsConfig, String> {
        let parsed: CdsConfig = config
            .convert_to()
            .map_err(|e| format!("{POLICY_NAME}: invalid config: {e}"))?;
        if parsed.cluster.is_empty() {
            return Err(format!("{POLICY_NAME}: 'cluster' must be non-empty"));
        }
        Ok(parsed)
    }
}

/// The names of the policies at the top of the child policy tree.
///
/// Only replaced in tests, so that the generated configuration can be
/// observed by a recording policy.
#[derive(Debug, Clone, Copy)]
struct ChildPolicyNames {
    /// The top-level child policy of a leaf cluster.
    leaf: &'static str,
    /// The top-level child policy of an aggregate cluster.
    aggregate: &'static str,
}

impl Default for ChildPolicyNames {
    fn default() -> Self {
        Self {
            leaf: CLUSTER_IMPL_POLICY_NAME,
            aggregate: PRIORITY_POLICY_NAME,
        }
    }
}

/// An instance of the `cds_experimental` Load Balancing policy.
#[derive(Debug)]
struct CdsPolicy {
    runtime: GrpcRuntime,
    work_scheduler: Arc<dyn WorkScheduler>,
    child_policy_names: ChildPolicyNames,
    /// The cluster name from the first config, which must never change.
    cluster: Option<String>,
    /// The dynamic cluster subscription, held for the policy's lifetime once
    /// acquired. Dropping the policy releases it.
    subscription: Option<ClusterSubscription>,
    /// The child policy. Wrapped in a [`GracefulSwitchPolicy`] so that a
    /// cluster switching between leaf and aggregate does not drop RPCs while
    /// the new child policy connects.
    child: Option<Child<GracefulSwitchPolicy>>,
    /// The cluster's config from the last update that reached the child.
    last_cluster_config: Option<Arc<ClusterConfig>>,
    /// The priority child names assigned in the last leaf cluster update.
    child_name_state: ChildNameState,
}

impl CdsPolicy {
    fn new(options: LbPolicyOptions, child_policy_names: ChildPolicyNames) -> Self {
        Self {
            runtime: options.runtime,
            work_scheduler: options.work_scheduler,
            child_policy_names,
            cluster: None,
            subscription: None,
            child: None,
            last_cluster_config: None,
            child_name_state: ChildNameState::default(),
        }
    }

    /// Destroys the child policy and forgets all state derived from previous
    /// updates.
    fn reset_state(&mut self) {
        self.child = None;
        self.last_cluster_config = None;
        self.child_name_state = ChildNameState::default();
    }

    /// Reports TRANSIENT_FAILURE with a picker that fails RPCs with `code`
    /// and `message`, and returns `message`.
    fn report_transient_failure(
        code: StatusCodeError,
        message: String,
        channel_controller: &mut dyn ChannelController,
    ) -> String {
        channel_controller.update_picker(LbState {
            connectivity_state: ConnectivityState::TransientFailure,
            picker: Arc::new(TransientFailurePicker {
                status: StatusError::new(code, message.clone()),
            }),
        });
        message
    }

    /// Builds the child policy config and update for a leaf cluster
    /// (gRFC A74, gRFC A75).
    fn leaf_child_update(
        &mut self,
        cluster_name: &str,
        cluster_config: &ClusterConfig,
        leaf: &LeafEndpoints,
        update: &ResolverUpdate,
    ) -> (Value, ResolverUpdate) {
        let priorities = priorities_from_source(leaf.source.as_ref());
        self.child_name_state.update(
            priorities
                .iter()
                .map(|localities| localities.iter().map(|l| l.locality.clone()).collect())
                .collect(),
        );
        let child_names: Vec<String> = self
            .child_name_state
            .priority_child_numbers
            .iter()
            .map(|&child_number| priority_child_name(cluster_name, child_number))
            .collect();

        let endpoints = flatten_endpoints(priorities, &child_names);

        // Re-resolution requests are only useful for LOGICAL_DNS clusters,
        // where they trigger a new DNS resolution (gRFC A37).
        let ignore_reresolution_requests = matches!(
            cluster_config.cluster.discovery,
            ClusterDiscovery::Eds { .. }
        );
        let config = leaf_child_config(
            self.child_policy_names.leaf,
            cluster_name,
            &child_names,
            ignore_reresolution_requests,
            &default_xds_lb_policy(),
        );

        let mut child_update = update.with_endpoints(Ok(endpoints));
        let parent_note = update.resolution_note.as_deref().filter(|s| !s.is_empty());
        let leaf_note = leaf.resolution_note.as_deref().filter(|s| !s.is_empty());
        child_update.resolution_note = match (parent_note, leaf_note) {
            (Some(parent), Some(leaf)) => Some(format!("{parent}; {leaf}")),
            (parent, leaf) => parent.or(leaf).map(str::to_string),
        };
        (config, child_update)
    }

    /// Creates the child policy if needed, and passes it `update` and
    /// `config`. Publishes the child's picker if it produced a new one.
    fn update_child(
        &mut self,
        config: ParsedLbConfig,
        update: ResolverUpdate,
        channel_controller: &mut dyn ChannelController,
    ) -> Result<(), String> {
        let child = self.child.get_or_insert_with(|| {
            Child::from_fn(
                "graceful_switch",
                LbPolicyOptions {
                    work_scheduler: self.work_scheduler.clone(),
                    runtime: self.runtime.clone(),
                },
                |options| GracefulSwitchPolicy::new(options.runtime, options.work_scheduler),
            )
        });
        let gs_config = GracefulSwitchLbConfig::new(config.builder, config.config);
        let result = child.resolver_update(update, &gs_config, channel_controller);
        if child.take_updated() {
            channel_controller.update_picker(child.state().clone());
        }
        result.map_err(|e| format!("{POLICY_NAME}: failed to update child policy: {e}"))
    }
}

impl LbPolicy for CdsPolicy {
    type LbConfig = CdsConfig;

    fn resolver_update(
        &mut self,
        update: ResolverUpdate,
        config: &Self::LbConfig,
        channel_controller: &mut dyn ChannelController,
    ) -> Result<(), String> {
        // The cluster name must never change: the parent creates a new
        // policy instance for a different cluster.
        match &self.cluster {
            Some(cluster) if *cluster != config.cluster => {
                return Err(Self::report_transient_failure(
                    StatusCodeError::Internal,
                    format!(
                        "{POLICY_NAME}: cluster changed from '{cluster}' to '{}'",
                        config.cluster
                    ),
                    channel_controller,
                ));
            }
            Some(_) => {}
            None => self.cluster = Some(config.cluster.clone()),
        }
        let cluster_name = config.cluster.as_str();

        // Subscribe to a dynamic cluster, so that the dependency manager
        // includes it in future XdsConfig updates (gRFC A74).
        if config.is_dynamic && self.subscription.is_none() {
            let Some(subscriber) = update.attributes.get::<ClusterSubscriber>() else {
                return Err(Self::report_transient_failure(
                    StatusCodeError::Internal,
                    format!(
                        "{POLICY_NAME}: cluster subscriber not passed for dynamic cluster '{cluster_name}'"
                    ),
                    channel_controller,
                ));
            };
            self.subscription = Some(subscriber.subscribe_to_cluster(cluster_name));
        }

        // Look up the cluster in the XdsConfig.
        let Some(xds_config) = update.attributes.get::<XdsConfig>() else {
            return Err(Self::report_transient_failure(
                StatusCodeError::Internal,
                format!("{POLICY_NAME}: xDS config not passed for cluster '{cluster_name}'"),
                channel_controller,
            ));
        };
        let cluster_config = match xds_config.clusters.get(cluster_name) {
            // A new dynamic subscription may not have produced an XdsConfig
            // containing the cluster yet. Wait for one that does.
            None if config.is_dynamic => return Ok(()),
            None => {
                self.reset_state();
                return Err(Self::report_transient_failure(
                    StatusCodeError::Unavailable,
                    format!("xDS config has no entry for static cluster {cluster_name}"),
                    channel_controller,
                ));
            }
            Some(Err(err)) => {
                self.reset_state();
                return Err(Self::report_transient_failure(
                    StatusCodeError::Unavailable,
                    format!("cluster {cluster_name}: {err}"),
                    channel_controller,
                ));
            }
            Some(Ok(cluster_config)) => Arc::clone(cluster_config),
        };

        // Skip updating the child if a leaf cluster is unchanged. This
        // can't be done for aggregate clusters: the XdsConfig entries of
        // their underlying clusters may have changed.
        if self.child.is_some()
            && self
                .last_cluster_config
                .as_deref()
                .is_some_and(|prev| leaf_cluster_config_unchanged(prev, &cluster_config))
        {
            return Ok(());
        }

        // Build the child policy's config and update.
        let (child_config, child_update) = match &cluster_config.children {
            ClusterChildren::Leaf(leaf) => {
                self.leaf_child_update(cluster_name, &cluster_config, leaf, &update)
            }
            ClusterChildren::Aggregate(aggregate) => {
                // Priority child names are only meaningful for leaf clusters.
                self.child_name_state = ChildNameState::default();
                let config = aggregate_child_config(
                    self.child_policy_names.aggregate,
                    &aggregate.leaf_clusters,
                );
                let mut child_update = update.with_endpoints(Ok(Vec::new()));
                child_update.resolution_note =
                    aggregate.resolution_note.as_deref().map(str::to_string);
                (config, child_update)
            }
        };
        self.last_cluster_config = Some(cluster_config);

        let child_config = match serde_json::from_value::<ParsedLbConfig>(child_config) {
            Ok(parsed) => parsed,
            Err(err) => {
                // Should never happen: the generated config is always valid
                // if its policies are registered.
                self.reset_state();
                return Err(Self::report_transient_failure(
                    StatusCodeError::Internal,
                    format!(
                        "{POLICY_NAME}: failed to parse generated child config for cluster {cluster_name}: {err}"
                    ),
                    channel_controller,
                ));
            }
        };
        self.update_child(child_config, child_update, channel_controller)
    }

    fn work(&mut self, data: Option<WorkData>, channel_controller: &mut dyn ChannelController) {
        let Some(data) = data else {
            debug_assert!(false, "{POLICY_NAME}: work called with None value");
            return;
        };
        // Work scheduled by a child that has since been destroyed is dropped.
        let Some(child) = &mut self.child else {
            return;
        };
        if child.try_work(data, channel_controller).is_ok() && child.take_updated() {
            channel_controller.update_picker(child.state().clone());
        }
    }

    fn exit_idle(&mut self, channel_controller: &mut dyn ChannelController) {
        let Some(child) = &mut self.child else {
            return;
        };
        child.exit_idle(channel_controller);
        if child.take_updated() {
            channel_controller.update_picker(child.state().clone());
        }
    }
}

/// Returns whether two [`ClusterConfig`]s represent the same unchanged leaf
/// cluster.
///
/// The dependency manager allocates a new [`ClusterConfig`] per snapshot while
/// sharing the underlying `Arc`s for unchanged CDS/EDS/DNS resources; pointer
/// equality on those `Arc`s detects unchanged leaf clusters in O(1) without
/// requiring `PartialEq` on the resource types.
fn leaf_cluster_config_unchanged(prev: &ClusterConfig, curr: &ClusterConfig) -> bool {
    let (ClusterChildren::Leaf(prev_leaf), ClusterChildren::Leaf(curr_leaf)) =
        (&prev.children, &curr.children)
    else {
        return false;
    };
    Arc::ptr_eq(&prev.cluster, &curr.cluster)
        && prev_leaf.resolution_note == curr_leaf.resolution_note
        && match (&prev_leaf.source, &curr_leaf.source) {
            (None, None) => true,
            (Some(LeafEndpointSource::Eds(a)), Some(LeafEndpointSource::Eds(b))) => {
                Arc::ptr_eq(a, b)
            }
            (Some(LeafEndpointSource::LogicalDns(a)), Some(LeafEndpointSource::LogicalDns(b))) => {
                Arc::ptr_eq(a, b)
            }
            _ => false,
        }
}

/// Picker that fails every RPC with `status`.
#[derive(Debug)]
struct TransientFailurePicker {
    status: StatusError,
}

impl Picker for TransientFailurePicker {
    fn pick(&self, _options: PickOptions<'_>) -> PickResult {
        PickResult::Fail(self.status.clone())
    }
}

/// The child numbers assigned to a leaf cluster's priorities, used to name
/// the `priority_experimental` children (gRFC A37, gRFC A56, gRFC A74).
///
/// Keeping a priority's child name stable when its localities move between
/// priorities avoids tearing down the child policy and its subchannels.
#[derive(Debug, Default)]
struct ChildNameState {
    /// The child number of each priority, indexed by priority.
    priority_child_numbers: Vec<usize>,
    /// The localities in each priority, indexed by priority.
    priority_localities: Vec<Vec<Locality>>,
    /// The lowest child number that may be assigned to a new child.
    next_available_child_number: usize,
}

impl ChildNameState {
    /// Assigns child numbers to `new_priorities`, the localities in each
    /// priority of a new update, reusing the previous update's child numbers
    /// where possible.
    fn update(&mut self, new_priorities: Vec<Vec<Locality>>) {
        // Index the previous update's assignments in both directions.
        let mut locality_child_map: HashMap<&Locality, usize> = HashMap::new();
        let mut child_locality_map: HashMap<usize, Vec<&Locality>> = HashMap::new();
        for (&child_number, localities) in self
            .priority_child_numbers
            .iter()
            .zip(&self.priority_localities)
        {
            for locality in localities {
                locality_child_map.insert(locality, child_number);
                child_locality_map
                    .entry(child_number)
                    .or_default()
                    .push(locality);
            }
        }

        let mut next_available_child_number = self.next_available_child_number;
        let mut priority_child_numbers = Vec::with_capacity(new_priorities.len());
        for localities in &new_priorities {
            let mut child_number = None;
            for locality in localities {
                if child_number.is_some() {
                    // This locality now belongs to this priority's child, so a
                    // later priority must not reuse its old child number.
                    locality_child_map.remove(locality);
                } else if let Some(old_child_number) = locality_child_map.remove(locality) {
                    // Reuse the locality's old child number. Remove every
                    // locality that used to be in it, so that a later
                    // priority can't claim it too.
                    child_number = Some(old_child_number);
                    for old_locality in child_locality_map
                        .get(&old_child_number)
                        .into_iter()
                        .flatten()
                    {
                        locality_child_map.remove(old_locality);
                    }
                }
            }
            let child_number = child_number.unwrap_or_else(|| {
                // Assign the lowest child number not used by the previous
                // update or already assigned in this one.
                let mut child_number = next_available_child_number;
                while child_locality_map.contains_key(&child_number) {
                    child_number += 1;
                }
                next_available_child_number = child_number + 1;
                child_locality_map.insert(child_number, Vec::new());
                child_number
            });
            priority_child_numbers.push(child_number);
        }

        self.priority_child_numbers = priority_child_numbers;
        self.priority_localities = new_priorities;
        self.next_available_child_number = next_available_child_number;
    }
}

/// Returns the name of the `priority_experimental` child with `child_number`.
fn priority_child_name(cluster_name: &str, child_number: usize) -> String {
    format!("{{cluster={cluster_name}, child_number={child_number}}}")
}

/// A locality in a leaf cluster's priority, with its usable endpoints.
#[derive(Debug)]
struct PriorityLocality {
    locality: Locality,
    weight: u32,
    endpoints: Vec<Endpoint>,
}

/// Groups a leaf cluster's endpoints by priority, then by locality.
///
/// Localities within a priority are sorted by name, so that the output (and
/// thus child number assignment) doesn't depend on their order in the EDS
/// resource. If there are no endpoints, returns a single priority with no
/// localities, so that the child policy tree is still created (gRFC A37).
fn priorities_from_source(source: Option<&LeafEndpointSource>) -> Vec<Vec<PriorityLocality>> {
    let mut priorities: Vec<Vec<PriorityLocality>> = match source {
        Some(LeafEndpointSource::Eds(eds)) => {
            let mut priorities: Vec<Vec<PriorityLocality>> = Vec::new();
            for locality in &eds.localities {
                let priority = locality.priority as usize;
                if priorities.len() <= priority {
                    priorities.resize_with(priority + 1, Vec::new);
                }
                let endpoints = locality
                    .endpoints
                    .iter()
                    // TODO: pass DRAINING endpoints through once
                    // `xds_override_host` exists to filter them (gRFC A55).
                    .filter(|e| {
                        matches!(
                            e.health_status,
                            HealthStatus::Unknown | HealthStatus::Healthy
                        )
                    })
                    .map(|e| new_endpoint(vec![e.address.to_address()], e.health_status))
                    .collect();
                priorities[priority].push(PriorityLocality {
                    locality: locality.locality.clone(),
                    weight: locality.load_balancing_weight,
                    endpoints,
                });
            }
            for localities in &mut priorities {
                localities
                    .sort_by(|a, b| locality_key(&a.locality).cmp(&locality_key(&b.locality)));
            }
            priorities
        }
        // A LOGICAL_DNS cluster has a single priority containing a single
        // unnamed locality, with one endpoint holding every resolved address
        // (gRFC A61).
        Some(LeafEndpointSource::LogicalDns(addresses)) => {
            let endpoints = if addresses.is_empty() {
                Vec::new()
            } else {
                vec![new_endpoint(
                    addresses.iter().map(EndpointAddress::to_address).collect(),
                    HealthStatus::Unknown,
                )]
            };
            vec![vec![PriorityLocality {
                locality: Locality {
                    region: String::new(),
                    zone: String::new(),
                    sub_zone: String::new(),
                },
                weight: 1,
                endpoints,
            }]]
        }
        None => Vec::new(),
    };
    if priorities.is_empty() {
        priorities.push(Vec::new());
    }
    priorities
}

fn locality_key(locality: &Locality) -> (&str, &str, &str) {
    (&locality.region, &locality.zone, &locality.sub_zone)
}

/// Returns an endpoint with `addresses`, annotated with `health_status`.
fn new_endpoint(addresses: Vec<Address>, health_status: HealthStatus) -> Endpoint {
    let mut endpoint = Endpoint::default();
    endpoint.addresses = addresses;
    endpoint.attributes = Attributes::new().add(health_status);
    endpoint
}

/// Flattens `priorities` into a single endpoint list, annotating each
/// endpoint with its locality, locality weight, and the hierarchical path
/// `[<priority child name>, <locality name>]` that routes it through
/// `priority_experimental` and `weighted_target_experimental` (gRFC A56).
fn flatten_endpoints(
    priorities: Vec<Vec<PriorityLocality>>,
    child_names: &[String],
) -> Vec<Endpoint> {
    let mut flattened = Vec::new();
    for (localities, child_name) in priorities.into_iter().zip(child_names) {
        for PriorityLocality {
            locality,
            weight,
            endpoints,
        } in localities
        {
            let locality_name = locality.to_string();
            for mut endpoint in endpoints {
                endpoint.attributes = endpoint.attributes.add(locality.clone());
                let endpoint = set_locality_weight(endpoint, weight);
                flattened.push(set_path_in_endpoint(
                    endpoint,
                    vec![child_name.clone(), locality_name.clone()],
                ));
            }
        }
    }
    flattened
}

/// Returns the LB policy config used for each priority of a leaf cluster:
/// `xds_wrr_locality` with `round_robin`, the policy that gRFC A52 maps the
/// default `Cluster.lb_policy` (`ROUND_ROBIN`) to.
fn default_xds_lb_policy() -> Value {
    json!([{
        WRR_LOCALITY_POLICY_NAME: {
            "childPolicy": [{ RR_POLICY_NAME: {} }]
        }
    }])
}

/// Builds a leaf cluster's child policy config (gRFC A74, gRFC A75):
/// `xds_cluster_impl` wrapping `priority_experimental`, which has one child
/// per entry of `child_names` running `xds_lb_policy`.
fn leaf_child_config(
    top_level_policy_name: &str,
    cluster_name: &str,
    child_names: &[String],
    ignore_reresolution_requests: bool,
    xds_lb_policy: &Value,
) -> Value {
    let children: serde_json::Map<String, Value> = child_names
        .iter()
        .map(|name| {
            (
                name.clone(),
                json!({
                    "config": xds_lb_policy,
                    "ignoreReresolutionRequests": ignore_reresolution_requests,
                }),
            )
        })
        .collect();
    let priority = json!([{
        PRIORITY_POLICY_NAME: {
            "children": children,
            "priorities": child_names,
        }
    }]);
    json!([{
        top_level_policy_name: {
            "cluster": cluster_name,
            "childPolicy": priority,
        }
    }])
}

/// Builds an aggregate cluster's child policy config (gRFC A75): a
/// `priority_experimental` policy with a `cds_experimental` child for each
/// underlying leaf cluster, in priority order.
fn aggregate_child_config(top_level_policy_name: &str, leaf_clusters: &[String]) -> Value {
    let children: serde_json::Map<String, Value> = leaf_clusters
        .iter()
        .map(|cluster| {
            (
                cluster.clone(),
                json!({
                    "config": [{ POLICY_NAME: { "cluster": cluster } }],
                }),
            )
        })
        .collect();
    json!([{
        top_level_policy_name: {
            "children": children,
            "priorities": leaf_clusters,
        }
    }])
}

/// Registers `cds_experimental` in the global LB policy registry.
pub(crate) fn reg() {
    GLOBAL_LB_REGISTRY.add_builder(CdsBuilder);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::collections::HashSet;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;
    use std::task::Context;
    use std::task::Poll;
    use std::task::Waker;

    use grpc::__unstable::client::load_balancing::endpoint_filtering::group_by_path;
    use grpc::__unstable::client::load_balancing::subchannel::SubchannelState;
    use grpc::__unstable::client::load_balancing::test_utils;
    use grpc::__unstable::client::load_balancing::test_utils::TestEnv;
    use grpc::__unstable::client::name_resolution::ResolverUpdateAttributes;
    use grpc::client::CallOptions;
    use grpc::client::RequestHeaders;
    use grpc::rt::test_runtime;

    use super::*;
    use crate::dependency_manager::new_test_subscriber;
    use crate::load_balancing::wrr_locality::locality_weight;
    use crate::resource::ClusterResource;
    use crate::resource::DEFAULT_MAX_CONCURRENT_REQUESTS;
    use crate::resource::DomainMatcher;
    use crate::resource::EndpointsResource;
    use crate::resource::LbEndpoint;
    use crate::resource::ListenerResource;
    use crate::resource::LocalityLbEndpoints;
    use crate::resource::RouteConfigResource;
    use crate::resource::RouteSource;
    use crate::resource::VirtualHost;
    use crate::xds_config::AggregateClusters;
    use crate::xds_config::ClusterResolutionError;
    use crate::xds_config::ClusterResult;

    #[test]
    fn parse_config() {
        let builder = CdsBuilder;
        assert_eq!(builder.name(), "cds_experimental");
        let parse =
            |json: Value| builder.parse_config(&LbConfigJson::new(&json.to_string()).unwrap());

        let config = parse(json!({ "cluster": "cluster_a" })).expect("valid config");
        assert_eq!(config.cluster, "cluster_a");
        assert!(!config.is_dynamic);

        let config =
            parse(json!({ "cluster": "cluster_a", "isDynamic": true })).expect("valid config");
        assert!(config.is_dynamic);

        assert!(
            parse(json!({ "cluster": "" }))
                .unwrap_err()
                .contains("'cluster' must be non-empty")
        );
        assert!(parse(json!({})).unwrap_err().contains("invalid config"));
        assert!(
            parse(json!({ "cluster": "a", "isDynamic": "yes" }))
                .unwrap_err()
                .contains("invalid config")
        );
    }

    #[test]
    fn leaf_eds_cluster_builds_child_config_and_endpoints() {
        let (mut t, recorder) = new_env("cds_test_leaf_eds");
        let clusters = vec![eds_cluster(
            "cluster_a",
            vec![
                locality("r2", 0, 20, vec![("10.0.0.2", 80, HealthStatus::Healthy)]),
                locality(
                    "r1",
                    0,
                    10,
                    vec![
                        ("10.0.0.1", 80, HealthStatus::Unknown),
                        ("10.0.0.8", 80, HealthStatus::Unhealthy),
                        ("10.0.0.9", 80, HealthStatus::Draining),
                        ("2001:db8::1", 80, HealthStatus::Healthy),
                    ],
                ),
                locality(
                    "r3",
                    1,
                    5,
                    vec![("backend.example.com", 443, HealthStatus::Healthy)],
                ),
            ],
            Some("eds note"),
        )];
        let mut update = xds_update(clusters);
        update.resolution_note = Some("lds note".to_string());
        t.policy
            .resolver_update(update, &static_config("cluster_a"), &mut t.tcc)
            .expect("update should succeed");
        t.expect_queuing_picker();
        t.expect_no_events();

        let (update, config) = recorder.take_single();
        let c0 = "{cluster=cluster_a, child_number=0}";
        let c1 = "{cluster=cluster_a, child_number=1}";
        let xds_lb_policy = json!([{
            "xds_wrr_locality_experimental": { "childPolicy": [{ "round_robin": {} }] }
        }]);
        assert_eq!(
            config,
            json!({
                "cluster": "cluster_a",
                "childPolicy": [{
                    "priority_experimental": {
                        "children": {
                            c0: { "config": xds_lb_policy, "ignoreReresolutionRequests": true },
                            c1: { "config": xds_lb_policy, "ignoreReresolutionRequests": true },
                        },
                        "priorities": [c0, c1],
                    }
                }],
            })
        );
        assert_eq!(
            update.resolution_note.as_deref(),
            Some("lds note; eds note")
        );
        // The XdsConfig is passed down for `xds_cluster_impl`.
        assert!(update.attributes.get::<XdsConfig>().is_some());

        // Endpoints are flattened in priority order, then locality name order,
        // skipping endpoints that are neither HEALTHY nor UNKNOWN.
        let endpoints = update.endpoints.expect("endpoints");
        assert_eq!(
            endpoints.iter().map(endpoint_address).collect::<Vec<_>>(),
            vec![
                "10.0.0.1:80",
                "[2001:db8::1]:80",
                "10.0.0.2:80",
                "backend.example.com:443"
            ]
        );
        let summary: Vec<_> = endpoints
            .iter()
            .map(|e| {
                (
                    e.attributes.get::<Locality>().unwrap().region.clone(),
                    locality_weight(e).unwrap(),
                    *e.attributes.get::<HealthStatus>().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                ("r1".to_string(), 10, HealthStatus::Unknown),
                ("r1".to_string(), 10, HealthStatus::Healthy),
                ("r2".to_string(), 20, HealthStatus::Healthy),
                ("r3".to_string(), 5, HealthStatus::Healthy),
            ]
        );

        // Each endpoint's hierarchical path is [priority child, locality].
        assert_eq!(
            endpoint_paths(endpoints),
            BTreeMap::from([
                (
                    (c0.to_string(), locality_name("r1")),
                    vec!["10.0.0.1:80".to_string(), "[2001:db8::1]:80".to_string()]
                ),
                (
                    (c0.to_string(), locality_name("r2")),
                    vec!["10.0.0.2:80".to_string()]
                ),
                (
                    (c1.to_string(), locality_name("r3")),
                    vec!["backend.example.com:443".to_string()]
                ),
            ])
        );
    }

    #[test]
    fn logical_dns_cluster_uses_single_endpoint_and_allows_reresolution() {
        let (mut t, recorder) = new_env("cds_test_logical_dns");
        let update = xds_update(vec![dns_cluster(
            "dns_cluster",
            &[("10.0.0.1", 443), ("10.0.0.2", 443)],
        )]);
        t.policy
            .resolver_update(update, &static_config("dns_cluster"), &mut t.tcc)
            .expect("update should succeed");
        t.expect_queuing_picker();

        let (update, config) = recorder.take_single();
        let c0 = "{cluster=dns_cluster, child_number=0}";
        let priority = &config["childPolicy"][0]["priority_experimental"];
        assert_eq!(priority["priorities"], json!([c0]));
        assert_eq!(
            priority["children"][c0]["ignoreReresolutionRequests"],
            json!(false)
        );

        let endpoints = update.endpoints.expect("endpoints");
        assert_eq!(endpoints.len(), 1);
        assert_eq!(
            endpoints[0]
                .addresses
                .iter()
                .map(|a| a.address.to_string())
                .collect::<Vec<_>>(),
            vec!["10.0.0.1:443", "10.0.0.2:443"]
        );
        assert_eq!(locality_weight(&endpoints[0]), Some(1));
        let empty_locality = "{region=\"\", zone=\"\", sub_zone=\"\"}".to_string();
        assert_eq!(
            endpoint_paths(endpoints),
            BTreeMap::from([(
                (c0.to_string(), empty_locality),
                vec!["10.0.0.1:443".to_string()]
            )])
        );
    }

    #[test]
    fn missing_endpoints_create_single_empty_priority() {
        for (name, source) in [
            ("unresolved", None),
            (
                "empty",
                Some(LeafEndpointSource::Eds(Arc::new(EndpointsResource {
                    cluster_name: "empty".to_string(),
                    localities: Vec::new(),
                    drop_overloads: Vec::new(),
                }))),
            ),
        ] {
            let (mut t, recorder) = new_env("cds_test_missing_endpoints");
            let update = xds_update(vec![leaf_cluster(name, eds_discovery(name), source, None)]);
            t.policy
                .resolver_update(update, &static_config(name), &mut t.tcc)
                .expect("update should succeed");

            let (update, config) = recorder.take_single();
            let priority = &config["childPolicy"][0]["priority_experimental"];
            assert_eq!(
                priority["priorities"],
                json!([format!("{{cluster={name}, child_number=0}}")])
            );
            assert_eq!(update.endpoints, Ok(Vec::new()));
        }
    }

    #[test]
    fn child_numbers_follow_localities_across_updates() {
        let a = test_locality("a");
        let b = test_locality("b");
        let c = test_locality("c");
        let mut state = ChildNameState::default();

        state.update(vec![vec![a.clone()], vec![b.clone()]]);
        assert_eq!(state.priority_child_numbers, vec![0, 1]);

        // Swapping localities between priorities swaps their child numbers.
        state.update(vec![vec![b.clone()], vec![a.clone()]]);
        assert_eq!(state.priority_child_numbers, vec![1, 0]);

        // A new highest priority gets a new child number; the others keep
        // theirs.
        state.update(vec![vec![c.clone()], vec![b.clone()], vec![a.clone()]]);
        assert_eq!(state.priority_child_numbers, vec![2, 1, 0]);

        // Merging priorities keeps the child number of the first locality
        // found with one.
        state.update(vec![vec![a.clone(), b.clone(), c.clone()]]);
        assert_eq!(state.priority_child_numbers, vec![0]);

        // Splitting it again: `a` keeps child 0, which also contained `b` and
        // `c`, so they can't reuse it and get new child numbers. Numbers are
        // never reused while `next_available_child_number` moves forward.
        state.update(vec![vec![a.clone()], vec![b.clone()], vec![c.clone()]]);
        assert_eq!(state.priority_child_numbers, vec![0, 3, 4]);

        // A priority containing a locality that moved into an earlier
        // priority can't reuse that locality's old child number.
        state.update(vec![vec![b.clone(), c.clone()], vec![c.clone()]]);
        assert_eq!(state.priority_child_numbers, vec![3, 5]);

        // Unrelated localities get new child numbers.
        state.update(vec![vec![test_locality("d")]]);
        assert_eq!(state.priority_child_numbers, vec![6]);
    }

    #[test]
    fn child_numbers_skip_numbers_still_in_use() {
        let mut state = ChildNameState {
            priority_child_numbers: vec![0, 1],
            priority_localities: vec![vec![test_locality("a")], vec![test_locality("b")]],
            next_available_child_number: 0,
        };
        state.update(vec![
            vec![test_locality("x")],
            vec![test_locality("a")],
            vec![test_locality("y")],
        ]);
        assert_eq!(state.priority_child_numbers, vec![2, 0, 3]);
        assert_eq!(state.next_available_child_number, 4);
    }

    #[test]
    fn priority_child_names_are_stable_through_updates() {
        let (mut t, recorder) = new_env("cds_test_stable_names");
        let send = |t: &mut TestEnv<CdsPolicy>, localities| {
            let update = xds_update(vec![eds_cluster("c", localities, None)]);
            t.policy
                .resolver_update(update, &static_config("c"), &mut t.tcc)
                .expect("update should succeed");
            let (_, config) = recorder.take_single();
            config["childPolicy"][0]["priority_experimental"]["priorities"].clone()
        };
        let ep = |host| vec![(host, 80, HealthStatus::Healthy)];
        assert_eq!(
            send(
                &mut t,
                vec![
                    locality("a", 0, 1, ep("1.1.1.1")),
                    locality("b", 1, 1, ep("2.2.2.2"))
                ]
            ),
            json!(["{cluster=c, child_number=0}", "{cluster=c, child_number=1}"])
        );
        assert_eq!(
            send(
                &mut t,
                vec![
                    locality("b", 0, 1, ep("2.2.2.2")),
                    locality("a", 1, 1, ep("1.1.1.1"))
                ]
            ),
            json!(["{cluster=c, child_number=1}", "{cluster=c, child_number=0}"])
        );
    }

    #[test]
    fn unchanged_leaf_cluster_does_not_update_child() {
        let (mut t, recorder) = new_env("cds_test_unchanged_leaf");
        let localities = vec![locality(
            "r1",
            0,
            1,
            vec![("10.0.0.1", 80, HealthStatus::Healthy)],
        )];
        let update = xds_update(vec![eds_cluster("c", localities.clone(), None)]);

        t.policy
            .resolver_update(update.clone(), &static_config("c"), &mut t.tcc)
            .unwrap();
        t.expect_queuing_picker();
        assert_eq!(recorder.count(), 1);

        // An identical cluster config is ignored.
        t.policy
            .resolver_update(update, &static_config("c"), &mut t.tcc)
            .unwrap();
        t.expect_no_events();
        assert_eq!(recorder.count(), 1);

        // A changed cluster config reaches the child.
        let mut localities = localities;
        localities[0].load_balancing_weight = 2;
        let update = xds_update(vec![eds_cluster("c", localities, None)]);
        t.policy
            .resolver_update(update, &static_config("c"), &mut t.tcc)
            .unwrap();
        assert_eq!(recorder.count(), 2);
    }

    #[test]
    fn aggregate_cluster_builds_priority_of_cds_children() {
        let (mut t, recorder) = new_env("cds_test_aggregate");
        let mut update = xds_update(vec![aggregate_cluster(
            "agg",
            &["leaf_1", "leaf_2"],
            Some("aggregate note"),
        )]);
        update.resolution_note = Some("parent note".to_string());
        update.endpoints = Ok(vec![Endpoint::default()]);
        t.policy
            .resolver_update(update.clone(), &static_config("agg"), &mut t.tcc)
            .expect("update should succeed");
        t.expect_queuing_picker();

        let (child_update, config) = recorder.take_single();
        assert_eq!(
            config,
            json!({
                "children": {
                    "leaf_1": { "config": [{ "cds_experimental": { "cluster": "leaf_1" } }] },
                    "leaf_2": { "config": [{ "cds_experimental": { "cluster": "leaf_2" } }] },
                },
                "priorities": ["leaf_1", "leaf_2"],
            })
        );
        assert_eq!(child_update.endpoints, Ok(Vec::new()));
        assert_eq!(
            child_update.resolution_note.as_deref(),
            Some("aggregate note")
        );
        assert!(child_update.attributes.get::<XdsConfig>().is_some());

        // Aggregate clusters are always passed to the child, even when
        // unchanged, since their leaf clusters may have changed.
        t.policy
            .resolver_update(update, &static_config("agg"), &mut t.tcc)
            .unwrap();
        assert_eq!(recorder.count(), 1);
    }

    #[test]
    fn switching_to_aggregate_resets_child_numbers() {
        let (mut t, recorder) = new_env("cds_test_reset_numbers");
        let ep = vec![("10.0.0.1", 80, HealthStatus::Healthy)];
        let priorities_of = |config: &Value| {
            config["childPolicy"][0]["priority_experimental"]["priorities"].clone()
        };

        for region in ["r1", "r2"] {
            let update = xds_update(vec![eds_cluster(
                "c",
                vec![locality(region, 0, 1, ep.clone())],
                None,
            )]);
            t.policy
                .resolver_update(update, &static_config("c"), &mut t.tcc)
                .unwrap();
        }
        let (_, config) = recorder.take_last();
        assert_eq!(
            priorities_of(&config),
            json!(["{cluster=c, child_number=1}"])
        );

        let update = xds_update(vec![aggregate_cluster("c", &["leaf"], None)]);
        t.policy
            .resolver_update(update, &static_config("c"), &mut t.tcc)
            .unwrap();

        let update = xds_update(vec![eds_cluster("c", vec![locality("r3", 0, 1, ep)], None)]);
        t.policy
            .resolver_update(update, &static_config("c"), &mut t.tcc)
            .unwrap();
        let (_, config) = recorder.take_last();
        assert_eq!(
            priorities_of(&config),
            json!(["{cluster=c, child_number=0}"])
        );
    }

    #[test]
    fn missing_xds_config_reports_internal_error() {
        let (mut t, _recorder) = new_env("cds_test_missing_xds_config");
        let err = t
            .policy
            .resolver_update(ResolverUpdate::default(), &static_config("c"), &mut t.tcc)
            .unwrap_err();
        assert_eq!(
            err,
            "cds_experimental: xDS config not passed for cluster 'c'"
        );
        expect_failing_picker_with_code(&mut t, StatusCodeError::Internal, &err);
        t.expect_no_events();
    }

    #[test]
    fn missing_static_cluster_fails_and_destroys_child() {
        let (mut t, recorder) = new_env("cds_test_missing_static");
        let good = xds_update(vec![dns_cluster("c", &[("10.0.0.1", 80)])]);
        t.policy
            .resolver_update(good.clone(), &static_config("c"), &mut t.tcc)
            .unwrap();
        t.expect_queuing_picker();
        assert_eq!(recorder.builds(), 1);

        let err = t
            .policy
            .resolver_update(xds_update(Vec::new()), &static_config("c"), &mut t.tcc)
            .unwrap_err();
        assert_eq!(err, "xDS config has no entry for static cluster c");
        t.expect_failing_picker(&err);
        t.expect_no_events();

        // The child was destroyed, so the same config creates a new one rather
        // than being skipped as unchanged.
        t.policy
            .resolver_update(good, &static_config("c"), &mut t.tcc)
            .unwrap();
        t.expect_queuing_picker();
        assert_eq!(recorder.builds(), 2);
    }

    #[test]
    fn cluster_error_fails_and_destroys_child() {
        let (mut t, recorder) = new_env("cds_test_cluster_error");
        t.policy
            .resolver_update(
                xds_update(vec![dns_cluster("c", &[("10.0.0.1", 80)])]),
                &static_config("c"),
                &mut t.tcc,
            )
            .unwrap();
        t.expect_queuing_picker();

        let err = t
            .policy
            .resolver_update(
                xds_update(vec![(
                    "c",
                    Err(ClusterResolutionError::new("CDS resource does not exist")),
                )]),
                &static_config("c"),
                &mut t.tcc,
            )
            .unwrap_err();
        assert_eq!(err, "cluster c: CDS resource does not exist");
        t.expect_failing_picker(&err);
        t.expect_no_events();
        assert!(t.policy.child.is_none());
        assert_eq!(recorder.builds(), 1);
    }

    #[test]
    fn cluster_name_change_is_rejected() {
        let (mut t, _recorder) = new_env("cds_test_name_change");
        t.policy
            .resolver_update(
                xds_update(vec![dns_cluster("a", &[("10.0.0.1", 80)])]),
                &static_config("a"),
                &mut t.tcc,
            )
            .unwrap();
        t.expect_queuing_picker();

        let err = t
            .policy
            .resolver_update(
                xds_update(vec![dns_cluster("b", &[("10.0.0.1", 80)])]),
                &static_config("b"),
                &mut t.tcc,
            )
            .unwrap_err();
        assert_eq!(err, "cds_experimental: cluster changed from 'a' to 'b'");
        expect_failing_picker_with_code(&mut t, StatusCodeError::Internal, &err);
    }

    #[test]
    fn dynamic_cluster_without_subscriber_reports_internal_error() {
        let (mut t, _recorder) = new_env("cds_test_dynamic_no_subscriber");
        let err = t
            .policy
            .resolver_update(xds_update(Vec::new()), &dynamic_config("c"), &mut t.tcc)
            .unwrap_err();
        assert_eq!(
            err,
            "cds_experimental: cluster subscriber not passed for dynamic cluster 'c'"
        );
        expect_failing_picker_with_code(&mut t, StatusCodeError::Internal, &err);
    }

    #[test]
    fn dynamic_cluster_subscribes_once_and_waits_for_cluster() {
        let (mut t, recorder) = new_env("cds_test_dynamic");
        let (subscriber, mut watch) = new_test_subscriber();
        let mut cx = Context::from_waker(Waker::noop());
        let with_subscriber = |mut update: ResolverUpdate| {
            update.attributes = update.attributes.add(subscriber.clone());
            update
        };

        // The cluster isn't in the XdsConfig yet: the update is ignored.
        t.policy
            .resolver_update(
                with_subscriber(xds_update(Vec::new())),
                &dynamic_config("c"),
                &mut t.tcc,
            )
            .expect("missing dynamic cluster should be ignored");
        t.expect_no_events();
        assert_eq!(recorder.count(), 0);
        assert_eq!(
            watch.poll_changed(&mut cx),
            Poll::Ready(HashSet::from([Arc::from("c")]))
        );

        // Once it arrives, the child is created. No new subscription is made.
        t.policy
            .resolver_update(
                with_subscriber(xds_update(vec![dns_cluster("c", &[("10.0.0.1", 80)])])),
                &dynamic_config("c"),
                &mut t.tcc,
            )
            .unwrap();
        t.expect_queuing_picker();
        assert_eq!(recorder.count(), 1);
        assert_eq!(watch.poll_changed(&mut cx), Poll::Pending);

        // Dropping the policy releases the subscription.
        drop(t);
        assert_eq!(watch.poll_changed(&mut cx), Poll::Ready(HashSet::new()));
    }

    #[tokio::test]
    async fn leaf_cluster_connects_through_real_child_policies() {
        let mut t = new_real_env();
        let update = xds_update(vec![eds_cluster(
            "c",
            vec![locality(
                "r1",
                0,
                1,
                vec![("127.0.0.1", 8080, HealthStatus::Healthy)],
            )],
            None,
        )]);
        t.policy
            .resolver_update(update, &static_config("c"), &mut t.tcc)
            .expect("update should succeed");
        let subchannel = t.expect_new_subchannel_for("127.0.0.1:8080");
        t.expect_connect_to("127.0.0.1:8080");
        t.expect_queuing_picker();
        t.expect_no_events();

        t.send_subchannel_update(&subchannel, &SubchannelState::ready());
        t.expect_ready_picker(&subchannel);
        t.expect_no_events();
    }

    #[tokio::test]
    async fn aggregate_cluster_connects_to_first_leaf_through_real_child_policies() {
        let mut t = new_real_env();
        let endpoint = |host| {
            vec![locality(
                "r1",
                0,
                1,
                vec![(host, 8080, HealthStatus::Healthy)],
            )]
        };
        let update = xds_update(vec![
            aggregate_cluster("agg", &["leaf_1", "leaf_2"], None),
            eds_cluster("leaf_1", endpoint("127.0.0.1"), None),
            eds_cluster("leaf_2", endpoint("127.0.0.2"), None),
        ]);
        t.policy
            .resolver_update(update, &static_config("agg"), &mut t.tcc)
            .expect("update should succeed");
        let subchannel = t.expect_new_subchannel_for("127.0.0.1:8080");
        t.expect_connect_to("127.0.0.1:8080");
        t.expect_queuing_picker();
        t.expect_no_events();

        t.send_subchannel_update(&subchannel, &SubchannelState::ready());
        t.expect_ready_picker(&subchannel);
        t.expect_no_events();
    }

    // --- Test helpers ---

    fn static_config(cluster: &str) -> CdsConfig {
        CdsConfig {
            cluster: cluster.to_string(),
            is_dynamic: false,
        }
    }

    fn dynamic_config(cluster: &str) -> CdsConfig {
        CdsConfig {
            cluster: cluster.to_string(),
            is_dynamic: true,
        }
    }

    /// Creates a policy whose leaf and aggregate child policies are a
    /// recording policy registered as `child_policy_name`.
    fn new_env(child_policy_name: &'static str) -> (TestEnv<CdsPolicy>, Recorder) {
        let recorder = Recorder::default();
        GLOBAL_LB_REGISTRY.add_builder(RecordingBuilder {
            name: child_policy_name,
            recorder: recorder.clone(),
        });
        let t = TestEnv::new(|work_scheduler| {
            CdsPolicy::new(
                LbPolicyOptions {
                    work_scheduler,
                    runtime: test_runtime(),
                },
                ChildPolicyNames {
                    leaf: child_policy_name,
                    aggregate: child_policy_name,
                },
            )
        });
        (t, recorder)
    }

    /// Creates a policy using the real child policy tree.
    fn new_real_env() -> TestEnv<CdsPolicy> {
        test_utils::register_default_policies();
        crate::load_balancing::register();
        TestEnv::new(|work_scheduler| {
            CdsBuilder.build(LbPolicyOptions {
                work_scheduler,
                runtime: test_runtime(),
            })
        })
    }

    fn expect_failing_picker_with_code(
        t: &mut TestEnv<CdsPolicy>,
        code: StatusCodeError,
        message: &str,
    ) {
        let picker = t.expect_picker_state(ConnectivityState::TransientFailure);
        let req = RequestHeaders::new();
        let opts = CallOptions::new();
        match picker.pick(PickOptions::new(&req, &opts)) {
            PickResult::Fail(status) => {
                assert_eq!(status.code(), code);
                assert_eq!(status.message(), message);
            }
            other => panic!("expected Fail, got {other:?}"),
        }
    }

    fn xds_update(clusters: Vec<(&str, ClusterResult)>) -> ResolverUpdate {
        let route_config = Arc::new(RouteConfigResource {
            name: "routes".to_string(),
            virtual_hosts: vec![VirtualHost {
                name: "vh".to_string(),
                domains: vec![DomainMatcher::Universal],
                routes: Vec::new(),
            }],
        });
        let listener = Arc::new(ListenerResource {
            name: "listener".to_string(),
            route_source: RouteSource::Inline(Arc::clone(&route_config)),
        });
        let clusters = clusters
            .into_iter()
            .map(|(name, result)| (name.to_string(), result))
            .collect();
        let xds_config =
            XdsConfig::try_new(listener, route_config, 0, clusters).expect("valid XdsConfig");
        let mut update = ResolverUpdate::default();
        update.attributes = ResolverUpdateAttributes::new().add(xds_config);
        update
    }

    fn eds_discovery(name: &str) -> ClusterDiscovery {
        ClusterDiscovery::Eds {
            eds_service_name: name.to_string(),
            raw_eds_service_name: String::new(),
        }
    }

    fn leaf_cluster<'a>(
        name: &'a str,
        discovery: ClusterDiscovery,
        source: Option<LeafEndpointSource>,
        note: Option<&str>,
    ) -> (&'a str, ClusterResult) {
        (
            name,
            Ok(Arc::new(ClusterConfig {
                cluster: Arc::new(ClusterResource {
                    name: name.to_string(),
                    discovery,
                    max_concurrent_requests: DEFAULT_MAX_CONCURRENT_REQUESTS,
                }),
                children: ClusterChildren::Leaf(LeafEndpoints {
                    source,
                    resolution_note: note.map(Arc::from),
                }),
            })),
        )
    }

    fn eds_cluster<'a>(
        name: &'a str,
        localities: Vec<LocalityLbEndpoints>,
        note: Option<&str>,
    ) -> (&'a str, ClusterResult) {
        let source = LeafEndpointSource::Eds(Arc::new(EndpointsResource {
            cluster_name: name.to_string(),
            localities,
            drop_overloads: Vec::new(),
        }));
        leaf_cluster(name, eds_discovery(name), Some(source), note)
    }

    fn dns_cluster<'a>(name: &'a str, addresses: &[(&str, u16)]) -> (&'a str, ClusterResult) {
        let addresses: Arc<[EndpointAddress]> = addresses
            .iter()
            .map(|&(host, port)| EndpointAddress {
                host: host.to_string(),
                port,
            })
            .collect();
        leaf_cluster(
            name,
            ClusterDiscovery::LogicalDns {
                hostname: "example.com".to_string(),
                port: 443,
            },
            Some(LeafEndpointSource::LogicalDns(addresses)),
            None,
        )
    }

    fn aggregate_cluster<'a>(
        name: &'a str,
        leaves: &[&str],
        note: Option<&str>,
    ) -> (&'a str, ClusterResult) {
        let leaves: Vec<String> = leaves.iter().map(|s| s.to_string()).collect();
        (
            name,
            Ok(Arc::new(ClusterConfig {
                cluster: Arc::new(ClusterResource {
                    name: name.to_string(),
                    discovery: ClusterDiscovery::Aggregate {
                        children: leaves.clone(),
                    },
                    max_concurrent_requests: DEFAULT_MAX_CONCURRENT_REQUESTS,
                }),
                children: ClusterChildren::Aggregate(AggregateClusters {
                    leaf_clusters: leaves,
                    resolution_note: note.map(Arc::from),
                }),
            })),
        )
    }

    fn test_locality(region: &str) -> Locality {
        Locality {
            region: region.to_string(),
            zone: String::new(),
            sub_zone: String::new(),
        }
    }

    fn locality_name(region: &str) -> String {
        test_locality(region).to_string()
    }

    fn locality(
        region: &str,
        priority: u32,
        weight: u32,
        endpoints: Vec<(&str, u16, HealthStatus)>,
    ) -> LocalityLbEndpoints {
        LocalityLbEndpoints {
            locality: test_locality(region),
            endpoints: endpoints
                .into_iter()
                .map(|(host, port, health_status)| LbEndpoint {
                    address: EndpointAddress {
                        host: host.to_string(),
                        port,
                    },
                    health_status,
                    load_balancing_weight: 1,
                })
                .collect(),
            load_balancing_weight: weight,
            priority,
        }
    }

    fn endpoint_address(endpoint: &Endpoint) -> String {
        assert_eq!(endpoint.addresses.len(), 1);
        endpoint.addresses[0].address.to_string()
    }

    /// Groups endpoints by their two-element hierarchical path, returning the
    /// first address of each endpoint in each group.
    fn endpoint_paths(endpoints: Vec<Endpoint>) -> BTreeMap<(String, String), Vec<String>> {
        let mut result = BTreeMap::new();
        for (child, endpoints) in group_by_path(endpoints) {
            for (locality, endpoints) in group_by_path(endpoints) {
                let addresses = endpoints
                    .iter()
                    .map(|e| e.addresses[0].address.to_string())
                    .collect();
                result.insert((child.clone(), locality), addresses);
            }
        }
        result
    }

    /// Records the updates and configs received by [`RecordingPolicy`]
    /// instances, and how many were built.
    #[derive(Debug, Clone, Default)]
    struct Recorder {
        received: Arc<Mutex<Vec<(ResolverUpdate, Value)>>>,
        builds: Arc<AtomicUsize>,
    }

    impl Recorder {
        fn count(&self) -> usize {
            self.received.lock().unwrap().len()
        }

        fn builds(&self) -> usize {
            self.builds.load(Ordering::Acquire)
        }

        /// Returns the only update received since the last call.
        fn take_single(&self) -> (ResolverUpdate, Value) {
            let mut received = std::mem::take(&mut *self.received.lock().unwrap());
            assert_eq!(received.len(), 1, "expected exactly one child update");
            received.pop().unwrap()
        }

        /// Returns the last update received, discarding all others.
        fn take_last(&self) -> (ResolverUpdate, Value) {
            std::mem::take(&mut *self.received.lock().unwrap())
                .pop()
                .expect("expected a child update")
        }
    }

    #[derive(Debug)]
    struct RecordingBuilder {
        name: &'static str,
        recorder: Recorder,
    }

    impl LbPolicyBuilder for RecordingBuilder {
        type LbPolicy = RecordingPolicy;

        fn build(&self, _options: LbPolicyOptions) -> Self::LbPolicy {
            self.recorder.builds.fetch_add(1, Ordering::AcqRel);
            RecordingPolicy {
                recorder: self.recorder.clone(),
            }
        }

        fn name(&self) -> &'static str {
            self.name
        }

        fn parse_config(&self, config: &LbConfigJson) -> Result<Value, String> {
            config.convert_to().map_err(|e| e.to_string())
        }
    }

    #[derive(Debug)]
    struct RecordingPolicy {
        recorder: Recorder,
    }

    impl LbPolicy for RecordingPolicy {
        type LbConfig = Value;

        fn resolver_update(
            &mut self,
            update: ResolverUpdate,
            config: &Value,
            channel_controller: &mut dyn ChannelController,
        ) -> Result<(), String> {
            self.recorder
                .received
                .lock()
                .unwrap()
                .push((update, config.clone()));
            channel_controller.update_picker(LbState::initial());
            Ok(())
        }

        fn work(
            &mut self,
            _data: Option<WorkData>,
            _channel_controller: &mut dyn ChannelController,
        ) {
        }

        fn exit_idle(&mut self, _channel_controller: &mut dyn ChannelController) {}
    }
}
