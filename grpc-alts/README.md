# grpc-alts

[ALTS] (Application Layer Transport Security) channel and server credentials
for [`grpc`](../grpc).

ALTS is a mutual authentication and transport encryption system developed by
Google. It is available to workloads running on Google Cloud Platform, where
the handshake is performed by the ALTS handshaker service provided by the
metadata server.

> NOTE: This version is a preview and not recommended for any production
> use.  All APIs are unstable.  Proceed at your own risk.

## License

This project is licensed under the [MIT license](../LICENSE) and/or the [`Apache
license 2.0`](https://www.apache.org/licenses/LICENSE-2.0.txt).

[ALTS]: https://cloud.google.com/docs/security/encryption-in-transit/application-layer-transport-security
