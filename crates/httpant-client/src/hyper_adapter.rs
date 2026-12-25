// SPDX-License-Identifier: MIT OR Apache-2.0
use std::error::Error as StdError;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body::{Body as HttpBody, Frame};
use httpant_core::{
    Body, BoxError, BoxFuture, ClientCapabilities, Error, Request, Response, Result, Support,
};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use crate::ClientAdapter;
use crate::guard::{GuardConnector, GuardResolver, PrivateAddress};
#[cfg(feature = "https")]
use crate::proxy::Routed;
use crate::proxy::{self, ProxyError};
use crate::resolve::{AnyResolver, ResolverHandle};

/// Connect before this, unless the builder says otherwise.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A response head must arrive within this, unless the builder or the request says otherwise.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// A response body may go quiet for this long between chunks, unless the builder says otherwise.
pub const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(30);

/// The TCP connector with the private-address guard wrapped around it twice (the lookup and the connection). With the guard off both are
/// pass-throughs, so there is one path, not a guarded one and an unguarded one.
type Guarded = GuardConnector<HttpConnector<GuardResolver<AnyResolver>>>;
#[cfg(feature = "https")]
type Connector = hyper_rustls::HttpsConnector<Routed<Guarded>>;
#[cfg(not(feature = "https"))]
type Connector = Guarded;

/// Which certificate authorities an `https://` connection trusts, besides any added with `add_root_pem`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum RootStore {
    /// Mozilla's set, compiled in: the same trust on every machine. The default.
    #[default]
    Bundled,
    /// Only the platform's own store (Windows, macOS, or the system bundle on Linux), so a corporate or school root is trusted. An unreadable or
    /// empty store is an error from `build`, never "trust nothing" or a quiet fall back to the bundled set.
    Os,
    /// The bundled set and the platform's store together.
    Both,
}

/// What the builder hands the adapter.
#[derive(Clone, Debug)]
pub(crate) struct Settings {
    /// Whose roots to trust.
    pub(crate) root_store: RootStore,
    pub(crate) connect_timeout: Duration,
    pub(crate) read_timeout: Duration,
    /// Refuse to connect to loopback, private, link-local and other non-public addresses.
    pub(crate) refuse_private: bool,
    /// PEM text of extra trusted roots, checked when the adapter is built.
    pub(crate) extra_roots_pem: Vec<Vec<u8>>,
    /// An explicit proxy for https (CONNECT), read when the adapter is built.
    pub(crate) proxy: Option<String>,
    /// The caller chose to have the guard judge the proxy when both are set.
    pub(crate) guard_judges_proxy: bool,
    /// A name lookup of the caller's own, under the same guard as the system's.
    pub(crate) resolver: Option<ResolverHandle>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            root_store: RootStore::Bundled,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            read_timeout: DEFAULT_READ_TIMEOUT,
            refuse_private: false,
            extra_roots_pem: Vec::new(),
            proxy: None,
            guard_judges_proxy: false,
            resolver: None,
        }
    }
}

/// The reference client adapter: hyper-util's pooled client over HTTP/1.1. `http://` always; `https://` with the `https` feature (rustls,
/// the bundled Mozilla roots, TLS 1.2 and 1.3, the certificate and the host name verified).
#[derive(Clone)]
pub struct HyperClientAdapter {
    client: Client<Connector, Body>,
    connect_timeout: Duration,
    read_timeout: Duration,
}

impl HyperClientAdapter {
    /// A client with hyper-util's default connection pool and the default timeouts.
    pub fn new() -> Self {
        Self::from_settings(&Settings::default())
            .expect("the default settings have no root certificates to reject")
    }

    pub(crate) fn from_settings(settings: &Settings) -> Result<Self> {
        let mut http = HttpConnector::new_with_resolver(GuardResolver::new(
            AnyResolver::new(settings.resolver.as_ref().map(|r| &r.0)),
            settings.refuse_private,
        ));
        http.set_connect_timeout(Some(settings.connect_timeout));
        // The TLS wrapper decides the scheme, so the TCP connector must not insist on http.
        #[cfg(feature = "https")]
        http.enforce_http(false);
        let guarded = GuardConnector::new(http, settings.refuse_private);
        let proxy = match &settings.proxy {
            None => None,
            Some(url) => {
                if settings.refuse_private && !settings.guard_judges_proxy {
                    return Err(Error::Proxy(
                        "refuse_private_addresses with a proxy would judge the proxy's address, not the target's (the proxy looks the target up); call guard_judges_proxy(true) to say that is what you mean, or drop one of the two".to_owned(),
                    ));
                }
                Some(proxy::parse(url).map_err(|e| Error::Proxy(e.message))?)
            }
        };
        #[cfg(feature = "https")]
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_tls_config(tls::client_config(
                settings.root_store,
                &settings.extra_roots_pem,
            )?)
            .https_or_http()
            .enable_http1()
            .wrap_connector(Routed::new(guarded, proxy));
        #[cfg(not(feature = "https"))]
        let connector = {
            if !settings.extra_roots_pem.is_empty() {
                return Err(Error::Tls(
                    "add_root_pem needs https: enable the `https` feature".to_owned(),
                ));
            }
            if settings.root_store != RootStore::Bundled {
                return Err(Error::Tls(
                    "root_store needs https: enable the `https` feature".to_owned(),
                ));
            }
            if proxy.is_some() {
                return Err(Error::Proxy(
                    "a proxy needs https: enable the `https` feature".to_owned(),
                ));
            }
            guarded
        };
        Ok(Self {
            client: Client::builder(TokioExecutor::new()).build(connector),
            connect_timeout: settings.connect_timeout,
            read_timeout: settings.read_timeout,
        })
    }

    /// What went wrong, said so that it ends with what to do. Never includes the URL, and so never a query string.
    fn map_error(&self, e: hyper_util::client::legacy::Error) -> Error {
        self.classify(&e)
    }

    /// Looks down the whole chain of `e`: a timed-out connect, or a TLS error (which `io::Error` hides one level further down than `source`).
    pub(crate) fn classify(&self, e: &(dyn StdError + 'static)) -> Error {
        let mut cur: Option<&(dyn StdError + 'static)> = Some(e);
        // The first proxy failure seen; anything more specific below it (a private address, TLS) still wins.
        let mut proxy_failure: Option<String> = None;
        while let Some(err) = cur {
            let mut node = err;
            loop {
                if let Some(PrivateAddress(address)) = node.downcast_ref::<PrivateAddress>() {
                    return Error::PrivateAddress { address: *address };
                }
                if let Some(p) = node.downcast_ref::<ProxyError>() {
                    proxy_failure.get_or_insert_with(|| p.message.clone());
                }
                if let Some(tls) = tls::describe(node) {
                    return Error::TlsHandshake(tls);
                }
                let Some(io) = node.downcast_ref::<std::io::Error>() else {
                    break;
                };
                if io.kind() == std::io::ErrorKind::TimedOut {
                    return Error::ConnectTimeout(self.connect_timeout);
                }
                match io.get_ref() {
                    Some(inner) => node = inner,
                    None => break,
                }
            }
            cur = err.source();
        }
        if let Some(message) = proxy_failure {
            return Error::Proxy(message);
        }
        Error::Request(Box::new(Chain(chain(e))))
    }
}

impl Default for HyperClientAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientAdapter for HyperClientAdapter {
    fn id(&self) -> &'static str {
        "hyper"
    }

    fn capabilities(&self) -> ClientCapabilities {
        let mut c = ClientCapabilities::default();
        // Measured by the client conformance cases 5-8 and the redirect probe (`declared_client_capabilities_match_the_measured_ones`).
        c.streaming_request_bodies = Support::Yes;
        c.streaming_response_bodies = Support::Yes;
        c.connection_reuse = Support::Yes;
        c.follows_redirects = Support::No;
        c.tls = if cfg!(feature = "https") {
            Support::Yes
        } else {
            Support::No
        };
        c
    }

    fn send(&self, req: Request) -> BoxFuture<'_, Result<Response>> {
        Box::pin(async move {
            match req.uri().scheme_str() {
                Some("http") => {}
                Some("https") => {
                    if !cfg!(feature = "https") {
                        return Err(Error::SchemeNotCompiledIn {
                            scheme: "https".to_owned(),
                            feature: "https",
                        });
                    }
                }
                Some(other) => {
                    return Err(Error::UnsupportedScheme {
                        scheme: other.to_owned(),
                        adapter: "hyper",
                    });
                }
                None => {
                    return Err(Error::InvalidUrl {
                        url: crate::redact_url(&req.uri().to_string()),
                        reason: "no scheme",
                    });
                }
            }
            let res = self
                .client
                .request(req)
                .await
                .map_err(|e| self.map_error(e))?;
            Ok(res.map(|body| Body::new(IdleBody::new(Body::new(body), self.read_timeout))))
        })
    }
}

/// The text of an error and of everything under it.
fn chain(e: &(dyn StdError + 'static)) -> String {
    let mut out = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        out.push_str(": ");
        out.push_str(&c.to_string());
        cur = c.source();
    }
    out
}

#[derive(Debug)]
struct Chain(String);

impl std::fmt::Display for Chain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl StdError for Chain {}

/// The error a response body reports when it was quiet for longer than the read timeout.
#[derive(Debug)]
pub(crate) struct IdleTimeout(pub(crate) Duration);

impl std::fmt::Display for IdleTimeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the response went quiet for {:?}: raise the read timeout or check the peer",
            self.0
        )
    }
}

impl StdError for IdleTimeout {}

/// A body that fails with [`IdleTimeout`] if no frame arrives for `limit`.
struct IdleBody {
    inner: Body,
    limit: Duration,
    sleep: Pin<Box<tokio::time::Sleep>>,
}

impl IdleBody {
    fn new(inner: Body, limit: Duration) -> Self {
        Self {
            inner,
            limit,
            sleep: Box::pin(tokio::time::sleep(limit)),
        }
    }
}

impl HttpBody for IdleBody {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, BoxError>>> {
        let this = &mut *self;
        match Pin::new(&mut this.inner).poll_frame(cx) {
            Poll::Ready(item) => {
                this.sleep
                    .as_mut()
                    .reset(tokio::time::Instant::now() + this.limit);
                Poll::Ready(item)
            }
            Poll::Pending => match this.sleep.as_mut().poll(cx) {
                Poll::Ready(()) => Poll::Ready(Some(Err(Box::new(IdleTimeout(this.limit))))),
                Poll::Pending => Poll::Pending,
            },
        }
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.inner.size_hint()
    }
}

#[cfg(feature = "https")]
mod tls {
    use std::sync::Arc;

    use httpant_core::{Error, Result};
    use rustls::RootCertStore;
    use rustls::pki_types::CertificateDer;
    use rustls::pki_types::pem::PemObject;

    /// TLS 1.2 and 1.3, the application's installed rustls provider or else aws-lc-rs (as the server), the bundled Mozilla roots plus any PEM roots the caller added. A PEM that holds no
    /// certificate is an error: the client never ends up trusting less than was asked, nor more.
    pub(super) fn client_config(
        store: super::RootStore,
        extra_roots_pem: &[Vec<u8>],
    ) -> Result<rustls::ClientConfig> {
        let roots = root_store(store, extra_roots_pem)?;
        let provider = rustls::crypto::CryptoProvider::get_default()
            .cloned()
            .unwrap_or_else(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()));
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| Error::Tls(format!("client protocol versions: {e}")))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(config)
    }

    /// The roots a connection trusts: the bundled Mozilla set and/or the platform's, plus the PEM roots the caller added.
    pub(super) fn root_store(
        store: super::RootStore,
        extra_roots_pem: &[Vec<u8>],
    ) -> Result<RootCertStore> {
        use super::RootStore;
        let mut roots = RootCertStore::empty();
        if store != RootStore::Os {
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        }
        if store != RootStore::Bundled {
            // Load failures of single entries are tolerated (a platform store can hold a certificate rustls cannot parse); no usable root at all is not.
            let native = rustls_native_certs::load_native_certs();
            let (added, _ignored) = roots.add_parsable_certificates(native.certs);
            if added == 0 {
                return Err(Error::Tls(
                    "the operating system's certificate store gave no usable root certificate: use RootStore::Bundled, or add_root_pem for your CA"
                        .to_owned(),
                ));
            }
        }
        for pem in extra_roots_pem {
            let mut found = 0usize;
            for cert in CertificateDer::pem_slice_iter(pem) {
                let cert = cert.map_err(|e| Error::Tls(format!("root certificate PEM: {e}")))?;
                roots
                    .add(cert)
                    .map_err(|e| Error::Tls(format!("root certificate: {e}")))?;
                found += 1;
            }
            if found == 0 {
                return Err(Error::Tls(
                    "the PEM given to add_root_pem holds no certificate: pass the CA certificate, not its key".to_owned(),
                ));
            }
        }
        Ok(roots)
    }

    /// The text of `e` if it is a rustls error.
    pub(super) fn describe(e: &(dyn std::error::Error + 'static)) -> Option<String> {
        e.downcast_ref::<rustls::Error>().map(|e| e.to_string())
    }
}

#[cfg(not(feature = "https"))]
mod tls {
    pub(super) fn describe(_: &(dyn std::error::Error + 'static)) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_adapter_says_its_id_and_what_it_can_do() {
        let a = HyperClientAdapter::new();
        assert_eq!(a.id(), "hyper");
        let c = a.capabilities();
        assert_eq!(c.streaming_request_bodies, Support::Yes);
        assert_eq!(c.streaming_response_bodies, Support::Yes);
        assert_eq!(c.connection_reuse, Support::Yes);
        assert_eq!(c.follows_redirects, Support::No);
        let tls = if cfg!(feature = "https") {
            Support::Yes
        } else {
            Support::No
        };
        assert_eq!(c.tls, tls);
    }

    #[cfg(feature = "https")]
    #[test]
    fn a_proxy_with_the_private_guard_needs_the_caller_to_say_what_the_guard_judges() {
        let with = |refuse_private: bool, guard_judges_proxy: bool| {
            HyperClientAdapter::from_settings(&Settings {
                refuse_private,
                guard_judges_proxy,
                proxy: Some("http://127.0.0.1:3128".to_owned()),
                ..Settings::default()
            })
        };
        assert!(with(false, false).is_ok(), "no guard, no conflict");
        assert!(matches!(with(true, false), Err(Error::Proxy(_))));
        assert!(with(true, true).is_ok(), "the caller said what they mean");
        assert!(with(false, true).is_ok());
    }

    #[cfg(feature = "https")]
    #[tokio::test]
    async fn an_https_url_is_tried_when_https_is_compiled_in() {
        let req = httpant_core::http::Request::builder()
            .uri("https://127.0.0.1:1/")
            .body(Body::empty())
            .expect("request");
        let err = HyperClientAdapter::new().send(req).await.unwrap_err();
        assert!(
            !matches!(err, Error::SchemeNotCompiledIn { .. }),
            "https is compiled in, so the failure is the connection: {err}"
        );
    }

    #[test]
    fn an_error_chain_is_written_outer_first_with_colons() {
        #[derive(Debug)]
        struct Outer(std::io::Error);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("outer")
            }
        }
        impl StdError for Outer {
            fn source(&self) -> Option<&(dyn StdError + 'static)> {
                Some(&self.0)
            }
        }
        let e = Outer(std::io::Error::other("inner"));
        assert_eq!(chain(&e), "outer: inner");
        assert_eq!(Chain("text".to_owned()).to_string(), "text");
    }

    #[test]
    fn the_idle_timeout_says_how_long_and_what_to_do() {
        let shown = IdleTimeout(Duration::from_secs(3)).to_string();
        assert!(shown.contains("3s"), "{shown}");
        assert!(shown.contains("raise the read timeout"), "{shown}");
    }

    /// A body that gives one frame, then waits for ever, and reports what it is told to about its end and size.
    struct OneThenQuiet {
        sent: bool,
        end: bool,
        exact: u64,
    }

    impl HttpBody for OneThenQuiet {
        type Data = Bytes;
        type Error = BoxError;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Option<std::result::Result<Frame<Bytes>, BoxError>>> {
            if self.sent {
                return Poll::Pending;
            }
            self.sent = true;
            Poll::Ready(Some(Ok(Frame::data(Bytes::from_static(b"x")))))
        }

        fn is_end_stream(&self) -> bool {
            self.end
        }

        fn size_hint(&self) -> http_body::SizeHint {
            http_body::SizeHint::with_exact(self.exact)
        }
    }

    fn idle(end: bool, exact: u64, limit: Duration) -> IdleBody {
        IdleBody::new(
            Body::new(OneThenQuiet {
                sent: false,
                end,
                exact,
            }),
            limit,
        )
    }

    #[tokio::test]
    async fn the_quiet_clock_restarts_with_each_frame() {
        let mut body = idle(false, 1, Duration::from_millis(400));
        // Let most of the limit pass before the first frame is taken: the clock must restart at the frame, not run on.
        tokio::time::sleep(Duration::from_millis(250)).await;
        let first = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await;
        assert!(first.expect("a frame").is_ok());
        // 150 ms after the frame is well inside the new limit (400 ms) and past the old one (400 ms from the start): still quiet, not failed.
        let waited = tokio::time::timeout(
            Duration::from_millis(150),
            std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)),
        )
        .await;
        assert!(waited.is_err(), "no error before the new limit");
        let err = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx))
            .await
            .expect("an item")
            .unwrap_err();
        assert!(err.to_string().contains("went quiet"), "{err}");
    }

    #[tokio::test]
    async fn the_idle_wrapper_reports_the_end_and_size_of_the_body_under_it() {
        let ended = idle(true, 7, Duration::from_secs(1));
        let open = idle(false, 7, Duration::from_secs(1));
        assert!(ended.is_end_stream());
        assert!(!open.is_end_stream());
        assert_eq!(open.size_hint().exact(), Some(7));
    }

    #[cfg(not(feature = "https"))]
    #[test]
    fn without_https_what_needs_it_is_refused_by_name() {
        let refused = |settings: Settings| match HyperClientAdapter::from_settings(&settings) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("built without the https feature"),
        };
        let pem = refused(Settings {
            extra_roots_pem: vec![b"x".to_vec()],
            ..Settings::default()
        });
        assert!(pem.contains("add_root_pem needs https"), "{pem}");
        let store = refused(Settings {
            root_store: RootStore::Os,
            ..Settings::default()
        });
        assert!(store.contains("root_store needs https"), "{store}");
        let proxy = refused(Settings {
            proxy: Some("http://127.0.0.1:3128".to_owned()),
            ..Settings::default()
        });
        assert!(proxy.contains("a proxy needs https"), "{proxy}");
        assert!(HyperClientAdapter::from_settings(&Settings::default()).is_ok());
        assert_eq!(tls::describe(&std::io::Error::other("x")), None);
    }

    #[cfg(feature = "https")]
    mod https {
        use super::super::tls;
        use super::*;

        /// A throwaway self-signed CA certificate (its key was not kept); a root is added without its dates being checked.
        fn pem() -> Vec<u8> {
            "-----BEGIN CERTIFICATE-----\nMIIBjjCCATWgAwIBAgIUOPlUmOYwIg7824oVPvVNyHVV60EwCgYIKoZIzj0EAwIw\nHDEaMBgGA1UEAwwRaHR0cGFudCB0ZXN0IHJvb3QwIBcNMjYxMjE5MTk1NDM4WhgP\nMjEyNjExMjUxOTU0MzhaMBwxGjAYBgNVBAMMEWh0dHBhbnQgdGVzdCByb290MFkw\nEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEo4Spo8xljG7WgFze7WqgZKBTBEswCXMp\nwiFvmYArwqZbqIOonsYekf7Vr+yalxMrFGRUkOXM5p6M9p1RbSy/qaNTMFEwHQYD\nVR0OBBYEFL29tg32+P7ekTF2OUj4xnVKw7JNMB8GA1UdIwQYMBaAFL29tg32+P7e\nkTF2OUj4xnVKw7JNMA8GA1UdEwEB/wQFMAMBAf8wCgYIKoZIzj0EAwIDRwAwRAIg\ncoI0MolrXienoWUYSzusU4RoQeL5Ir7anH/k5a79bV8CIF6Aa0NYj7285ARuqI4u\nAhSby/Wjfp+YkoseiI0RODoG\n-----END CERTIFICATE-----\n"
                .as_bytes()
                .to_vec()
        }

        #[test]
        fn an_added_root_is_accepted_and_one_without_a_certificate_is_not() {
            assert!(tls::client_config(RootStore::Bundled, &[pem()]).is_ok());
            let err = tls::client_config(RootStore::Bundled, &[b"not a certificate".to_vec()])
                .unwrap_err();
            assert!(err.to_string().contains("holds no certificate"), "{err}");
            let broken = b"-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n".to_vec();
            assert!(tls::client_config(RootStore::Bundled, &[broken]).is_err());
        }

        #[test]
        fn the_platform_store_is_read_for_os_and_both() {
            let usable = !rustls_native_certs::load_native_certs().certs.is_empty();
            for store in [RootStore::Os, RootStore::Both] {
                assert_eq!(tls::client_config(store, &[]).is_ok(), usable, "{store:?}");
            }
        }

        /// README: "the bundled Mozilla roots (or, opt-in, the operating system's store)". The default store holds exactly webpki-roots' set, the
        /// OS-only store holds none of it (exactly what the platform gave), and both together hold at least the bundled set.
        #[test]
        fn the_default_roots_are_the_bundled_mozilla_set_and_the_os_store_is_opt_in() {
            let bundled_len = webpki_roots::TLS_SERVER_ROOTS.len();
            assert!(
                bundled_len > 100,
                "the dependency's own list is not empty: {bundled_len}"
            );
            let default = tls::root_store(RootStore::default(), &[]).unwrap();
            assert_eq!(RootStore::default(), RootStore::Bundled);
            assert_eq!(
                default.len(),
                bundled_len,
                "the default is not the bundled set"
            );
            let mut native = rustls::RootCertStore::empty();
            let _ =
                native.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            if !native.is_empty() {
                let os = tls::root_store(RootStore::Os, &[]).unwrap();
                assert_eq!(
                    os.len(),
                    native.len(),
                    "Os holds more or less than the platform gave"
                );
                let both = tls::root_store(RootStore::Both, &[]).unwrap();
                assert!(
                    both.len() >= bundled_len.max(native.len()),
                    "Both holds less than either"
                );
            }
        }

        #[test]
        fn only_a_rustls_error_is_described() {
            let e = rustls::Error::HandshakeNotComplete;
            assert_eq!(tls::describe(&e), Some(e.to_string()));
            assert!(!e.to_string().is_empty());
            assert_eq!(tls::describe(&std::io::Error::other("x")), None);
        }
    }
}
