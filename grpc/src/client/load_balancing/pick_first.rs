/*
 *
 * Copyright 2025 gRPC authors.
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

use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::fmt::Debug;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rand::seq::SliceRandom;

use crate::client::ConnectivityState;
use crate::client::load_balancing::ChannelController;
use crate::client::load_balancing::FailingPicker;
use crate::client::load_balancing::LbConfigJson;
use crate::client::load_balancing::LbPolicy;
use crate::client::load_balancing::LbPolicyBuilder;
use crate::client::load_balancing::LbPolicyOptions;
use crate::client::load_balancing::LbState;
use crate::client::load_balancing::Pick;
use crate::client::load_balancing::PickOptions;
use crate::client::load_balancing::PickResult;
use crate::client::load_balancing::Picker;
use crate::client::load_balancing::QueuingPicker;
use crate::client::load_balancing::WorkData;
use crate::client::load_balancing::WorkScheduler;
use crate::client::load_balancing::registry::LbPolicyRegistry;
use crate::client::load_balancing::subchannel::Subchannel;
use crate::client::load_balancing::subchannel::SubchannelState;
use crate::client::load_balancing::subchannel::SubchannelUpdate;
use crate::client::name_resolution::Endpoint;
use crate::client::name_resolution::EndpointAddress;
use crate::client::name_resolution::ResolverUpdate;
use crate::core::ArcAddress;
use crate::core::HttpProxyAddress;
use crate::core::TcpAddress;
use crate::metadata::MetadataMap;
use crate::rt::BoxedTaskHandle;
use crate::rt::GrpcRuntime;

pub static POLICY_NAME: &str = "pick_first";

// The Connection Attempt Delay (gRFC A61): how long to wait for a connection
// attempt before also starting one on the next address.
const CONNECTION_ATTEMPT_DELAY: Duration = Duration::from_millis(250);

type ShufflerFn = dyn Fn(&mut [Endpoint]) + Send + Sync + 'static;

#[derive(Debug, serde::Deserialize, Clone, Default)]
pub(crate) struct PickFirstConfig {
    #[serde(default, rename = "shuffleAddressList")]
    shuffle_address_list: bool,
}

#[derive(Debug)]
pub(crate) struct PickFirstBuilder {}

impl LbPolicyBuilder for PickFirstBuilder {
    type LbPolicy = PickFirstPolicy;

    fn build(&self, options: LbPolicyOptions) -> Self::LbPolicy {
        PickFirstPolicy {
            work_scheduler: options.work_scheduler,
            runtime: options.runtime,
            connectivity_state: ConnectivityState::Idle,
            subchannels: Vec::default(),
            subchannel_states: HashMap::default(),
            selected: None,
            frontier_index: 0,
            last_connection_error: None,
            resolution_note: None,
            addresses: Vec::new(),
            shuffler: build_shuffler(),
            timer: None,
            steady_state: None,
        }
    }

    fn name(&self) -> &'static str {
        POLICY_NAME
    }

    fn parse_config(&self, config: &LbConfigJson) -> Result<PickFirstConfig, String> {
        let config: PickFirstConfig = config.convert_to().map_err(|e| e.to_string())?;
        Ok(config)
    }
}

pub(super) fn reg(registry: &LbPolicyRegistry) {
    registry.add_builder(PickFirstBuilder {});
}

pub(crate) struct PickFirstPolicy {
    work_scheduler: Arc<dyn WorkScheduler>,
    runtime: GrpcRuntime,
    connectivity_state: ConnectivityState,

    /// The subchannels for the current address list, in connection order. Once
    /// one is selected, only it is kept.
    subchannels: Vec<Arc<dyn Subchannel>>,
    subchannel_states: HashMap<EndpointAddress, SubchannelEntry>, // Cached states for all subchannels by address.
    selected: Option<Arc<dyn Subchannel>>,
    frontier_index: usize,

    /// The latest error, reported by the TRANSIENT_FAILURE picker.
    last_connection_error: Option<String>,

    /// The resolution note from the latest resolver update. It is added to the
    /// status of every TRANSIENT_FAILURE this policy reports.
    resolution_note: Option<String>,

    /// The address list from the latest resolver update. `exit_idle`
    /// connects using it, since no subchannels remain after a disconnect.
    addresses: Vec<EndpointAddress>,

    /// Injectable shuffler for deterministic testing.
    shuffler: Arc<ShufflerFn>,

    /// Timer state tracks when the last connect attempt was started.
    timer: Option<Timer>,

    /// Steady state tracking for continuous retries after pass exhaustion.
    // TODO: should steady_state be a "mode" selector enum, e.g.:
    // - FirstPass - holds the timer above
    // - SteadyState - existing info
    // - Ready - holds selected subchannel
    // - Error - for zero addresses; holds no data
    steady_state: Option<SteadyState>,
}

impl Debug for PickFirstPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickFirstPolicy")
            .field("subchannels", &self.subchannels)
            .field("selected", &self.selected)
            .field("frontier_index", &self.frontier_index)
            .field("connectivity_state", &self.connectivity_state)
            .field("last_connection_error", &self.last_connection_error)
            .field("resolution_note", &self.resolution_note)
            .field("addresses", &self.addresses)
            .finish()
    }
}

struct SubchannelEntry {
    /// The last state reported by the subchannel.
    state: SubchannelState,
    /// Set when `connect()` was called by the first pass and the subchannel
    /// hasn't reported a state since.
    connect_requested: bool,
}

impl SubchannelEntry {
    fn is_connecting(&self) -> bool {
        self.connect_requested || self.state.connectivity_state == ConnectivityState::Connecting
    }
}

/// An address family, for interleaving addresses as per RFC 8305 section 4
/// (gRFC A61).
#[derive(PartialEq)]
enum AddressFamily {
    Ipv4,
    Ipv6,
    /// Not a `TcpAddress`, e.g. a hostname or a Unix socket path.
    // Neither gRFC A61 nor RFC 8305 specifies how to handle non-IP addresses;
    // grouping them into a third family that participates in interleaving is
    // intentional and matches Go.
    Unknown,
}

impl From<&EndpointAddress> for AddressFamily {
    fn from(addr: &EndpointAddress) -> Self {
        let target: &ArcAddress = match addr.address.downcast_ref::<HttpProxyAddress>() {
            Some(proxy) => proxy.proxy_address(),
            None => &addr.address,
        };
        // An IPv4-mapped IPv6 address counts as IPv4, as in Go and Java.
        match target.downcast_ref::<TcpAddress>() {
            Some(tcp) if tcp.socket_addr().ip().to_canonical().is_ipv4() => Self::Ipv4,
            Some(_) => Self::Ipv6,
            None => Self::Unknown,
        }
    }
}

impl PickFirstPolicy {
    fn rebuild_subchannels(
        &mut self,
        new_addresses: Vec<EndpointAddress>,
        channel_controller: &mut dyn ChannelController,
    ) -> Option<Arc<dyn Subchannel>> {
        // Map existing subchannels by address.
        let mut existing_subchannels: HashMap<EndpointAddress, Arc<dyn Subchannel>> = self
            .subchannels
            .drain(..)
            .map(|sc| (sc.address(), sc))
            .collect();

        let mut new_subchannels = Vec::with_capacity(new_addresses.len());
        let mut new_states = HashMap::with_capacity(new_addresses.len());
        let mut ready_subchannel = None;

        for addr in new_addresses {
            let (sc, entry) = if let Some(sc) = existing_subchannels.remove(&addr) {
                let entry = self.subchannel_states.remove(&addr).unwrap();
                (sc, entry)
            } else {
                // Get a new subchannel handle from the controller if we don't
                // have an existing one.  Updates for it are delivered to our
                // work method via our work scheduler.
                let (sc, state) =
                    channel_controller.new_subchannel(&addr, self.work_scheduler.clone());
                let entry = SubchannelEntry {
                    state,
                    connect_requested: false,
                };
                (sc, entry)
            };
            let state = &entry.state;
            // A shared subchannel may already be failing. This may result in an
            // error that is not the latest if multiple subchannels are failing,
            // but any of these errors are valid.
            if state.connectivity_state == ConnectivityState::TransientFailure
                && let Some(err) = &state.last_connection_error
            {
                self.last_connection_error = Some(err.clone());
            }

            // The first READY subchannel is returned, for immediate activation.
            if state.connectivity_state == ConnectivityState::Ready && ready_subchannel.is_none() {
                ready_subchannel = Some(sc.clone());
            }

            new_subchannels.push(sc);
            new_states.insert(addr, entry);
        }

        self.subchannels = new_subchannels;
        self.subchannel_states = new_states;
        ready_subchannel
    }

    /// Call when the selected subchannel loses connection.
    // This causes the LB to go IDLE, dropping all subchannels.
    fn subchannel_drop(&mut self, channel_controller: &mut dyn ChannelController) {
        self.selected = None;
        // The connection was lost, so the addresses may be stale.
        channel_controller.request_resolution();
        self.update_picker(
            ConnectivityState::Idle,
            Arc::new(IdlePicker::new(self.work_scheduler.clone())),
            channel_controller,
        );
        self.subchannels.clear();
        self.subchannel_states.clear();
    }

    fn update_picker(
        &mut self,
        connectivity_state: ConnectivityState,
        picker: Arc<dyn Picker>,
        channel_controller: &mut dyn ChannelController,
    ) {
        if self.connectivity_state == connectivity_state
            && connectivity_state == ConnectivityState::Connecting
        {
            // Prevent redundant connecting updates.
            // TODO: prevent redundant IDLE updates?
            return;
        }
        self.connectivity_state = connectivity_state;
        channel_controller.update_picker(LbState {
            connectivity_state,
            picker,
        });
    }

    fn subchannel_activate(
        &mut self,
        subchannel: Arc<dyn Subchannel>,
        channel_controller: &mut dyn ChannelController,
    ) {
        self.selected = Some(subchannel.clone());
        self.subchannels = vec![subchannel.clone()]; // Keep only the winner.
        self.steady_state = None; // Reset mode to First Pass.
        self.timer = None; // Stop the happy eyeballs timer.

        self.update_picker(
            ConnectivityState::Ready,
            Arc::new(OneSubchannelPicker { sc: subchannel }),
            channel_controller,
        );
    }

    /// Starts a connection pass through the address list.
    // This clears the selected subchannel.
    fn start_connection_pass(&mut self, channel_controller: &mut dyn ChannelController) {
        self.selected = None;
        for entry in self.subchannel_states.values_mut() {
            entry.connect_requested = false;
        }

        // If there is a viable subchannel at the frontier, connect to it and
        // update picker to CONNECTING.
        if let Some(sc) = self.advance_frontier(true) {
            self.trigger_subchannel_connection(sc, channel_controller);

            // Keep reporting TRANSIENT_FAILURE until a subchannel is READY
            // (sticky TRANSIENT_FAILURE, gRFC A62). The check uses the state
            // the policy reports, so TRANSIENT_FAILURE stays sticky whatever
            // caused it, including a resolver error or an empty address list.
            if self.connectivity_state != ConnectivityState::TransientFailure {
                self.update_picker(
                    ConnectivityState::Connecting,
                    Arc::new(QueuingPicker {}),
                    channel_controller,
                );
            }
        } else {
            // Otherwise all addresses are in transient failure: update picker.

            // Errors are recorded as they arrive. If none has been, report a
            // generic one.
            let error = self
                .last_connection_error
                .is_none()
                .then(|| "all addresses in transient failure".to_string());
            _ = self.set_transient_failure(channel_controller, error);
            // Nothing is left to attempt, so the first pass is complete. Enter
            // steady state.
            self.steady_state = Some(SteadyState::new(self.subchannels.len()));
        }
    }

    // Book-keeping for tracking progress on the first pass through the address
    // list. Assumes the subchannel is in a non-READY state.
    // If the failure is from the subchannel at the frontier, advances the
    // frontier and triggers a connection on the next subchannel.
    fn update_first_pass(
        &mut self,
        subchannel: Arc<dyn Subchannel>,
        state: &SubchannelState,
        channel_controller: &mut dyn ChannelController,
    ) {
        // Advance frontier if this failure is from the active frontier subchannel.
        if let Some(attempting) = self.subchannels.get(self.frontier_index)
            && *attempting == subchannel
            && state.connectivity_state == ConnectivityState::TransientFailure
        {
            // The current attempt failed: move on, cancelling its timer even if
            // no subchannel is left to attempt (gRFC A61).
            self.attempt_next(channel_controller);
        }

        // Check if First Pass is fully exhausted (frontier exhausted AND zero connecting).
        if self.frontier_index >= self.subchannels.len() {
            let any_connecting = self.subchannels.iter().any(|sc| {
                self.subchannel_states
                    .get(&sc.address())
                    .is_some_and(|e| e.is_connecting())
            });

            if !any_connecting {
                // Nothing currently connecting; first pass complete.  Enter
                // steady state.
                self.timer = None;
                let error = self.last_connection_error.clone();
                _ = self.set_transient_failure(channel_controller, error);
                self.steady_state = Some(SteadyState::new(self.subchannels.len()));

                // Trigger connection attempts on any subchannels that
                // transitioned to IDLE during the first pass, ensuring they
                // don't get stuck.
                for sc in &self.subchannels {
                    let is_idle = self
                        .subchannel_states
                        .get(&sc.address())
                        .is_some_and(|e| e.state.connectivity_state == ConnectivityState::Idle);
                    if is_idle {
                        sc.connect();
                    }
                }
            }
        }
    }

    /// Advances the frontier to the next non-TransientFailure subchannel and
    /// returns it. If `reset` is true, starts the scan from index 0.
    // The frontier is the latest index in which connectivity has been attempted.
    // Returns a cloned Subchannel to avoid borrowing from self.
    fn advance_frontier(&mut self, reset: bool) -> Option<Arc<dyn Subchannel>> {
        if reset {
            self.frontier_index = 0;
        } else {
            self.frontier_index += 1;
        }

        while self.frontier_index < self.subchannels.len() {
            let sc = &self.subchannels[self.frontier_index];
            let addr = sc.address();
            let state = self
                .subchannel_states
                .get(&addr)
                .map(|e| e.state.connectivity_state)
                .expect("Expected non-None subchannel state");

            match state {
                // Push the frontier if sc is in TransientFailure
                ConnectivityState::TransientFailure => self.frontier_index += 1,
                // Otherwise return the subchannel.
                _ => return Some(sc.clone()),
            }
        }
        None
    }

    /// Returns true if `subchannel` is the selected subchannel.
    fn subchannel_is_selected(&self, subchannel: &Arc<dyn Subchannel>) -> bool {
        self.selected.as_ref().is_some_and(|sel| sel == subchannel)
    }

    /// Returns true if the subchannel is in the current subchannel list. A
    /// subchannel the policy discarded is not current, even if its address
    /// is still in the address list.
    // This compares against the current list of subchannels the LB is
    // attempting to connect to. To see if the LB already connected to the
    // channel, use 'subchannel_is_selected'.
    fn subchannel_is_current(&self, subchannel: &Arc<dyn Subchannel>) -> bool {
        self.subchannels.iter().any(|sc| sc == subchannel)
    }

    /// Triggers a connection on the subchannel if it last reported IDLE, and
    /// starts the 250ms timer. A CONNECTING subchannel is waited on instead.
    /// If no connection succeeds before the timer expires, the frontier will
    /// advance to the next subchannel.
    ///
    /// `sc` must be the subchannel at the frontier. No timer is started if it
    /// is the last subchannel in the list (gRFC A61).
    fn trigger_subchannel_connection(
        &mut self,
        sc: Arc<dyn Subchannel>,
        channel_controller: &mut dyn ChannelController,
    ) {
        // Only a subchannel that last reported IDLE is asked to connect. One
        // that is already CONNECTING is waited on without a new request
        // (gRFC A61).
        if let Some(entry) = self.subchannel_states.get_mut(&sc.address())
            && entry.state.connectivity_state == ConnectivityState::Idle
        {
            sc.connect();
            entry.connect_requested = true;
        }

        // Start happy eyeballs timer unless sc is the last subchannel in the
        // list, replacing any pre-existing timer.
        let is_last = self.frontier_index + 1 >= self.subchannels.len();
        self.timer = if is_last {
            None
        } else {
            Some(Timer::start(
                self.runtime.clone(),
                self.work_scheduler.clone(),
            ))
        };
    }

    /// Moves the pass on from the current attempt: cancels its timer and
    /// starts an attempt on the next viable subchannel, if any.
    fn attempt_next(&mut self, channel_controller: &mut dyn ChannelController) {
        self.timer = None;
        if let Some(next_sc) = self.advance_frontier(false) {
            self.trigger_subchannel_connection(next_sc, channel_controller);
        }
    }

    // Converts the update endpoints to an address list.
    // Shuffles endpoints (if enabled) before flattening and de-duplication.
    fn compile_address(
        &mut self,
        mut endpoints: Vec<Endpoint>,
        config: &PickFirstConfig,
        channel_controller: &mut dyn ChannelController,
    ) -> Vec<EndpointAddress> {
        // Shuffle endpoints if enabled.
        if config.shuffle_address_list {
            (self.shuffler)(&mut endpoints);
        }

        // Flatten and de-duplicate unique addresses in order.
        let mut seen = HashSet::new();
        let unique_addresses: Vec<EndpointAddress> = endpoints
            .into_iter()
            .flat_map(|ep| ep.addresses)
            .filter(|addr| seen.insert(addr.clone()))
            .collect();

        // Group the addresses by address family. Families are kept in order of
        // first appearance.
        let total = unique_addresses.len();
        let mut families: Vec<(AddressFamily, VecDeque<EndpointAddress>)> = Vec::new();
        for addr in unique_addresses {
            let family = AddressFamily::from(&addr);
            match families.iter_mut().find(|(f, _)| *f == family) {
                Some((_, addrs)) => addrs.push_back(addr),
                None => families.push((family, VecDeque::from([addr]))),
            }
        }

        // Interleave the families as per RFC 8305 section 4: take one address
        // from each family in turn, starting with the family of the first
        // address.
        let mut interleaved = Vec::with_capacity(total);
        while interleaved.len() < total {
            for (_, addrs) in &mut families {
                if let Some(addr) = addrs.pop_front() {
                    interleaved.push(addr);
                }
            }
        }
        interleaved
    }

    // Sets LB state to TRANSIENT_FAILURE and updates picker with error.
    // Triggers a re-resolution request.
    // TODO: make error mandatory.
    fn set_transient_failure(
        &mut self,
        channel_controller: &mut dyn ChannelController,
        error: Option<String>,
    ) -> Result<(), String> {
        // Replace the last connection error if we have a new one.
        if let Some(e) = error {
            self.last_connection_error = Some(e);
        }
        let err = self
            .last_connection_error
            .clone()
            .expect("no last connection error set");
        let err = self.format_error(&err);
        self.update_picker(
            ConnectivityState::TransientFailure,
            Arc::new(FailingPicker { error: err.clone() }),
            channel_controller,
        );
        channel_controller.request_resolution();
        Err(err.clone())
    }

    /// Returns `err` followed by the resolver's note, if there is one. The note
    /// may explain the failure (e.g. why the address list is empty).
    fn format_error(&self, err: &str) -> String {
        match self.resolution_note.as_deref() {
            Some(note) if !note.is_empty() => format!("{err} ({note})"),
            _ => err.to_string(),
        }
    }

    fn subchannel_update(
        &mut self,
        subchannel: Arc<dyn Subchannel>,
        state: &SubchannelState,
        channel_controller: &mut dyn ChannelController,
    ) {
        if !self.subchannel_is_current(&subchannel) {
            // This update is from an outdated subchannel that is no longer in
            // the subchannel list. Ignore it.
            return;
        }

        // Update the cache for all updates.
        self.subchannel_states.insert(
            subchannel.address(),
            SubchannelEntry {
                state: state.clone(),
                connect_requested: false,
            },
        );

        match (
            // Does the load balancer have an active subchannel already?
            self.subchannel_is_selected(&subchannel),
            // What is the updating subchannel's state?
            state.connectivity_state,
        ) {
            (true, ConnectivityState::Ready) => {
                // The selected subchannel is still ready; do nothing w/update.
            }
            (true, _) => {
                // The selected subchannel has failed (is no longer READY);
                // record its connection error, if any, and drop the connection.
                if state.connectivity_state == ConnectivityState::TransientFailure
                    && let Some(err) = &state.last_connection_error
                {
                    self.last_connection_error = Some(err.clone());
                }
                self.subchannel_drop(channel_controller);
            }
            (false, ConnectivityState::Ready) => {
                // The updating subchannel is READY; activate it.
                self.subchannel_activate(subchannel, channel_controller);
            }
            (false, _) => {
                // Always capture freshest unselected error.
                if state.connectivity_state == ConnectivityState::TransientFailure
                    && let Some(err) = &state.last_connection_error
                {
                    self.last_connection_error = Some(err.clone());
                }

                // Track progress based on whether we are in a connection pass.
                if let Some(steady) = self.steady_state.as_mut() {
                    if steady.handle_non_ready_check_threshold(subchannel, state) {
                        // Report the latest error and request re-resolution.
                        // gRFC A61 requires the re-resolution.
                        _ = self.set_transient_failure(channel_controller, None);
                    }
                } else {
                    self.update_first_pass(subchannel, state, channel_controller);
                }
            }
        }
    }
}

impl LbPolicy for PickFirstPolicy {
    type LbConfig = PickFirstConfig;

    fn resolver_update(
        &mut self,
        update: ResolverUpdate,
        config: &Self::LbConfig,
        channel_controller: &mut dyn ChannelController,
    ) -> Result<(), String> {
        self.resolution_note = update.resolution_note;

        match update.endpoints {
            Ok(endpoints) => {
                // A new address list stops the Connection Attempt Delay timer
                // and resets steady state; a resolver error does neither.
                self.timer = None;
                self.steady_state = None;

                // Whether this list arrives while IDLE after a disconnect.
                let idle_after_disconnect = self.connectivity_state == ConnectivityState::Idle
                    && !self.addresses.is_empty();
                let new_addresses = self.compile_address(endpoints, config, channel_controller);
                self.addresses = new_addresses.clone();
                // If we have no addresses, clear subchannels and set TRANSIENT_FAILURE.
                if new_addresses.is_empty() {
                    self.subchannels.clear();
                    self.selected = None;
                    self.set_transient_failure(
                        channel_controller,
                        Some("empty address list".to_string()),
                    )?;
                }

                // While IDLE after a disconnect, don't connect until asked to
                // (see pick_first in gRPC's load-balancing doc). 'exit_idle()'
                // connects using this list.
                if idle_after_disconnect {
                    return Ok(());
                }

                // A selected subchannel that is still listed stays selected,
                // with no subchannels for the other addresses. The list is
                // kept for exit_idle.
                if self
                    .selected
                    .as_ref()
                    .is_some_and(|sel| new_addresses.contains(&sel.address()))
                {
                    return Ok(());
                }

                if let Some(ready_subchannel) =
                    self.rebuild_subchannels(new_addresses, channel_controller)
                {
                    self.subchannel_activate(ready_subchannel, channel_controller);
                } else {
                    self.start_connection_pass(channel_controller);
                }
            }
            Err(e) => {
                let error = e.to_string();
                if self.addresses.is_empty() {
                    return self.set_transient_failure(channel_controller, Some(error));
                }
                // Keep using the current addresses. If already failing, report
                // the resolver error. Returning the error makes the resolver
                // retry, so don't request re-resolution.
                let error = self.format_error(&error);
                if self.connectivity_state == ConnectivityState::TransientFailure {
                    self.update_picker(
                        ConnectivityState::TransientFailure,
                        Arc::new(FailingPicker {
                            error: error.clone(),
                        }),
                        channel_controller,
                    );
                }
                return Err(error);
            }
        }

        Ok(())
    }

    fn work(&mut self, data: Option<WorkData>, channel_controller: &mut dyn ChannelController) {
        match data.map(|data| data.downcast::<SubchannelUpdate>()) {
            Some(Ok(update)) => {
                self.subchannel_update(update.subchannel, &update.state, channel_controller);
            }
            Some(Err(data)) if data.is::<ExitIdleWork>() => self.exit_idle(channel_controller),
            // The work may come from a timer of an earlier pass. Act only if the
            // current timer has expired.
            Some(Err(data)) if data.is::<TimerExpiredWork>() => {
                if self.timer.as_ref().is_some_and(|t| t.expired()) {
                    // Advance frontier and trigger next connection.
                    self.attempt_next(channel_controller);
                }
            }
            other => debug_assert!(
                false,
                "work called with {other:?}; expected a SubchannelUpdate, ExitIdleWork or TimerExpiredWork"
            ),
        }
    }

    fn exit_idle(&mut self, channel_controller: &mut dyn ChannelController) {
        // Only start a connection pass when in Idle and have already
        // received a non-empty resolver update. Before the first resolver
        // update, `connectivity_state` is Idle with no address list.
        if self.connectivity_state == ConnectivityState::Idle && !self.addresses.is_empty() {
            // No subchannels remain after a disconnect: create them for the
            // whole address list.
            if let Some(ready_subchannel) =
                self.rebuild_subchannels(self.addresses.clone(), channel_controller)
            {
                self.subchannel_activate(ready_subchannel, channel_controller);
            } else {
                self.start_connection_pass(channel_controller);
            }
        }
    }
}

/// Implements the happy eyeballs timer task.  When it fires, `expired` becomes
/// set and a `TimerExpiredWork` is scheduled.  When dropped, the timer is
/// cancelled.
struct Timer {
    expired: Arc<AtomicBool>,
    handle: BoxedTaskHandle,
}

impl Timer {
    /// Starts a new timer, returning it.
    fn start(runtime: GrpcRuntime, work_scheduler: Arc<dyn WorkScheduler>) -> Self {
        let expired = Arc::new(AtomicBool::new(false));
        let expired_clone = expired.clone();
        let handle = runtime.clone().spawn(Box::pin(async move {
            runtime.sleep(CONNECTION_ATTEMPT_DELAY).await;
            expired_clone.store(true, Ordering::SeqCst);
            work_scheduler.schedule_work(Some(WorkData::new(TimerExpiredWork)));
        }));
        Self { expired, handle }
    }

    /// Returns whether the timer has expired yet.
    fn expired(&self) -> bool {
        self.expired.load(Ordering::SeqCst)
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

#[derive(Debug)]
struct OneSubchannelPicker {
    sc: Arc<dyn Subchannel>,
}

impl Picker for OneSubchannelPicker {
    fn pick(&self, _: PickOptions<'_>) -> PickResult {
        PickResult::Pick(Pick {
            subchannel: self.sc.clone(),
            metadata: MetadataMap::new(),
            on_complete: None,
        })
    }
}

#[derive(Debug)]
struct IdlePicker {
    triggered_work: AtomicBool,
    work_scheduler: Arc<dyn WorkScheduler>,
}

impl IdlePicker {
    fn new(work_scheduler: Arc<dyn WorkScheduler>) -> Self {
        Self {
            triggered_work: AtomicBool::new(false),
            work_scheduler,
        }
    }
}

impl Picker for IdlePicker {
    fn pick(&self, _: PickOptions<'_>) -> PickResult {
        if !self.triggered_work.swap(true, Ordering::Relaxed) {
            self.work_scheduler
                .schedule_work(Some(WorkData::new(ExitIdleWork)));
        }
        PickResult::Queue
    }
}

/// Work scheduled by the IDLE picker, asking the policy to leave IDLE.
#[derive(Debug)]
struct ExitIdleWork;

/// Work scheduled by a Connection Attempt Delay timer when it fires.
#[derive(Debug)]
struct TimerExpiredWork;

fn build_shuffler() -> Arc<ShufflerFn> {
    Arc::new(|endpoints| {
        let mut rng = rand::rng();
        endpoints.shuffle(&mut rng);
    })
}

/// Tracks a the 'steady state' pass of subchannels when looking for a ready
/// connection. If the number of reported subchannel failures reaches the
/// failure threshold, the policy reports the latest error and asks the Name
/// Resolver to re-resolve.
#[derive(Debug)]
struct SteadyState {
    /// The number of failures before triggering a re-resolution of addresses.
    /// This is a rough heuristic to approximate if all subchannels have failed
    /// since we entered steady state, and can be tuned as needed.
    failure_threshold: usize,
    /// The number of failures connecting, used to roughly approximate if a
    /// re-resolution needs to happen.
    failure_count: usize,
}

impl SteadyState {
    fn new(threshold: usize) -> Self {
        Self {
            failure_threshold: threshold,
            failure_count: 0,
        }
    }

    /// Handles non-ready subchannel updates when the LB is in 'steady state'
    /// connection mode. Returns true each time the number of failures reaches
    /// the failure threshold; the count then starts over.
    fn handle_non_ready_check_threshold(
        &mut self,
        subchannel: Arc<dyn Subchannel>,
        state: &SubchannelState,
    ) -> bool {
        match state.connectivity_state {
            ConnectivityState::Idle => {
                // Subchannel backoff expired: trigger reconnection attempt.
                subchannel.connect();
            }
            ConnectivityState::TransientFailure => {
                // Track failures, and report when all known subchannels have
                // failed.
                self.failure_count += 1;
                if self.failure_count >= self.failure_threshold {
                    self.failure_count = 0;
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod test {
    use std::collections::HashMap;
    use std::time::Duration;

    use super::*;
    use crate::client::CallOptions;
    use crate::client::load_balancing::test_utils;
    use crate::client::load_balancing::test_utils::TestChannelController;
    use crate::client::load_balancing::test_utils::TestEnv;
    use crate::client::load_balancing::test_utils::TestEvent;
    use crate::rt::test_runtime;

    // A ChannelController wrapper that delegates to TestChannelController,
    // overriding the initial SubchannelState returned by new_subchannel for
    // configured addresses.
    struct InitialStateController<'a> {
        tcc: &'a mut TestChannelController,
        initial_states: HashMap<&'a str, SubchannelState>,
    }

    impl ChannelController for InitialStateController<'_> {
        fn new_subchannel(
            &mut self,
            address: &EndpointAddress,
            work_scheduler: Arc<dyn WorkScheduler>,
        ) -> (Arc<dyn Subchannel>, SubchannelState) {
            let (sc, state) = self.tcc.new_subchannel(address, work_scheduler);
            let state = self
                .initial_states
                .get(address.to_string().as_str())
                .cloned()
                .unwrap_or(state);
            (sc, state)
        }

        fn update_picker(&mut self, update: LbState) {
            self.tcc.update_picker(update);
        }

        fn request_resolution(&mut self) {
            self.tcc.request_resolution();
        }
    }

    fn parse_test_addr(addr: &str) -> EndpointAddress {
        match addr.parse::<std::net::SocketAddr>() {
            Ok(sa) => EndpointAddress::new(TcpAddress::new(sa)),
            Err(_) => crate::client::load_balancing::test_utils::test_address(addr),
        }
    }

    // Creates an endpoint containing `addrs`, in order.
    fn endpoint(addrs: &[&str]) -> Endpoint {
        Endpoint {
            addresses: addrs.iter().map(|addr| parse_test_addr(addr)).collect(),
            ..Default::default()
        }
    }

    // Creates one single-address endpoint per entry in `addrs`, as the DNS
    // resolver does.
    fn create_endpoints(addrs: &[&str]) -> Vec<Endpoint> {
        addrs.iter().map(|addr| endpoint(&[addr])).collect()
    }

    // Constructs the test environment for PickFirstPolicy tests.
    fn new_env() -> TestEnv<PickFirstPolicy> {
        let mut env = TestEnv::new(|work_scheduler| {
            PickFirstBuilder {}.build(LbPolicyOptions {
                work_scheduler,
                runtime: test_runtime(),
            })
        });

        // Deterministic shuffling for tests: reverse the endpoints
        env.policy.shuffler = Arc::new(|endpoints| {
            endpoints.reverse();
        });

        env
    }

    // Sends one single-address endpoint per entry in `addrs`, as the DNS
    // resolver does, and verifies that the policy creates subchannels and
    // connects in `want` order.
    fn check_address_order(addrs: &[&str], want: &[&str]) {
        let mut env = new_env();
        env.send_resolver_update(create_endpoints(addrs)).unwrap();
        let expected: Vec<EndpointAddress> = want.iter().map(|a| parse_test_addr(a)).collect();
        for want_addr in &expected {
            let sc = env.expect_new_subchannel();
            assert_eq!(&sc.address(), want_addr);
        }
        assert_eq!(env.expect_connect(), expected[0]);
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    impl TestEnv<PickFirstPolicy> {
        // Sends a resolver update for `addrs`, and verifies that the policy
        // creates their subchannels, asks the first one to connect, and
        // reports CONNECTING. Returns the subchannels, in address order.
        fn simulate_connection(&mut self, addrs: &[&str]) -> Vec<Arc<dyn Subchannel>> {
            self.send_resolver_update(create_endpoints(addrs)).unwrap();
            let subchannels = self.expect_new_subchannels(addrs);
            self.expect_connect_to(addrs[0]);
            self.expect_queuing_picker();
            subchannels
        }

        // Calls simulate_connection, makes the first address READY, and
        // verifies that the policy selects it.
        fn simulate_successful_connection(&mut self, addrs: &[&str]) -> Vec<Arc<dyn Subchannel>> {
            let subchannels = self.simulate_connection(addrs);
            self.send_subchannel_update(&subchannels[0], &SubchannelState::ready());
            self.expect_ready_picker(&subchannels[0]);
            subchannels
        }

        // Calls simulate_connection and fails the first address with
        // "connection refused". Events resulting from the failure are left for
        // the caller to verify.
        fn simulate_failed_connection(&mut self, addrs: &[&str]) -> Vec<Arc<dyn Subchannel>> {
            let subchannels = self.simulate_connection(addrs);
            self.send_subchannel_update(
                &subchannels[0],
                &SubchannelState::transient_failure("connection refused"),
            );
            subchannels
        }

        // Consumes the NewSubchannel events produced so far, and returns the
        // created subchannels by address, for checks that don't depend on which
        // subchannels the policy creates, or when. Other events are kept, in
        // order, for the caller to verify.
        fn take_new_subchannels(&mut self) -> HashMap<String, Arc<dyn Subchannel>> {
            let events: Vec<TestEvent> = self.rx_events.try_iter().collect();
            let mut created = HashMap::new();
            for event in events {
                match event {
                    TestEvent::NewSubchannel(sc) => {
                        let prev = created.insert(sc.address().address.to_string(), sc);
                        assert!(prev.is_none(), "two subchannels created for one address");
                    }
                    other => self.tcc.tx_events.send(other).unwrap(),
                }
            }
            created
        }

        // Advances virtual time by `duration` on the paused Tokio runtime,
        // yielding before and after so spawned timer tasks can register on the
        // timer wheel and schedule their completion work.
        async fn advance_time(&mut self, duration: Duration) {
            tokio::task::yield_now().await;
            tokio::time::advance(duration).await;
            tokio::task::yield_now().await;
        }

        // Advances the paused clock past the Connection Attempt Delay, letting
        // any pending timer fire.
        async fn advance_past_timer(&mut self) {
            self.advance_time(CONNECTION_ATTEMPT_DELAY + Duration::from_millis(1))
                .await;
        }

        /// Sends a resolver update with `endpoints` and resolution note
        /// `note`, using the default config.
        fn send_resolver_update_with_note(
            &mut self,
            endpoints: Vec<Endpoint>,
            note: &str,
        ) -> Result<(), String> {
            let update = ResolverUpdate {
                endpoints: Ok(endpoints),
                resolution_note: Some(note.to_string()),
                ..Default::default()
            };
            self.policy
                .resolver_update(update, &PickFirstConfig::default(), &mut self.tcc)
        }

        // Sends a resolver update for `addrs` while overriding the initial
        // SubchannelState returned by new_subchannel for entries in
        // `initial_states`.
        fn send_resolver_update_with_initial_states(
            &mut self,
            addrs: &[&str],
            initial_states: &[(&str, SubchannelState)],
        ) -> Result<(), String> {
            let update = ResolverUpdate {
                endpoints: Ok(create_endpoints(addrs)),
                ..Default::default()
            };
            let mut controller = InitialStateController {
                tcc: &mut self.tcc,
                initial_states: initial_states.iter().cloned().collect(),
            };
            self.policy
                .resolver_update(update, &PickFirstConfig::default(), &mut controller)
        }

        // Lets the Connection Attempt Delay timer fire, and delivers the
        // resulting work to the policy. Requires a paused clock. Yields before
        // and after advancing the clock, so that the timer task can register
        // its sleep, and then schedule its work.
        async fn fire_timer(&mut self) {
            self.advance_past_timer().await;
            self.run_work();
        }

        // Expects the re-resolution request and the IDLE picker the policy
        // reports after its selected subchannel disconnects, and returns the
        // picker.
        fn expect_idle_picker_after_disconnect(&mut self) -> Arc<dyn Picker> {
            self.expect_request_resolution();
            self.expect_picker_state(ConnectivityState::Idle)
        }
    }

    // If the first address fails, the LB should failover to the second address.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_failover() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1", "addr2"]);

        // Should connect to addr2.
        env.expect_connect_to("addr2");

        // Simulate addr2 succeeding.
        env.send_subchannel_update(&scs[1], &SubchannelState::ready());
        env.expect_ready_picker(&scs[1]);
        env.expect_no_events();
    }

    // Ensures that if a subchannel is already selected, and is still present in
    // the new resolver update, the LB will keep using it and not switch to a
    // different subchannel.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_stickiness() {
        let mut env = new_env();
        let scs = env.simulate_successful_connection(&["addr1", "addr2"]);

        // New resolver update including addr1.
        let endpoints_new = create_endpoints(&["addr2", "addr1", "addr3"]);
        env.send_resolver_update(endpoints_new).unwrap();

        // No new subchannels, connection attempts or picker updates: the policy
        // stays on the selected subchannel.
        env.expect_no_events();

        // addr1 is still selected: only the selected subchannel going IDLE
        // moves the policy to IDLE.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_request_resolution();
        env.expect_picker_state(ConnectivityState::Idle);
        env.expect_no_events();
    }

    // Shuffling and interleaving of addresses is deterministic and correct
    // based on the provided shuffler and config.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_shuffling_and_interleaving_deterministic() {
        let mut env = new_env();

        // Enable shuffling in config.
        let config = PickFirstConfig {
            shuffle_address_list: true,
        };

        // Provide three endpoints:
        // EP1: [V6_1, V4_1]
        // EP2: [V6_2]
        // EP3: [V4_2]
        let endpoints = vec![
            endpoint(&["[::1]:80", "127.0.0.1:80"]),
            endpoint(&["[::2]:80"]),
            endpoint(&["127.0.0.2:80"]),
        ];

        env.send_resolver_update_with_config(endpoints, &config)
            .unwrap();

        // Mock shuffler reverses endpoints: [EP3, EP2, EP1]
        // EP3: [127.0.0.2] (V4)
        // EP2: [::2] (V6)
        // EP1: [::1] (V6), [127.0.0.1] (V4)
        //
        // Categorized:
        // IPv6: [::2, ::1]
        // IPv4: [127.0.0.2, 127.0.0.1]
        //
        // Interleaved, starting with the family of the first address (IPv4):
        // [127.0.0.2, ::2, 127.0.0.1, ::1]
        env.expect_new_subchannels(&["127.0.0.2:80", "[::2]:80", "127.0.0.1:80", "[::1]:80"]);
        env.expect_connect_to("127.0.0.2:80");
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    // Addresses are interleaved by family as per RFC 8305 section 4 (gRFC
    // A61), starting with the family of the first address, here IPv4. An
    // IPv4-mapped IPv6 address counts as IPv4. The zone ID is numeric, as
    // Rust's SocketAddr parses only numeric zone IDs.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_interleaving_ipv4_preferred() {
        check_address_order(
            &[
                "1.1.1.1:1111",
                "2.2.2.2:2",
                "3.3.3.3:3",
                "[::FFFF:192.168.0.1]:2222",
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                "[0002:0002:0002:0002:0002:0002:0002:0002]:8080",
                "[fe80::1%2]:3333",
                "grpc.io:80",
            ],
            &[
                "1.1.1.1:1111",
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                "grpc.io:80",
                "2.2.2.2:2",
                "[0002:0002:0002:0002:0002:0002:0002:0002]:8080",
                "3.3.3.3:3",
                "[fe80::1%2]:3333",
                "[::FFFF:192.168.0.1]:2222",
            ],
        );
    }

    // Addresses are interleaved by family, starting with the family of the
    // first address, here IPv6 (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_interleaving_ipv6_preferred() {
        check_address_order(
            &[
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                // A duplicate, which is dropped.
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                "1.1.1.1:1111",
                "2.2.2.2:2",
                "3.3.3.3:3",
                "[::FFFF:192.168.0.1]:2222",
                "[0002:0002:0002:0002:0002:0002:0002:0002]:2222",
                "[fe80::1%2]:3333",
                "grpc.io:80",
            ],
            &[
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                "1.1.1.1:1111",
                "grpc.io:80",
                "[0002:0002:0002:0002:0002:0002:0002:0002]:2222",
                "2.2.2.2:2",
                "[fe80::1%2]:3333",
                "3.3.3.3:3",
                "[::FFFF:192.168.0.1]:2222",
            ],
        );
    }

    // Addresses that are not an IP address and port, such as hostnames, form
    // a third family for interleaving, here the family of the first address
    // (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_interleaving_unknown_preferred() {
        check_address_order(
            &[
                "grpc.io:80",
                "1.1.1.1:1111",
                "2.2.2.2:2",
                "3.3.3.3:3",
                "[::FFFF:192.168.0.1]:2222",
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                "[0002:0002:0002:0002:0002:0002:0002:0002]:8080",
                "[fe80::1%2]:3333",
                "example.com:80",
            ],
            &[
                "grpc.io:80",
                "1.1.1.1:1111",
                "[0001:0001:0001:0001:0001:0001:0001:0001]:8080",
                "example.com:80",
                "2.2.2.2:2",
                "[0002:0002:0002:0002:0002:0002:0002:0002]:8080",
                "3.3.3.3:3",
                "[fe80::1%2]:3333",
                "[::FFFF:192.168.0.1]:2222",
            ],
        );
    }

    // An address whose type is not `TcpAddress` is not treated as an IP
    // address for interleaving, even if it formats like one.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_interleaving_non_tcp_network_type() {
        let mut env = new_env();
        let mut endpoints = create_endpoints(&["1.1.1.1:1", "2.2.2.2:2", "3.3.3.3:3"]);
        endpoints[2].addresses[0] = EndpointAddress::new(
            crate::client::load_balancing::test_utils::TestAddress::new("3.3.3.3:3"),
        );
        env.send_resolver_update(endpoints).unwrap();
        // 3.3.3.3:3 is not in the IPv4 family, so it is interleaved with the
        // IPv4 addresses instead of following them.
        env.expect_new_subchannels(&["1.1.1.1:1", "3.3.3.3:3", "2.2.2.2:2"]);
        env.expect_connect_to("1.1.1.1:1");
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    // De-duplicate addresses that appear multiple times within the same
    // endpoint, and across different endpoints. One subchannel each.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_duplicate_de_duplication() {
        let mut env = new_env();

        // Create endpoints with duplicates. The addresses are not TCP, so this
        // also checks that every non-TCP address survives the interleaving.
        let mut endpoints = vec![endpoint(&["addr1", "addr1"]), endpoint(&["addr2", "addr1"])];
        for addr in endpoints.iter_mut().flat_map(|ep| ep.addresses.iter_mut()) {
            addr.address = ArcAddress::new(
                crate::core::UnixAddress::from_pathname(addr.address.to_string()).unwrap(),
            );
        }

        env.send_resolver_update(endpoints).unwrap();

        // Should only create subchannels for addr1 and addr2 (2 unique addrs).
        env.expect_new_subchannels(&["addr1", "addr2"]);

        // Verify no 3rd subchannel was created.
        env.expect_connect_to("addr1");
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    // If the resolver update contains no addresses, the LB should clear
    // subchannels, update to TransientFailure, and request re-resolution.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_empty_update_clears_state() {
        let mut env = new_env();
        let scs = env.simulate_successful_connection(&["addr1", "addr2"]);

        // Send empty update.
        let res = env.send_resolver_update(vec![]);

        assert_eq!(res, Err("empty address list".to_string()));

        // Check picker is in TransientFailure.
        env.expect_failing_picker("empty address list");

        // Check that re-resolution was requested.
        env.expect_request_resolution();
        env.expect_no_events();

        // The subchannels were cleared, so updates from them are ignored. The
        // old selected subchannel going IDLE does not move the policy to IDLE.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_no_events();
        // Nor is it selected when it becomes READY again.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_no_events();

        // The selection was cleared too: addr1 returning READY in a new update
        // is selected again.
        env.send_resolver_update_with_initial_states(
            &["addr1"],
            &[("addr1", SubchannelState::ready())],
        )
        .unwrap();
        let sc = env.expect_new_subchannel_for("addr1");
        env.expect_ready_picker(&sc);
        env.expect_no_events();
    }

    // The resolution note is added to connection failures.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_connection_failure_includes_resolution_note() {
        let mut env = new_env();
        env.send_resolver_update_with_note(create_endpoints(&["addr1"]), "note")
            .unwrap();
        let sc1 = env.expect_new_subchannel_for("addr1");
        env.expect_connect_to("addr1");
        env.expect_queuing_picker();

        env.send_subchannel_update(
            &sc1,
            &SubchannelState::transient_failure("connection refused"),
        );

        env.expect_failing_picker("connection refused (note)");
        env.expect_request_resolution();

        // A failure in steady state is reported with the note too.
        env.send_subchannel_update(&sc1, &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.send_subchannel_update(
            &sc1,
            &SubchannelState::transient_failure("connection refused again"),
        );
        env.expect_failing_picker("connection refused again (note)");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // The resolver's resolution note is added to the error of the
    // TransientFailure picker, e.g. to explain why the address list is empty.
    // Each resolver update replaces the resolution note, so a note isn't used
    // after an update without one.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolution_note_replaced_by_next_update() {
        let mut env = new_env();
        let res = env.send_resolver_update_with_note(vec![], "old note");
        assert_eq!(res, Err("empty address list (old note)".to_string()));
        env.expect_failing_picker("empty address list (old note)");
        env.expect_request_resolution();

        let res = env.send_resolver_update(vec![]);

        assert_eq!(res, Err("empty address list".to_string()));
        env.expect_failing_picker("empty address list");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // A subchannel that returns to IDLE during the first pass is not retried
    // until the first pass completes. Entering steady state connects it
    // immediately, steady state retries it on IDLE, and the policy switches to
    // a subchannel as soon as it becomes READY (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_steady_state_multi_backend() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1", "addr2"]);

        // Should failover to addr2: expect Connect(addr2).
        env.expect_connect_to("addr2");

        // While addr2 is connecting, simulate addr1 going IDLE (backoff over).
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());

        // We should NOT reconnect to addr1 during the first pass.
        env.expect_no_events();

        // Now fail addr2 to complete first pass.
        env.send_subchannel_update(
            &scs[1],
            &SubchannelState::transient_failure("connection refused"),
        );

        // Expect UpdatePicker(TransientFailure), RequestResolution, and
        // Connect(addr1) from first pass exhaustion.
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();
        env.expect_connect_to("addr1");

        // Simulate addr1 going IDLE again.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());

        // Now it should automatically call connect() again.
        env.expect_connect_to("addr1");

        // Simulate addr1 successfully connecting and becoming READY.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());

        // The policy should switch to it immediately (enter READY state).
        env.expect_ready_picker(&scs[0]);
        env.expect_no_events();
    }

    // In steady state the policy reports the latest error and requests
    // re-resolution (gRFC A61) after N (subchannel count) failures.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_steady_state_reresolves_every_n_failures() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1", "addr2"]);
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 failed"));
        env.expect_failing_picker("addr2 failed");
        env.expect_request_resolution();

        // The first failure in steady state is counted, without re-resolving.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.send_subchannel_update(&scs[0], &SubchannelState::transient_failure("addr1 again"));
        env.expect_no_events();

        // The second failure reaches N.
        env.send_subchannel_update(&scs[1], &SubchannelState::idle());
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 again"));
        env.expect_failing_picker("addr2 again");
        env.expect_request_resolution();
        env.expect_no_events();

        // The count starts over.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.send_subchannel_update(&scs[0], &SubchannelState::transient_failure("addr1 third"));
        env.expect_no_events();

        // Another N failures request re-resolution again.
        env.send_subchannel_update(&scs[1], &SubchannelState::idle());
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 third"));
        env.expect_failing_picker("addr2 third");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // This test is meant to validate that if a new address with different
    // attributes is sent as part of a resolver update, the policy treats it as
    // a different address and creates a new subchannel for it, rather than
    // ignoring it as a duplicate.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_address_update_with_attributes() {
        let addr = "addr1";
        let mut env = new_env();
        let scs = env.simulate_connection(&[addr]);

        // Push same address but with attributes.
        let mut endpoint_updated = endpoint(&[addr]);
        endpoint_updated.addresses[0].attributes =
            crate::attributes::Attributes::new().add("metadata_value".to_string());

        env.send_resolver_update(vec![endpoint_updated]).unwrap();

        // This should be a different subchannel due to different attributes.
        let sc = env.expect_new_subchannel_for(addr);
        assert_ne!(sc.address(), scs[0].address());
        env.expect_connect_to(addr);
        env.expect_no_events();
    }

    // When an update removes the selected address, the policy starts a new
    // first pass from the start of the new list and reports CONNECTING.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_update_without_selected_address_starts_first_pass() {
        let mut env = new_env();

        // Select addr2, so the old pass ended past the start of the list.
        let scs = env.simulate_failed_connection(&["addr1", "addr2"]);
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[1], &SubchannelState::ready());
        env.expect_ready_picker(&scs[1]);

        // The update drops addr2. addr1 gets a new subchannel: its old one was
        // discarded when addr2 was selected.
        env.send_resolver_update(create_endpoints(&["addr1", "addr3"]))
            .unwrap();
        env.expect_new_subchannels(&["addr1", "addr3"]);
        // The new pass starts at the head of the new list, not where the old
        // pass left off.
        env.expect_connect_to("addr1");
        // The policy reports CONNECTING rather than going IDLE.
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    // When a resolver update arrives during the first pass, subchannels that
    // already failed keep their TRANSIENT_FAILURE state, so the new pass skips
    // them instead of attempting them again (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_update_preserves_subchannel_failure_state() {
        let mut env = new_env();

        // addr1 fails. The pass moves on to addr2.
        env.simulate_failed_connection(&["addr1", "addr2"]);
        env.expect_connect_to("addr2");

        // The new list keeps addr1, which already failed, and adds addr3.
        env.send_resolver_update(create_endpoints(&["addr1", "addr3"]))
            .unwrap();
        // addr1's subchannel is reused; only addr3 gets a new one.
        let sc3 = env.expect_new_subchannel_for("addr3");
        // The new pass skips addr1, though it is first in the list.
        env.expect_connect_to("addr3");
        env.expect_no_events();

        // When addr3 fails too, the pass is over.
        env.send_subchannel_update(&sc3, &SubchannelState::transient_failure("addr3 failed"));
        env.expect_failing_picker("addr3 failed");
        env.expect_request_resolution();
        // addr1 still counts as failed, so it is not retried. Had it been reset
        // to IDLE, the end of the pass would connect it here.
        env.expect_no_events();
    }

    // Updates from subchannels whose addresses were removed by a resolver
    // update are ignored, both during the first pass and in steady state.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_ignores_removed_subchannel_updates() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2"]);

        // Replace the address list with [addr3].
        env.send_resolver_update(create_endpoints(&["addr3"]))
            .unwrap();
        let sc3 = env.expect_new_subchannel_for("addr3");
        env.expect_connect_to("addr3");

        // In the first pass, READY from a removed subchannel does not select
        // it.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_no_events();

        // addr3 fails, ending the first pass.
        env.send_subchannel_update(&sc3, &SubchannelState::transient_failure("addr3 failed"));
        env.expect_failing_picker("addr3 failed");
        env.expect_request_resolution();

        // In steady state, a subchannel going IDLE is asked to connect, but
        // not a removed one.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_no_events();
        // With one address left, every failure in steady state requests
        // re-resolution, but not a removed subchannel's failure.
        env.send_subchannel_update(
            &scs[1],
            &SubchannelState::transient_failure("connection refused"),
        );
        env.expect_no_events();

        // addr3 is still the only address in use.
        env.send_subchannel_update(&sc3, &SubchannelState::idle());
        env.expect_connect_to("addr3");
        env.send_subchannel_update(&sc3, &SubchannelState::ready());
        env.expect_ready_picker(&sc3);
        env.expect_no_events();
    }

    // Tests that updates from a discarded subchannel are ignored during a
    // first pass and in READY, even though its address is still in the
    // address list.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_ignores_stale_subchannel_with_current_address() {
        let mut env = new_env();
        // Selecting addr1 discards the addr2 subchannel.
        let old = env.simulate_successful_connection(&["addr1", "addr2"]);

        // A list without addr1 starts a new pass with a new addr2 subchannel.
        env.send_resolver_update(create_endpoints(&["addr2"]))
            .unwrap();
        let new = env.expect_new_subchannel_for("addr2");
        env.expect_connect_to("addr2");
        env.expect_queuing_picker();

        // A late READY from the discarded addr2 subchannel is ignored.
        env.send_subchannel_update(&old[1], &SubchannelState::ready());
        env.expect_no_events();

        // The new addr2 subchannel is selected.
        env.send_subchannel_update(&new, &SubchannelState::ready());
        env.expect_ready_picker(&new);

        // A late IDLE from the discarded addr2 subchannel does not disconnect
        // the selected subchannel.
        env.send_subchannel_update(&old[1], &SubchannelState::idle());
        env.expect_no_events();
    }

    // Tests that in steady state, updates from a discarded subchannel are
    // ignored, even though its address is still in the address list.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_ignores_stale_subchannel_with_current_address_in_steady_state() {
        let mut env = new_env();
        // Selecting addr1 discards the addr2 subchannel.
        let old = env.simulate_successful_connection(&["addr1", "addr2"]);

        // A list without addr1 starts a new pass with a new addr2 subchannel.
        env.send_resolver_update(create_endpoints(&["addr2"]))
            .unwrap();
        let new = env.expect_new_subchannel_for("addr2");
        env.expect_connect_to("addr2");
        env.expect_queuing_picker();

        // The new addr2 subchannel fails, entering steady state.
        env.send_subchannel_update(
            &new,
            &SubchannelState::transient_failure("connection refused"),
        );
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        // Updates from the discarded addr2 subchannel do not select it or
        // trigger a connection attempt.
        env.send_subchannel_update(&old[1], &SubchannelState::ready());
        env.send_subchannel_update(&old[1], &SubchannelState::idle());
        env.expect_no_events();
    }

    // Tests that a failure from a discarded subchannel does not end the
    // attempt to connect to its address in a new pass.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_ignores_stale_subchannel_failure_during_pass() {
        let mut env = new_env();
        // Selecting addr1 discards the addr2 subchannel.
        let old = env.simulate_successful_connection(&["addr1", "addr2"]);

        // A list without addr1 starts a new pass with a new addr2 subchannel.
        env.send_resolver_update(create_endpoints(&["addr2", "addr3"]))
            .unwrap();
        env.expect_new_subchannels(&["addr2", "addr3"]);
        env.expect_connect_to("addr2");
        env.expect_queuing_picker();

        // A late failure from the discarded addr2 subchannel does not move the
        // pass on to addr3.
        env.send_subchannel_update(
            &old[1],
            &SubchannelState::transient_failure("connection refused"),
        );
        env.expect_no_events();
    }

    // If a resolver error is received while the LB is in the process of
    // connecting to addresses, it should not abort the connection attempt or
    // clear the existing addresses, as long as there are still valid addresses
    // in the LB. This ensures that transient resolver errors do not cause
    // unnecessary disruption to active connection attempts.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_error_during_connecting() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1"]);

        // Simulate resolver error arriving.
        let resolver_error = "dns resolution failed".to_string();
        // The error is returned, so the resolver retries.
        assert_eq!(
            env.send_resolver_error(resolver_error.clone()),
            Err(resolver_error)
        );

        // Resolver errors received during active connection attempts should NOT
        // abort the attempt or force TransientFailure immediately if the load
        // balancer still has valid addresses.
        // Expect NO events to be emitted (no UpdatePicker/RequestResolution).
        env.expect_no_events();

        // The in-progress connection attempt is still honored.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_ready_picker(&scs[0]);
        env.expect_no_events();
    }

    // Tests that when in Transient Failure, receiving a valid resolver update
    // immediately starts connecting without waiting for exit_idle, while
    // continuing to report TRANSIENT_FAILURE until a subchannel is READY
    // (sticky-TF, gRFC A62).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_update_in_transient_failure_starts_connecting_immediately() {
        let mut env = new_env();

        // Initial resolution failure sets Transient Failure.
        let res = env.send_resolver_error("resolver unavailable".to_string());
        assert_eq!(res.unwrap_err(), "resolver unavailable");
        env.expect_failing_picker("resolver unavailable");
        env.expect_request_resolution();

        // A valid resolver update arrives [addr1, addr2]. Subchannels are
        // created and connection initiates immediately without exit_idle. No
        // CONNECTING picker is reported.
        let endpoints = create_endpoints(&["addr1", "addr2"]);
        env.send_resolver_update(endpoints).unwrap();
        let scs = env.expect_new_subchannels(&["addr1", "addr2"]);
        env.expect_connect_to("addr1");
        env.expect_no_events();

        // The policy leaves TRANSIENT_FAILURE once a subchannel is READY.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_ready_picker(&scs[0]);
        env.expect_no_events();
    }

    // Tests that once reporting TRANSIENT_FAILURE after all addresses fail,
    // the policy keeps reporting it across resolver updates and new first
    // passes until a subchannel becomes READY (sticky-TF, gRFC A62).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_sticky_transient_failure_across_resolver_updates() {
        let mut env = new_env();
        env.simulate_failed_connection(&["addr1"]);
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        // Re-resolution returns [addr1, addr2]. A new pass starts without
        // reporting CONNECTING. addr1 already failed, so addr2 is attempted.
        let endpoints = create_endpoints(&["addr1", "addr2"]);
        env.send_resolver_update(endpoints).unwrap();
        let sc2 = env.expect_new_subchannel_for("addr2");
        env.expect_connect_to("addr2");
        env.expect_no_events();
        env.send_subchannel_update(&sc2, &SubchannelState::connecting());
        env.expect_no_events();

        // Another update during the pass also leaves the reported state
        // unchanged. The new pass starts at addr3.
        let endpoints = create_endpoints(&["addr3", "addr2"]);
        env.send_resolver_update(endpoints).unwrap();
        let sc3 = env.expect_new_subchannel_for("addr3");
        env.expect_connect_to("addr3");
        env.expect_no_events();

        // addr2 and then addr3 fail, ending the pass. TRANSIENT_FAILURE is
        // reported again with the latest error.
        env.send_subchannel_update(&sc2, &SubchannelState::transient_failure("addr2 failed"));
        env.expect_no_events();
        env.send_subchannel_update(&sc3, &SubchannelState::transient_failure("addr3 failed"));
        env.expect_failing_picker("addr3 failed");
        env.expect_request_resolution();
        env.expect_no_events();

        // A READY subchannel ends sticky TRANSIENT_FAILURE.
        env.send_subchannel_update(&sc3, &SubchannelState::ready());
        env.expect_ready_picker(&sc3);
        env.expect_no_events();
    }

    // Tests that a resolver error while reporting TRANSIENT_FAILURE updates the
    // picker with the resolver error, but keeps using the current subchannels.
    // The returned error makes the resolver retry, so no re-resolution is
    // requested.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_error_in_transient_failure_keeps_subchannels() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1"]);
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        let res = env.send_resolver_error("dns failure".to_string());
        assert_eq!(res.unwrap_err(), "dns failure");
        env.expect_failing_picker("dns failure");
        env.expect_no_events();

        // The existing subchannel is still retried and can become READY.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_ready_picker(&scs[0]);
        env.expect_no_events();
    }

    // A resolver error during a connection pass doesn't stop the pass: the
    // Connection Attempt Delay timer still moves it on to the next address
    // (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_error_keeps_connection_attempt_timer() {
        let mut env = new_env();
        env.simulate_connection(&["addr1", "addr2"]);

        // A resolver error arrives while addr1's attempt is in flight.
        assert_eq!(
            env.send_resolver_error("dns failure".to_string()),
            Err("dns failure".to_string())
        );
        env.expect_no_events();

        env.fire_timer().await;
        env.expect_connect_to("addr2");
        env.expect_no_events();
    }

    // The first pass ends only when every address has failed during this pass.
    //
    // A later attempt failing while an earlier one is still in flight does not
    // end it. Nor does a failure reported before the pass reached the address:
    // that subchannel may be IDLE again by then, and the pass attempts it and
    // waits for the result.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_pass_ends_when_every_attempt_in_it_fails() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2", "addr3"]);

        // addr2 fails and finishes backoff before the pass reaches it.
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 failed"));
        env.send_subchannel_update(&scs[1], &SubchannelState::idle());
        env.expect_no_events();

        // addr1 fails; the pass moves on and attempts addr2.
        env.send_subchannel_update(&scs[0], &SubchannelState::transient_failure("addr1 failed"));
        env.expect_connect_to("addr2");
        env.expect_no_events();

        // addr2's timer moves the pass on to addr3, the last address, which
        // fails while addr2's attempt is still in flight. Every address has now
        // failed once, but the pass is not over: addr2's earlier failure does
        // not count, and its attempt in this pass has not finished.
        env.fire_timer().await;
        env.expect_connect_to("addr3");
        env.send_subchannel_update(&scs[2], &SubchannelState::transient_failure("addr3 failed"));
        env.expect_no_events();

        // addr2's attempt fails too, ending the pass with its error.
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 again"));
        env.expect_failing_picker("addr2 again");
        env.expect_request_resolution();
        env.expect_no_events();

        // With the pass over, each subchannel that finishes its backoff is
        // asked to connect again, unlike addr2's IDLE during the pass.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.send_subchannel_update(&scs[1], &SubchannelState::idle());
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[2], &SubchannelState::idle());
        env.expect_connect_to("addr3");
        env.expect_no_events();
    }

    // If new_subchannel returns a subchannel that is already READY, the policy
    // selects it immediately, without asking any other subchannel to connect
    // (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_new_subchannel_initially_ready() {
        let mut env = new_env();
        env.send_resolver_update_with_initial_states(
            &["addr1", "addr2", "addr3"],
            &[("addr2", SubchannelState::ready())],
        )
        .unwrap();

        let scs = env.take_new_subchannels();
        env.expect_ready_picker(&scs["addr2"]);
        env.expect_no_events();
    }

    // If new_subchannel returns a subchannel already in TRANSIENT_FAILURE, the
    // first pass counts it as failed and skips to the next address (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_new_subchannel_initially_transient_failure() {
        let mut env = new_env();
        env.send_resolver_update_with_initial_states(
            &["addr1", "addr2"],
            &[(
                "addr1",
                SubchannelState::transient_failure("initial failure"),
            )],
        )
        .unwrap();

        let scs = env.expect_new_subchannels(&["addr1", "addr2"]);
        env.expect_connect_to("addr2");
        env.expect_queuing_picker();
        env.expect_no_events();

        // Once addr2 also fails, the pass finishes without waiting for addr1.
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 failed"));
        env.expect_failing_picker("addr2 failed");
        env.expect_request_resolution();
        env.expect_no_events();

        // With the pass over, addr1, which the pass skipped, is asked to
        // connect once it finishes its backoff.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.expect_no_events();
    }

    // When every subchannel starts in TRANSIENT_FAILURE, before any connection
    // error has been recorded, the pass ends at once: the policy reports the
    // last of their errors in address order, and requests re-resolution.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_all_subchannels_start_in_transient_failure() {
        let mut env = new_env();
        env.send_resolver_update_with_initial_states(
            &["addr1", "addr2"],
            &[
                ("addr1", SubchannelState::transient_failure("addr1 failed")),
                ("addr2", SubchannelState::transient_failure("addr2 failed")),
            ],
        )
        .unwrap();
        env.expect_new_subchannels(&["addr1", "addr2"]);
        // Nothing is attempted. With no error recorded yet, the reported error
        // comes from the subchannels' own states.
        env.expect_failing_picker("addr2 failed");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // When a new address list brings a subchannel that is already in
    // TRANSIENT_FAILURE, its error is newer than the recorded one, so the pass
    // that ends at once reports it.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_new_failing_subchannel_error_is_latest() {
        let mut env = new_env();
        env.simulate_failed_connection(&["addr1"]);
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        env.send_resolver_update_with_initial_states(
            &["addr2"],
            &[("addr2", SubchannelState::transient_failure("addr2 failed"))],
        )
        .unwrap();
        env.expect_new_subchannels(&["addr2"]);
        // addr2's error replaces addr1's older one.
        env.expect_failing_picker("addr2 failed");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // When a pass finds every subchannel in TRANSIENT_FAILURE and no
    // connection error has been recorded, the policy reports a generic one.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_all_subchannels_failing_without_errors() {
        let mut env = new_env();
        let failing = SubchannelState {
            connectivity_state: ConnectivityState::TransientFailure,
            last_connection_error: None,
        };
        env.send_resolver_update_with_initial_states(
            &["addr1", "addr2"],
            &[("addr1", failing.clone()), ("addr2", failing)],
        )
        .unwrap();
        env.expect_new_subchannels(&["addr1", "addr2"]);
        env.expect_failing_picker("all addresses in transient failure");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // A new address list takes the reported error from its own failing
    // subchannels, in list order: after a reorder, the error of the failing
    // subchannel that is now last.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_reordered_failing_subchannels_report_last_error() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1", "addr2"]);
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 failed"));
        env.expect_failing_picker("addr2 failed");
        env.expect_request_resolution();

        env.send_resolver_update(create_endpoints(&["addr2", "addr1"]))
            .unwrap();
        // addr1 is now last.
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // A new address list that removes a failing address no longer reports
    // that address's error.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_removed_address_error_not_reported() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1", "addr2"]);
        env.expect_connect_to("addr2");
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 failed"));
        env.expect_failing_picker("addr2 failed");
        env.expect_request_resolution();

        // addr2 is removed while addr1 is still failing.
        env.send_resolver_update(create_endpoints(&["addr1"]))
            .unwrap();
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // Freshest Error Caching (Steady State)
    // Ensures background failures during Steady State continuously overwrite
    // stale connection errors.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_steady_state_freshest_error() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1"]);

        // Consume exhaustion events.
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        // Simulate background failure during Steady State with net-new error
        // telemetry. With one subchannel, every failure in steady state
        // reaches the failure count that triggers re-resolution.
        env.send_subchannel_update(
            &scs[0],
            &SubchannelState::transient_failure("steady state network drop"),
        );
        env.expect_failing_picker("steady state network drop");
        env.expect_request_resolution();

        // Verify policy caches the freshest error: a new pass over the same
        // address finds its subchannel in TransientFailure, and reports that
        // error.
        env.send_resolver_update(create_endpoints(&["addr1"]))
            .unwrap();
        env.expect_failing_picker("steady state network drop");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // A pass that starts with every subchannel already in TRANSIENT_FAILURE
    // enters steady state: a subchannel that then finishes its backoff is
    // reconnected, without TRANSIENT_FAILURE being reported again.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_pass_starting_in_transient_failure_enters_steady_state() {
        let mut env = new_env();
        let scs = env.simulate_failed_connection(&["addr1"]);
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        // addr1 is reused and still in TRANSIENT_FAILURE, so the new pass has
        // nothing to attempt.
        env.send_resolver_update(create_endpoints(&["addr1"]))
            .unwrap();
        env.expect_failing_picker("connection refused");
        env.expect_request_resolution();

        // In steady state, addr1 finishing its backoff only reconnects it.
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_connect_to("addr1");
        env.expect_no_events();
    }

    // Tests that when a selected subchannel disconnects (transitions to Idle),
    // the policy reports an Idle state and uses an IdlePicker. When an RPC
    // occurs, the IdlePicker schedules work, and when the work runs the policy
    // performs a full connection attempt pass over the whole address list,
    // with a new subchannel for each address.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_disconnect_to_idle_and_reconnect() {
        let mut env = new_env();
        let scs = env.simulate_successful_connection(&["addr1", "addr2"]);

        // Simulate the subchannel disconnecting (transitioning to Idle).
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        let idle_picker = env.expect_idle_picker_after_disconnect();

        // At this point, there should be no more events, as we are waiting for
        // an RPC.
        env.expect_no_events();

        // Simulate an RPC (pick) happening.
        let pick_result = idle_picker.pick(PickOptions::new(
            &test_utils::new_request_headers(),
            &CallOptions::new(),
        ));
        assert!(matches!(pick_result, PickResult::Queue));

        // The picker should schedule work. Run it to execute the scheduled
        // connection attempt.
        env.run_work();

        // Verify that the policy reconnects with a new subchannel for every
        // address, starting with addr1, and the picker goes to Connecting.
        let new_scs = env.expect_new_subchannels(&["addr1", "addr2"]);
        env.expect_connect_to("addr1");
        env.expect_queuing_picker();

        // The reconnect is a new pass over the whole list: when addr1 fails,
        // the policy moves on to addr2.
        env.send_subchannel_update(
            &new_scs[0],
            &SubchannelState::transient_failure("connection refused"),
        );
        env.expect_connect_to("addr2");
        env.expect_no_events();
    }

    // After a disconnect, a resolver update leaves the policy IDLE without
    // creating subchannels until exit_idle is called, which connects to the
    // new address list.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_resolver_update_after_disconnect_stays_idle() {
        let mut env = new_env();
        let scs = env.simulate_successful_connection(&["addr1", "addr2"]);
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_idle_picker_after_disconnect();

        // The update creates no subchannels and connects nothing: the policy
        // stays IDLE.
        let endpoints = create_endpoints(&["addr3", "addr4"]);
        env.send_resolver_update(endpoints).unwrap();
        env.expect_no_events();

        // exit_idle creates subchannels for the new list, connects to its first
        // address, and reports CONNECTING.
        env.policy.exit_idle(&mut env.tcc);
        env.expect_new_subchannels(&["addr3", "addr4"]);
        env.expect_connect_to("addr3");
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    // While IDLE after a disconnect, updates from the old subchannels are
    // ignored. A resolver error is ignored too, and a further list replaces
    // the stored one, still without connecting. exit_idle connects to the
    // latest list.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_idle_ignores_old_subchannels_and_uses_latest_list() {
        let mut env = new_env();
        let scs = env.simulate_successful_connection(&["addr1", "addr2"]);
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_idle_picker_after_disconnect();
        env.send_resolver_update(create_endpoints(&["addr3"]))
            .unwrap();
        env.expect_no_events();

        // addr1's subchannel was dropped: its READY report doesn't select it.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_no_events();

        // A resolver error changes nothing the policy reports.
        assert_eq!(
            env.send_resolver_error("resolver unavailable".to_string()),
            Err("resolver unavailable".to_string())
        );
        env.expect_no_events();

        env.send_resolver_update(create_endpoints(&["addr4"]))
            .unwrap();
        env.expect_no_events();

        env.policy.exit_idle(&mut env.tcc);
        env.expect_new_subchannels(&["addr4"]);
        env.expect_connect_to("addr4");
        env.expect_queuing_picker();
        env.expect_no_events();
    }

    // When exit_idle switches to a list received while IDLE, a subchannel that
    // is already READY is selected without asking any subchannel to connect.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_exit_idle_selects_ready_subchannel_from_new_list() {
        let mut env = new_env();
        let scs = env.simulate_successful_connection(&["addr1"]);
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_idle_picker_after_disconnect();
        env.send_resolver_update(create_endpoints(&["addr2", "addr3"]))
            .unwrap();
        env.expect_no_events();

        // addr3's new subchannel is already READY.
        let mut controller = InitialStateController {
            tcc: &mut env.tcc,
            initial_states: HashMap::from([("addr3", SubchannelState::ready())]),
        };
        env.policy.exit_idle(&mut controller);
        let scs = env.expect_new_subchannels(&["addr2", "addr3"]);
        env.expect_ready_picker(&scs[1]);
        env.expect_no_events();
    }

    // Tests that exit_idle is a no-op before the first resolver update or
    // while Connecting or Ready.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_exit_idle() {
        let mut env = new_env();

        // Before any resolver update (Idle, but subchannels is empty),
        // exit_idle should be a no-op.
        env.policy.exit_idle(&mut env.tcc);
        env.expect_no_events();

        // While Connecting, exit_idle should be a no-op.
        let scs = env.simulate_connection(&["addr1"]);

        env.policy.exit_idle(&mut env.tcc);
        env.expect_no_events();

        // While Ready, exit_idle should be a no-op and keep the selected
        // subchannel active.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_ready_picker(&scs[0]);

        env.policy.exit_idle(&mut env.tcc);
        env.expect_no_events();
    }

    // Timer work queued behind a READY and then IDLE update is delivered after
    // the LB has returned to Idle. It must not be treated as a connection
    // request.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_stale_timer_work_ignored_in_idle() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2"]);

        // Hold the timer's work, as if READY and IDLE were queued before it.
        env.advance_past_timer().await;
        let timer_work = env.expect_schedule_work();
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_ready_picker(&scs[0]);
        env.send_subchannel_update(&scs[0], &SubchannelState::idle());
        env.expect_idle_picker_after_disconnect();

        env.policy.work(timer_work, &mut env.tcc);
        env.expect_no_events();
    }

    // An earlier connection attempt that succeeds after the timer moved the
    // pass on is selected, and the running timer is cancelled (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_earlier_attempt_ready_cancels_timer() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2", "addr3", "addr4"]);

        // Each timer moves the pass on and starts the next attempt's timer: the
        // second timer fires only because the first one started it.
        env.fire_timer().await;
        env.expect_connect_to("addr2");
        env.fire_timer().await;
        env.expect_connect_to("addr3");

        // addr1's attempt, from two timers back, succeeds and is selected.
        env.send_subchannel_update(&scs[0], &SubchannelState::ready());
        env.expect_ready_picker(&scs[0]);

        // No timer fires: the timer for addr3's attempt was cancelled.
        env.advance_past_timer().await;
        env.expect_no_events();
    }

    // When the current connection attempt fails, the next attempt starts at
    // once with its own Connection Attempt Delay timer; the failed attempt's
    // timer is cancelled (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_attempt_failure_restarts_timer() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2", "addr3"]);

        // addr1 fails partway through its delay; addr2 is attempted at once.
        env.advance_time(CONNECTION_ATTEMPT_DELAY / 2).await;
        env.send_subchannel_update(&scs[0], &SubchannelState::transient_failure("addr1 failed"));
        env.expect_connect_to("addr2");
        env.expect_no_events();

        // Past addr1's original deadline, but before addr2's: nothing fires.
        env.advance_time(CONNECTION_ATTEMPT_DELAY * 3 / 4).await;
        env.expect_no_events();

        // addr2's own timer fires 250ms after its attempt started, moving the
        // pass on to addr3.
        env.advance_time(CONNECTION_ATTEMPT_DELAY / 4 + Duration::from_millis(1))
            .await;
        env.run_work();
        env.expect_connect_to("addr3");
        env.expect_no_events();
    }

    // When the current connection attempt fails and no subchannel is left to
    // attempt, the pass cancels the Connection Attempt Delay timer and waits
    // for the earlier attempts to finish (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_attempt_failure_with_nothing_left_cancels_timer() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2", "addr3"]);

        env.fire_timer().await;
        env.expect_connect_to("addr2");

        // addr3 fails before the pass reaches it, then addr2 fails while addr1
        // is still connecting.
        env.send_subchannel_update(&scs[2], &SubchannelState::transient_failure("addr3 failed"));
        env.send_subchannel_update(&scs[1], &SubchannelState::transient_failure("addr2 failed"));
        env.expect_no_events();

        env.advance_past_timer().await;
        env.expect_no_events();

        // addr1 fails, ending the pass.
        env.send_subchannel_update(&scs[0], &SubchannelState::transient_failure("addr1 failed"));
        env.expect_failing_picker("addr1 failed");
        env.expect_request_resolution();
        env.expect_no_events();
    }

    // With a single address, the only connection attempt is on the last
    // subchannel, so no timer is started (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_no_timer_for_single_address() {
        let mut env = new_env();
        env.simulate_connection(&["addr1"]);

        env.advance_past_timer().await;
        env.expect_no_events();
    }

    // When the pass reaches the last address of a multi-address list, no
    // timer is started for it (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_no_timer_for_last_address() {
        let mut env = new_env();
        env.simulate_connection(&["addr1", "addr2"]);

        // addr1's timer moves the pass on to addr2, the last address.
        env.fire_timer().await;
        env.expect_connect_to("addr2");

        env.advance_past_timer().await;
        env.expect_no_events();
    }

    // Timer work from an earlier first pass, delivered after a resolver update
    // started a new pass, does not move the new pass on.
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_stale_timer_work_ignored_in_new_pass() {
        let mut env = new_env();
        env.simulate_connection(&["addr1", "addr2"]);

        // Hold the timer's work, as if the resolver update was handled before
        // it. The new pass reuses the subchannels and starts over at addr1.
        env.advance_past_timer().await;
        let timer_work = env.expect_schedule_work();
        env.send_resolver_update(create_endpoints(&["addr1", "addr2"]))
            .unwrap();
        env.expect_connect_to("addr1");
        env.expect_no_events();

        // The stale work does not move the new pass on to addr2.
        env.policy.work(timer_work, &mut env.tcc);
        env.expect_no_events();

        // The new pass's own timer moves it on to addr2.
        env.fire_timer().await;
        env.expect_connect_to("addr2");
        env.expect_no_events();
    }

    // If new_subchannel returns a subchannel already in CONNECTING, the first
    // pass waits on it without calling connect(), and advances when the
    // Connection Attempt Delay timer fires (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_new_subchannel_initially_connecting() {
        let mut env = new_env();
        env.send_resolver_update_with_initial_states(
            &["addr1", "addr2"],
            &[("addr1", SubchannelState::connecting())],
        )
        .unwrap();

        env.expect_new_subchannels(&["addr1", "addr2"]);
        env.expect_queuing_picker();
        env.expect_no_events();

        env.fire_timer().await;
        env.expect_connect_to("addr2");
        env.expect_no_events();
    }

    // When a new address list starts a new pass at a subchannel that already
    // reported CONNECTING, the pass waits on it without asking it to connect
    // again, and advances when the Connection Attempt Delay timer fires
    // (gRFC A61).
    #[tokio::test(start_paused = true)]
    async fn test_pick_first_new_pass_waits_on_connecting_subchannel() {
        let mut env = new_env();
        let scs = env.simulate_connection(&["addr1", "addr2"]);
        env.send_subchannel_update(&scs[0], &SubchannelState::connecting());
        env.expect_no_events();

        env.send_resolver_update(create_endpoints(&["addr1", "addr3"]))
            .unwrap();
        env.expect_new_subchannel_for("addr3");
        // addr1 is still connecting, so it is not asked to connect again.
        env.expect_no_events();

        env.fire_timer().await;
        env.expect_connect_to("addr3");
        env.expect_no_events();
    }
}
