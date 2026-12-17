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

use std::any::Any;
use std::any::TypeId;
use std::fmt;
use std::hash::Hash;
use std::hash::Hasher;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use http::HeaderValue;

mod sealed {
    use std::any::Any;
    use std::any::TypeId;
    use std::hash::Hash;
    use std::hash::Hasher;

    #[diagnostic::on_unimplemented(
        message = "`{Self}` must implement `PartialEq`, `Eq`, and `Hash` to be an `Address`",
        label = "add `#[derive(PartialEq, Eq, Hash)]` to `{Self}`"
    )]
    pub trait DynEqHash: Any {
        fn dyn_eq(&self, other: &dyn Any) -> bool;
        fn dyn_hash(&self, state: &mut dyn Hasher);
    }

    impl<T: Eq + Hash + Any> DynEqHash for T {
        fn dyn_eq(&self, other: &dyn Any) -> bool {
            other.downcast_ref::<Self>() == Some(self)
        }

        fn dyn_hash(&self, mut state: &mut dyn Hasher) {
            TypeId::of::<Self>().hash(&mut state);
            self.hash(&mut state);
        }
    }
}

/// A network address used across gRPC clients, servers, listeners, and
/// [`ConnectionInfo`](super::ConnectionInfo).
///
/// Implementations must be `PartialEq + Eq + Hash` (typically derived), which
/// gives every [`ArcAddress`] structural equality and hashing.  Two addresses
/// of different concrete types never compare equal.  All implementations also
/// provide a human-readable representation via [`Display`](fmt::Display).
///
/// Addresses are passed around type-erased as [`ArcAddress`]; use
/// [`ArcAddress::downcast_ref`] to access the concrete type.
///
/// On the client, the concrete type of an address selects the transport used
/// to connect to it.
pub trait Address: sealed::DynEqHash + fmt::Debug + fmt::Display + Send + Sync + 'static {}

impl PartialEq for dyn Address + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.dyn_eq(other)
    }
}

impl Eq for dyn Address + '_ {}

impl Hash for dyn Address + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.dyn_hash(state);
    }
}

// ---------------------------------------------------------------------------
// ArcAddress
// ---------------------------------------------------------------------------

/// A type-erased, cheaply cloneable [`Address`].
///
/// `ArcAddress` implements `Eq` and `Hash` by delegating to the underlying
/// address, so it may be used directly as a map key.  `Debug` and `Display`
/// are also delegated to the underlying address.
#[derive(Clone)]
pub struct ArcAddress(Arc<dyn Address>);

impl ArcAddress {
    /// Wraps `address` in an `ArcAddress`.
    pub fn new(address: impl Address) -> Self {
        Self(Arc::new(address))
    }

    /// Converts a shared `address` into an `ArcAddress` without allocating.
    pub fn from_arc(address: Arc<dyn Address>) -> Self {
        Self(address)
    }

    /// Returns a reference to the underlying address if its concrete type is
    /// `T`.
    pub fn downcast_ref<T: Address>(&self) -> Option<&T> {
        (&*self.0 as &dyn Any).downcast_ref()
    }

    /// Returns the [`TypeId`] of the underlying address's concrete type.
    pub(crate) fn address_type_id(&self) -> TypeId {
        (&*self.0 as &dyn Any).type_id()
    }
}

impl<T: Address> From<T> for ArcAddress {
    fn from(address: T) -> Self {
        Self::new(address)
    }
}

impl From<Arc<dyn Address>> for ArcAddress {
    fn from(address: Arc<dyn Address>) -> Self {
        Self::from_arc(address)
    }
}

impl AsRef<dyn Address> for ArcAddress {
    fn as_ref(&self) -> &dyn Address {
        &*self.0
    }
}

// `PartialEq` can't be derived for a field of type `Arc<dyn Trait>`
// (rust-lang/rust#31740), and deriving only `Hash` would trigger
// `clippy::derived_hash_with_manual_eq`.
impl PartialEq for ArcAddress {
    fn eq(&self, other: &Self) -> bool {
        *self.0 == *other.0
    }
}

impl Eq for ArcAddress {}

impl Hash for ArcAddress {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl fmt::Debug for ArcAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl fmt::Display for ArcAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.0, f)
    }
}

// ---------------------------------------------------------------------------
// TcpAddress
// ---------------------------------------------------------------------------

/// A TCP/IP network address wrapping [`std::net::SocketAddr`].
///
/// `Display`-formats as `<ip>:<port>` (e.g. `127.0.0.1:8080` or `[::1]:443`)
/// and `Debug`-formats as `TcpAddress(<ip>:<port>)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TcpAddress(SocketAddr);

impl TcpAddress {
    /// Creates a new `TcpAddress` from a [`SocketAddr`].
    pub const fn new(addr: SocketAddr) -> Self {
        Self(addr)
    }

    /// Returns the underlying [`SocketAddr`].
    pub const fn socket_addr(&self) -> SocketAddr {
        self.0
    }
}

impl From<SocketAddr> for TcpAddress {
    fn from(addr: SocketAddr) -> Self {
        Self(addr)
    }
}

impl From<TcpAddress> for SocketAddr {
    fn from(addr: TcpAddress) -> Self {
        addr.0
    }
}

impl fmt::Display for TcpAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Address for TcpAddress {}

// ---------------------------------------------------------------------------
// UnixAddress
// ---------------------------------------------------------------------------

/// A Unix domain socket address.
///
/// Represents a filesystem pathname socket (e.g. `/tmp/grpc.sock`), a
/// Linux/Android abstract namespace socket, or an unnamed socket (such as an
/// unbound client peer).
///
/// `UnixAddress` is available on all platforms so that addresses can be
/// created, compared, and inspected portably.  However, connecting to and
/// listening on Unix domain sockets is currently only supported on Unix
/// platforms, and abstract namespace sockets only on Linux and Android.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnixAddress {
    kind: UnixAddressKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum UnixAddressKind {
    Pathname(PathBuf),
    Abstract(Vec<u8>),
    Unnamed,
}

impl UnixAddress {
    /// Creates a pathname Unix domain socket address.
    ///
    /// Returns [`InvalidInput`](io::ErrorKind::InvalidInput) if `path` contains
    /// a NUL byte.  Use [`from_abstract_name`](Self::from_abstract_name)
    /// instead for abstract sockets.
    pub fn from_pathname(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        if path.as_os_str().as_encoded_bytes().contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unix socket paths must not contain NUL bytes",
            ));
        }
        Ok(Self {
            kind: UnixAddressKind::Pathname(path),
        })
    }

    /// Creates an abstract namespace Unix domain socket address (without a
    /// leading NUL byte).
    pub fn from_abstract_name(name: impl Into<Vec<u8>>) -> Self {
        Self {
            kind: UnixAddressKind::Abstract(name.into()),
        }
    }

    /// Creates an unnamed Unix domain socket address.
    pub fn unnamed() -> Self {
        Self {
            kind: UnixAddressKind::Unnamed,
        }
    }

    /// Creates a `UnixAddress` from a [`std::os::unix::net::SocketAddr`].
    #[cfg(unix)]
    pub fn from_socket_addr(addr: &std::os::unix::net::SocketAddr) -> Self {
        if let Some(path) = addr.as_pathname() {
            // Paths from the OS never contain NUL bytes.
            return Self {
                kind: UnixAddressKind::Pathname(path.to_path_buf()),
            };
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            #[cfg(target_os = "android")]
            use std::os::android::net::SocketAddrExt;
            #[cfg(target_os = "linux")]
            use std::os::linux::net::SocketAddrExt;
            if let Some(name) = addr.as_abstract_name() {
                return Self::from_abstract_name(name);
            }
        }
        Self::unnamed()
    }

    /// Returns the filesystem path if this is a pathname address.
    pub fn as_pathname(&self) -> Option<&Path> {
        match &self.kind {
            UnixAddressKind::Pathname(path) => Some(path.as_path()),
            _ => None,
        }
    }

    /// Returns the abstract socket name bytes (without a leading NUL byte) if
    /// this is an abstract namespace address.
    pub fn as_abstract_name(&self) -> Option<&[u8]> {
        match &self.kind {
            UnixAddressKind::Abstract(name) => Some(name.as_slice()),
            _ => None,
        }
    }

    /// Returns `true` if this is an unnamed Unix domain socket address.
    pub fn is_unnamed(&self) -> bool {
        matches!(self.kind, UnixAddressKind::Unnamed)
    }

    /// Converts this address into a [`PathBuf`] suitable for
    /// [`GrpcRuntime::unix_stream`](crate::rt::GrpcRuntime::unix_stream).
    ///
    /// On Linux and Android, abstract names are encoded with a leading NUL
    /// byte as expected by `tokio::net::UnixStream::connect`.
    pub(crate) fn to_path_buf(&self) -> Result<PathBuf, String> {
        match &self.kind {
            UnixAddressKind::Pathname(path) => Ok(path.clone()),
            UnixAddressKind::Abstract(name) => {
                #[cfg(any(target_os = "linux", target_os = "android"))]
                {
                    use std::ffi::OsString;
                    use std::os::unix::ffi::OsStringExt;

                    let mut bytes = Vec::with_capacity(name.len() + 1);
                    bytes.push(0);
                    bytes.extend_from_slice(name);
                    Ok(PathBuf::from(OsString::from_vec(bytes)))
                }
                #[cfg(not(any(target_os = "linux", target_os = "android")))]
                {
                    let _ = name;
                    Err("abstract Unix sockets are only supported on Linux and Android".to_string())
                }
            }
            UnixAddressKind::Unnamed => Err("cannot connect to an unnamed Unix socket".to_string()),
        }
    }
}

#[cfg(unix)]
impl From<&std::os::unix::net::SocketAddr> for UnixAddress {
    fn from(addr: &std::os::unix::net::SocketAddr) -> Self {
        Self::from_socket_addr(addr)
    }
}

impl fmt::Display for UnixAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            UnixAddressKind::Pathname(path) => write!(f, "{}", path.display()),
            UnixAddressKind::Abstract(name) => write!(f, "@{}", String::from_utf8_lossy(name)),
            UnixAddressKind::Unnamed => f.write_str("<unnamed>"),
        }
    }
}

impl Address for UnixAddress {}

// ---------------------------------------------------------------------------
// HttpProxyAddress
// ---------------------------------------------------------------------------

/// Configuration options for establishing an HTTP `CONNECT` proxy tunnel.
#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub(crate) struct ProxyOptions {
    proxy_authorization_header: Option<HeaderValue>,
    target_authority: String,
}

impl ProxyOptions {
    /// Creates a new `ProxyOptions`.
    ///
    /// # Arguments
    /// * `target_authority` - The address of the target server to connect to
    ///   (host:port). Must be a valid hostname.
    /// * `proxy_authorization_header` - The value of the `Proxy-Authorization` header, if present.
    pub(crate) fn new(
        target_authority: String,
        proxy_authorization_header: Option<HeaderValue>,
    ) -> Self {
        Self {
            proxy_authorization_header,
            target_authority,
        }
    }

    /// Returns the value of the `Proxy-Authorization` header, if present.
    pub(crate) fn proxy_authorization_header(&self) -> Option<&HeaderValue> {
        self.proxy_authorization_header.as_ref()
    }

    /// Returns the address of the proxy server to connect to (host:port).
    /// This is Punycode-encoded, i.e., it's a valid URL host:port.
    pub(crate) fn target_authority(&self) -> &str {
        &self.target_authority
    }
}

/// An [`Address`] that connects to a target via an HTTP `CONNECT` proxy.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct HttpProxyAddress {
    proxy_address: ArcAddress,
    options: Arc<ProxyOptions>,
}

impl HttpProxyAddress {
    /// Wraps `proxy_address` with HTTP `CONNECT` proxy `options`.
    pub(crate) fn new(proxy_address: ArcAddress, options: Arc<ProxyOptions>) -> Self {
        Self {
            proxy_address,
            options,
        }
    }

    /// Returns the underlying proxy server address.
    pub(crate) fn proxy_address(&self) -> &ArcAddress {
        &self.proxy_address
    }

    /// Returns the HTTP `CONNECT` proxy options.
    pub(crate) fn options(&self) -> &ProxyOptions {
        &self.options
    }
}

impl std::fmt::Display for HttpProxyAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (via proxy {})",
            self.options.target_authority(),
            self.proxy_address
        )
    }
}

impl Address for HttpProxyAddress {}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::collections::hash_map::DefaultHasher;
    use std::net::SocketAddr;

    use super::*;

    fn hash_of<T: Hash + ?Sized>(val: &T) -> u64 {
        let mut h = DefaultHasher::new();
        val.hash(&mut h);
        h.finish()
    }

    // -- TcpAddress --

    #[test]
    fn tcp_address_display_debug() {
        let addr: SocketAddr = "127.0.0.1:8080".parse().unwrap();
        let tcp = TcpAddress::new(addr);
        assert_eq!(tcp.socket_addr(), addr);
        assert_eq!(tcp.to_string(), "127.0.0.1:8080");
        assert!(format!("{tcp:?}").contains("127.0.0.1:8080"));
        assert_eq!(SocketAddr::from(tcp), addr);
        assert_eq!(TcpAddress::from(addr), tcp);
    }

    #[test]
    fn tcp_address_downcast() {
        let addr: SocketAddr = "[::1]:443".parse().unwrap();
        let tcp = TcpAddress::new(addr);
        let arc = ArcAddress::new(tcp);
        assert_eq!(arc.downcast_ref::<TcpAddress>(), Some(&tcp));
        assert_eq!(arc.downcast_ref::<UnixAddress>(), None);
        assert_eq!(arc.address_type_id(), TypeId::of::<TcpAddress>());

        // Converting from an existing Arc does not re-wrap.
        let raw: Arc<dyn Address> = Arc::new(tcp);
        let from_arc = ArcAddress::from_arc(raw);
        assert_eq!(from_arc.downcast_ref::<TcpAddress>(), Some(&tcp));
        assert_eq!(from_arc, arc);
    }

    #[test]
    fn arc_address_delegates_display_and_debug() {
        let tcp = TcpAddress::new("127.0.0.1:8080".parse().unwrap());
        let arc = ArcAddress::from(tcp);
        assert_eq!(arc.to_string(), tcp.to_string());
        assert_eq!(format!("{arc:?}"), format!("{tcp:?}"));
    }

    // -- UnixAddress --

    #[test]
    fn unix_address_pathname() {
        let addr = UnixAddress::from_pathname("/tmp/grpc.sock").unwrap();
        assert_eq!(addr.as_pathname(), Some(Path::new("/tmp/grpc.sock")));
        assert_eq!(addr.as_abstract_name(), None);
        assert!(!addr.is_unnamed());
        assert_eq!(addr.to_string(), "/tmp/grpc.sock");
        assert!(format!("{addr:?}").contains("/tmp/grpc.sock"));
        assert_eq!(addr.to_path_buf().unwrap(), PathBuf::from("/tmp/grpc.sock"));

        let arc = ArcAddress::new(addr);
        assert_eq!(
            arc.downcast_ref::<UnixAddress>()
                .and_then(|u| u.as_pathname()),
            Some(Path::new("/tmp/grpc.sock"))
        );
    }

    #[test]
    fn unix_address_abstract() {
        let addr = UnixAddress::from_abstract_name(b"grpc-test");
        assert_eq!(addr.as_pathname(), None);
        assert_eq!(addr.as_abstract_name(), Some(&b"grpc-test"[..]));
        assert!(!addr.is_unnamed());
        assert_eq!(addr.to_string(), "@grpc-test");
        #[cfg(any(target_os = "linux", target_os = "android"))]
        assert_eq!(addr.to_path_buf().unwrap(), PathBuf::from("\0grpc-test"));
    }

    #[test]
    fn unix_address_unnamed() {
        let addr = UnixAddress::unnamed();
        assert_eq!(addr.as_pathname(), None);
        assert_eq!(addr.as_abstract_name(), None);
        assert!(addr.is_unnamed());
        assert_eq!(addr.to_string(), "<unnamed>");
        assert!(addr.to_path_buf().is_err());
    }

    // A NUL byte would make tokio connect to an abstract socket (if leading) or
    // is invalid in a path, so such paths are rejected.
    #[test]
    fn unix_address_pathname_with_nul_rejected() {
        for path in ["\0grpc-test", "/tmp/a\0b"] {
            let err = UnixAddress::from_pathname(path).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_address_from_socket_addr_pathname() {
        let std_addr = std::os::unix::net::SocketAddr::from_pathname("/tmp/grpc.sock").unwrap();
        let addr = UnixAddress::from_socket_addr(&std_addr);
        assert_eq!(addr, UnixAddress::from_pathname("/tmp/grpc.sock").unwrap());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unix_address_from_socket_addr_abstract() {
        use std::os::linux::net::SocketAddrExt;

        let std_addr = std::os::unix::net::SocketAddr::from_abstract_name(b"grpc-test").unwrap();
        let addr = UnixAddress::from_socket_addr(&std_addr);
        assert_eq!(addr, UnixAddress::from_abstract_name(b"grpc-test"));
    }

    #[cfg(unix)]
    #[test]
    fn unix_address_from_socket_addr_unnamed() {
        let (stream, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let local = stream.local_addr().unwrap();
        let addr = UnixAddress::from_socket_addr(&local);
        assert!(addr.is_unnamed());
    }

    // -- Eq and Hash --

    #[test]
    fn arc_address_eq_hash_and_hashmap_lookup() {
        let a1 = ArcAddress::new(TcpAddress::new("127.0.0.1:8080".parse().unwrap()));
        let a2 = ArcAddress::new(TcpAddress::new("127.0.0.1:8080".parse().unwrap()));
        let a3 = ArcAddress::new(TcpAddress::new("127.0.0.1:8081".parse().unwrap()));
        let unix = ArcAddress::new(UnixAddress::from_pathname("127.0.0.1:8080").unwrap());

        assert_eq!(a1, a2);
        assert_eq!(hash_of(&a1), hash_of(&a2));
        assert_ne!(a1, a3);
        assert_ne!(a1, unix);

        // Two distinct concrete types with identical inner values are not equal
        // and produce distinct hashes (due to TypeId inclusion).
        #[derive(Debug, PartialEq, Eq, Hash)]
        struct CustomA(String);
        impl fmt::Display for CustomA {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
        impl Address for CustomA {}

        #[derive(Debug, PartialEq, Eq, Hash)]
        struct CustomB(String);
        impl fmt::Display for CustomB {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
        impl Address for CustomB {}

        let ca = ArcAddress::new(CustomA("same".into()));
        let cb = ArcAddress::new(CustomB("same".into()));
        assert_ne!(ca, cb);
        assert_ne!(hash_of(&ca), hash_of(&cb));

        let mut map: HashMap<ArcAddress, &str> = HashMap::new();
        map.insert(a1.clone(), "tcp-8080");
        map.insert(unix.clone(), "unix");
        map.insert(ca.clone(), "custom-a");

        assert_eq!(map.get(&a2), Some(&"tcp-8080"));
        assert_eq!(map.get(&a3), None);
        assert_eq!(map.get(&cb), None);
    }
}
