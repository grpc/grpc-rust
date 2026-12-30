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

//! Helpers shared by the tests of several modules.

use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use serde_json::json;
use xds_test_util::RunningControlPlane;
use xds_test_util::XdsTestControlPlaneService;
use xds_test_util::config::AdsTypeUrl;
use xds_test_util::config::build_cla;
use xds_test_util::config::build_cluster;
use xds_test_util::config::build_logical_dns_cluster;
use xds_test_util::config::build_rds_listener;
use xds_test_util::config::build_route_config_with_clusters;

use crate::bootstrap::BootstrapConfig;
use crate::client_pool::SharedXdsClient;
use crate::client_pool::XdsClientPool;

/// How long tests wait for something asynchronous to happen.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(10);

/// Waits for `future`. Panics if it doesn't complete within [`TIMEOUT`].
pub(crate) async fn with_timeout<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(TIMEOUT, future)
        .await
        .expect("timed out")
}

/// Waits until `condition` holds, checking it every 10 milliseconds. Panics
/// if it doesn't within [`TIMEOUT`].
pub(crate) async fn eventually(condition: impl Fn() -> bool) {
    with_timeout(async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}

/// A running test control plane that serves a Listener, which fetches its
/// RouteConfiguration via RDS, and a set of EDS clusters. The names of all of
/// them are given to [`TestControlPlane::start`].
pub(crate) struct TestControlPlane {
    control_plane: RunningControlPlane,
    /// Name of the RouteConfiguration that the Listener fetches.
    route_config: String,
}

impl TestControlPlane {
    /// Starts a control plane that serves:
    ///
    /// * the Listener `listener`, which fetches the RouteConfiguration
    ///   `route_config` via RDS;
    /// * for each name in `clusters`, a CDS Cluster (configured for EDS) and an
    ///   EDS ClusterLoadAssignment with one endpoint.
    ///
    /// It serves no RouteConfiguration until [`Self::set_route_clusters`] or
    /// [`Self::set_route_domain`] is called.
    pub(crate) async fn start(listener: &str, route_config: &str, clusters: &[&str]) -> Self {
        let control_plane = XdsTestControlPlaneService::new()
            .start()
            .await
            .expect("start control plane");
        let control_plane = Self {
            control_plane,
            route_config: route_config.to_owned(),
        };
        let service = control_plane.service();
        service.set_xds_config(
            &AdsTypeUrl::Lds,
            by_name(&[listener], |name| build_rds_listener(name, route_config)),
        );
        service.set_xds_config(&AdsTypeUrl::Cds, by_name(clusters, build_cluster));
        service.set_xds_config(
            &AdsTypeUrl::Eds,
            by_name(clusters, |name| {
                build_cla(name, &[("127.0.0.1".to_owned(), 8080)])
            }),
        );
        control_plane
    }

    /// The control plane's service, for inspecting its subscribers.
    pub(crate) fn service(&self) -> &XdsTestControlPlaneService {
        self.control_plane.get_service()
    }

    /// Replaces the CDS resources with LogicalDNS clusters given as `(name, host, port)`.
    pub(crate) fn set_dns_clusters(&self, clusters: &[(&str, &str, u16)]) {
        self.service().set_xds_config(
            &AdsTypeUrl::Cds,
            clusters
                .iter()
                .map(|&(name, host, port)| {
                    (name.to_owned(), build_logical_dns_cluster(name, host, port))
                })
                .collect(),
        );
    }

    /// Serves the RouteConfiguration with one virtual host, which matches
    /// every authority and sends the RPCs whose path starts with
    /// "/\<cluster\>" to that cluster, for each of `clusters`.
    pub(crate) fn set_route_clusters(&self, clusters: &[&str]) {
        self.set_route_domain("*", clusters);
    }

    /// Like [`Self::set_route_clusters`], but the virtual host is for
    /// `domain` only.
    pub(crate) fn set_route_domain(&self, domain: &str, clusters: &[&str]) {
        let clusters: Vec<String> = clusters.iter().map(|c| (*c).to_owned()).collect();
        let mut route_config = build_route_config_with_clusters(&self.route_config, &clusters);
        route_config.virtual_hosts[0].domains = vec![domain.to_owned()];
        self.service().set_xds_config(
            &AdsTypeUrl::Rds,
            HashMap::from([(self.route_config.clone(), route_config)]),
        );
    }

    /// Returns an xDS client for this control plane, from a pool of its own.
    pub(crate) fn xds_client(&self) -> SharedXdsClient {
        let bootstrap = json!({
            "xds_servers": [{
                "server_uri": format!("dns:///{}", self.control_plane.addr()),
                "channel_creds": [{ "type": "insecure" }]
            }]
        });
        let bootstrap =
            BootstrapConfig::from_json(&bootstrap.to_string()).expect("valid bootstrap");
        XdsClientPool::new().get_or_create("xds:///test", &bootstrap, grpc_tokio::runtime(), None)
    }
}

fn by_name<M>(names: &[&str], build: impl Fn(&str) -> M) -> HashMap<String, M> {
    names
        .iter()
        .map(|name| ((*name).to_owned(), build(name)))
        .collect()
}
