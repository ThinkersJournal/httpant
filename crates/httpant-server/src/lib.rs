// SPDX-License-Identifier: MIT OR Apache-2.0
//! HTTPAnt server half (design `docs/HTTPANT-DESIGN.md`, section 4): the [`Server`] builder, the [`ServerAdapter`] trait, and the
//! reference [`HyperAdapter`]. Other adapters arrive one slice at a time, each only after it passes the conformance suite.
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "actix-web")]
mod actix_adapter;
#[cfg(all(feature = "actix-web", feature = "tls"))]
mod actix_tls;
mod adapter;
#[cfg(feature = "axum")]
mod axum_adapter;
mod challenge;
mod connections;
mod drain;
mod edge;
mod events;
mod grace;
mod hosts;
mod hyper_adapter;
mod idle;
mod interim;
mod limits;
mod local;
mod panics;
#[cfg(feature = "poem")]
mod poem_adapter;
#[cfg(all(feature = "poem", feature = "tls"))]
mod poem_tls;
#[cfg(any(feature = "axum", feature = "poem", feature = "salvo"))]
mod preface_guard;
mod redirect;
#[cfg(feature = "salvo")]
mod salvo_adapter;
#[cfg(all(feature = "salvo", feature = "tls"))]
mod salvo_tls;
mod settings;
#[cfg(feature = "tls")]
mod tls;
#[cfg(feature = "tls")]
mod tls_audit;
#[cfg(all(feature = "tls", feature = "axum"))]
mod tls_listener;
#[cfg(feature = "warp")]
mod warp_adapter;
mod write_idle;

use std::sync::Arc;
use std::time::Duration;

#[cfg(feature = "actix-web")]
pub use actix_adapter::ActixAdapter;
pub use adapter::{FORCE_WAIT, RunningServer, ServeOptions, ServerAdapter};
#[cfg(feature = "axum")]
pub use axum_adapter::AxumAdapter;
pub use challenge::{CHALLENGE_PREFIX, ChallengeResponder};
pub use connections::{ConnectionGate, ConnectionPermit};
pub use edge::{BadProxy, Origin, PeerAddr, Scheme, TrustedProxies};
pub use events::{ServerEvent, ServerEvents};
pub use grace::{DEFAULT_SHUTDOWN_GRACE, Grace};
pub use httpant_core as core;
use httpant_core::http::Method;
use httpant_core::{BoxService, Error, Handler, LayerFn, Result, Router, apply_layers, layer_fn};
pub use hyper_adapter::HyperAdapter;
pub use limits::Limits;
pub use local::{LocalHandler, LocalHandlers};
#[cfg(feature = "poem")]
pub use poem_adapter::PoemAdapter;
pub use redirect::HttpsRedirect;
#[cfg(feature = "salvo")]
pub use salvo_adapter::SalvoAdapter;
pub use settings::{LimitsSettings, ServerSettings};
#[cfg(feature = "tls")]
pub use tls::{
    CertSource, CertSourceError, DEFAULT_HANDSHAKE_TIMEOUT, FixedCert, ServedCert, ServerCert,
    TlsAcceptor, TlsConnection, read_back,
};
#[cfg(feature = "tls")]
pub use tls_audit::{RefusalReason, TlsAudit, TlsEvent};
use tokio::net::ToSocketAddrs;
#[cfg(feature = "warp")]
pub use warp_adapter::WarpAdapter;

/// The ids of the adapters compiled into this build.
pub const ADAPTER_IDS: &[&str] = &[
    "hyper",
    #[cfg(feature = "axum")]
    "axum",
    #[cfg(feature = "actix-web")]
    "actix-web",
    #[cfg(feature = "poem")]
    "poem",
    #[cfg(feature = "salvo")]
    "salvo",
    #[cfg(feature = "warp")]
    "warp",
];

/// The rule "TLS is only asked of an adapter that terminates it", in one place: [`Server::serve`] and the conformance suite both use it.
/// `Err(Error::TlsNotSupported)` unless `adapter` declares [`Capabilities::tls`](httpant_core::Capabilities) `Yes`; an adapter that fails
/// it is never started with a TLS acceptor, so it can never serve cleartext when TLS was asked for.
#[cfg(feature = "tls")]
pub fn require_tls(adapter: &dyn ServerAdapter) -> Result<()> {
    if adapter.capabilities().tls == httpant_core::Support::Yes {
        Ok(())
    } else {
        Err(Error::TlsNotSupported {
            adapter: adapter.id(),
        })
    }
}

/// `Err(Error::H2cNotSupported)` unless `adapter` declares [`Capabilities::h2c`](httpant_core::Capabilities) `Yes`: cleartext HTTP/2 is never
/// asked of an adapter that cannot serve it (the adapters check nothing themselves).
pub fn require_h2c(adapter: &dyn ServerAdapter) -> Result<()> {
    if adapter.capabilities().h2c == httpant_core::Support::Yes {
        return Ok(());
    }
    Err(Error::H2cNotSupported {
        adapter: adapter.id(),
    })
}

/// `Err(Error::LocalHandlersNotSupported)` unless `adapter` declares [`Capabilities::local_handlers`](httpant_core::Capabilities) `Yes`: a handler
/// that is not `Send` is never given to an adapter that cannot run one (the adapters check nothing themselves).
pub fn require_local_handlers(adapter: &dyn ServerAdapter) -> Result<()> {
    if adapter.capabilities().local_handlers == httpant_core::Support::Yes {
        return Ok(());
    }
    Err(Error::LocalHandlersNotSupported {
        adapter: adapter.id(),
    })
}

/// Describes routes and layers once, then runs them on an adapter chosen by id (default `hyper`).
pub struct Server {
    adapter: Arc<dyn ServerAdapter>,
    router: Router,
    local: LocalHandlers,
    layers: Vec<LayerFn>,
    limits: Limits,
    grace: Option<Option<Duration>>,
    trusted_proxies: TrustedProxies,
    challenge: Option<Arc<dyn ChallengeResponder>>,
    https_redirect: Option<HttpsRedirect>,
    h2c: bool,
    events: events::Events,
    #[cfg(feature = "tls")]
    tls: Option<TlsAcceptor>,
}

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Server {
    /// A server on the default adapter, hyper.
    pub fn new() -> Self {
        Self {
            adapter: Arc::new(HyperAdapter),
            router: Router::new(),
            local: LocalHandlers::new(),
            layers: Vec::new(),
            limits: Limits::default(),
            grace: None,
            trusted_proxies: TrustedProxies::none(),
            challenge: None,
            https_redirect: None,
            h2c: false,
            events: events::Events::default(),
            #[cfg(feature = "tls")]
            tls: None,
        }
    }

    /// The id of the web library this server will run on: `"hyper"`, `"axum"`, ... Useful in a start-up log when the id comes from settings.
    pub fn adapter_id(&self) -> &'static str {
        self.adapter.id()
    }

    /// A server on the adapter with this id. An unknown id is an error that lists the ids that exist.
    pub fn with_adapter(id: &str) -> Result<Self> {
        match id {
            "hyper" => Ok(Self::new()),
            #[cfg(feature = "axum")]
            "axum" => Ok(Self::with_adapter_impl(AxumAdapter)),
            #[cfg(not(feature = "axum"))]
            "axum" => Err(Error::AdapterNotCompiledIn { id: id.to_owned() }),
            #[cfg(feature = "actix-web")]
            "actix-web" => Ok(Self::with_adapter_impl(ActixAdapter)),
            #[cfg(not(feature = "actix-web"))]
            "actix-web" => Err(Error::AdapterNotCompiledIn { id: id.to_owned() }),
            #[cfg(feature = "poem")]
            "poem" => Ok(Self::with_adapter_impl(PoemAdapter)),
            #[cfg(not(feature = "poem"))]
            "poem" => Err(Error::AdapterNotCompiledIn { id: id.to_owned() }),
            #[cfg(feature = "salvo")]
            "salvo" => Ok(Self::with_adapter_impl(SalvoAdapter)),
            #[cfg(not(feature = "salvo"))]
            "salvo" => Err(Error::AdapterNotCompiledIn { id: id.to_owned() }),
            #[cfg(feature = "warp")]
            "warp" => Ok(Self::with_adapter_impl(WarpAdapter)),
            #[cfg(not(feature = "warp"))]
            "warp" => Err(Error::AdapterNotCompiledIn { id: id.to_owned() }),
            _ => Err(Error::UnknownAdapter {
                id: id.to_owned(),
                available: ADAPTER_IDS.to_vec(),
            }),
        }
    }

    /// A server on an adapter you built yourself (also how a conformance mutant is plugged in).
    pub fn with_adapter_impl(adapter: impl ServerAdapter) -> Self {
        Self {
            adapter: Arc::new(adapter),
            router: Router::new(),
            local: LocalHandlers::new(),
            layers: Vec::new(),
            limits: Limits::default(),
            grace: None,
            trusted_proxies: TrustedProxies::none(),
            challenge: None,
            https_redirect: None,
            h2c: false,
            events: events::Events::default(),
            #[cfg(feature = "tls")]
            tls: None,
        }
    }

    /// Serve with these limits (request target, header count and size, body size) instead of the conservative defaults, see [`Limits`].
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Peers trusted to forward the client's address and scheme, see [`ServeOptions::trusted_proxies`] and [`Origin`].
    pub fn trusted_proxies(mut self, proxies: TrustedProxies) -> Self {
        self.trusted_proxies = proxies;
        self
    }

    /// Terminate TLS on the listener with certificates from a [`CertSource`], see [`TlsAcceptor`]. An adapter that cannot terminate TLS makes
    /// `serve`/`bind` fail with [`Error::TlsNotSupported`]; it never serves in clear.
    #[cfg(feature = "tls")]
    pub fn tls(mut self, acceptor: TlsAcceptor) -> Self {
        self.tls = Some(acceptor);
        self
    }

    /// Redirect cleartext requests for the listed hosts to HTTPS (`308`, any other host `421`), see [`HttpsRedirect`]. This is the port-80
    /// server: give it the [`acme_challenge`](Self::acme_challenge) responder and the challenge prefix keeps working there.
    pub fn redirect_to_https(mut self, redirect: HttpsRedirect) -> Self {
        self.https_redirect = Some(redirect);
        self
    }

    /// Accept cleartext HTTP/2 by prior knowledge (h2c) on the listener. Off by default: a cleartext listener is HTTP/1.1 on every adapter whose web
    /// library can be told so (the capability matrix names the one that cannot). An adapter that cannot serve h2c makes `serve`/`bind` fail with
    /// [`Error::H2cNotSupported`]; it never serves HTTP/1.1 where h2c was asked for. Needs the `http2` feature; see `docs/H2C-POLICY.md`.
    pub fn h2c(mut self, on: bool) -> Self {
        self.h2c = on;
        self
    }

    /// Report failures that would otherwise be silent (a failed accept, a handler panic) to `sink`, see [`ServerEvents`] and
    /// [`ServerEvent`] for what each adapter can report. The last sink given is the one used.
    pub fn on_event(mut self, sink: impl ServerEvents) -> Self {
        self.events = events::Events::new(sink);
        self
    }

    /// Answer the ACME HTTP-01 challenge prefix (`/.well-known/acme-challenge/<token>`) from `responder` before any route, on any adapter and on
    /// cleartext and TLS listeners alike, see [`ChallengeResponder`]. HTTPAnt does no ACME itself.
    pub fn acme_challenge(mut self, responder: impl ChallengeResponder) -> Self {
        self.challenge = Some(Arc::new(responder));
        self
    }

    /// How long `shutdown()` waits for requests in flight before ending them (default 30 s), see [`ServeOptions::shutdown_grace`].
    pub fn shutdown_grace(mut self, period: Duration) -> Self {
        self.grace = Some(Some(period));
        self
    }

    /// Wait for requests in flight for ever (see [`ServeOptions::no_shutdown_grace`]).
    pub fn no_shutdown_grace(mut self) -> Self {
        self.grace = Some(None);
        self
    }

    /// Apply settings read from a file, the environment or a command line, see [`ServerSettings`]. A field that is absent leaves what the
    /// builder already has; an adapter id that is unknown or not compiled in is an error (it never falls back to another library). The
    /// address in the settings is not bound here: pass it to `bind`.
    pub fn apply(mut self, settings: &ServerSettings) -> Result<Self> {
        if let Some(id) = &settings.adapter {
            self.adapter = Self::with_adapter(id)?.adapter;
        }
        self.limits = settings.limits.over(self.limits);
        if let Some(on) = settings.h2c {
            self.h2c = on;
        }
        if let Some(secs) = settings.shutdown_grace_secs {
            self.grace = Some(Some(Duration::from_secs(secs)));
        }
        Ok(self)
    }

    /// Add a route for any method.
    pub fn route<M>(mut self, method: Method, path: &str, handler: impl Handler<M>) -> Self {
        self.router = self.router.route(method, path, handler);
        self
    }

    /// Add a route whose handler is not `Send`: `factory` runs once on every worker thread and returns an async function (see
    /// [`LocalHandler`]: nothing, the [`Request`](httpant_core::Request) or up to four extractors such as `Path`, `Query` and `Json`) whose future may hold `Rc`, `RefCell` and the like, and whose state is the worker's own. Only an adapter
    /// that declares [`Capabilities::local_handlers`](httpant_core::Capabilities) (actix-web) runs it; any other makes `serve`/`bind` fail with
    /// [`Error::LocalHandlersNotSupported`], and it never runs the handler somewhere else. A local route is routed like any other (one `404`, one
    /// `405` with `Allow`) and is inside every limit, the shutdown grace, the ACME prefix, the [`Origin`] and the HTTPS redirect.
    pub fn local_route<H, M>(
        mut self,
        method: Method,
        path: &str,
        factory: impl Fn() -> H + Send + Sync + 'static,
    ) -> Self
    where
        H: LocalHandler<M>,
    {
        self.router = self.local.route(self.router, method, path, factory);
        self
    }

    /// Give every route a value it can take as [`State<T>`](httpant_core::State), see [`Router::state`].
    pub fn state<T: Clone + Send + Sync + 'static>(mut self, value: T) -> Self {
        self.router = self.router.state(value);
        self
    }

    /// `GET`.
    pub fn get<M>(self, path: &str, handler: impl Handler<M>) -> Self {
        self.route(Method::GET, path, handler)
    }

    /// `POST`.
    pub fn post<M>(self, path: &str, handler: impl Handler<M>) -> Self {
        self.route(Method::POST, path, handler)
    }

    /// `PUT`.
    pub fn put<M>(self, path: &str, handler: impl Handler<M>) -> Self {
        self.route(Method::PUT, path, handler)
    }

    /// `PATCH`.
    pub fn patch<M>(self, path: &str, handler: impl Handler<M>) -> Self {
        self.route(Method::PATCH, path, handler)
    }

    /// `DELETE`.
    pub fn delete<M>(self, path: &str, handler: impl Handler<M>) -> Self {
        self.route(Method::DELETE, path, handler)
    }

    /// Wrap the whole router in a Tower layer, including routes added after this call and the `404` / `405` answers; the last layer added sees
    /// the request first. The layer's service may answer with any body of bytes, so the `tower-http` timeout, trace, CORS and compression
    /// layers apply as they are. A [`TimeoutLayer`](https://docs.rs/tower-http/latest/tower_http/timeout/) is how a handler's time is bounded.
    pub fn layer<L>(mut self, layer: L) -> Self
    where
        L: tower::Layer<BoxService> + Send + 'static,
        L::Service: tower::Service<httpant_core::Request, Error = std::convert::Infallible>
            + Clone
            + Send
            + 'static,
        <L::Service as tower::Service<httpant_core::Request>>::Response: httpant_core::IntoResponse,
        <L::Service as tower::Service<httpant_core::Request>>::Future: Send + 'static,
    {
        self.layers.push(layer_fn(layer));
        self
    }

    /// The routes and layers as the one service the adapter runs.
    pub fn into_service(self) -> BoxService {
        apply_layers(self.router.into_service(), self.layers)
    }

    /// Bind `addr` (port 0 picks a free port) and start serving.
    pub async fn bind(self, addr: impl ToSocketAddrs) -> Result<RunningServer> {
        let listener = tokio::net::TcpListener::bind(addr).await?.into_std()?;
        self.serve(listener).await
    }

    /// Serve on a socket that is already bound.
    pub async fn serve(self, listener: std::net::TcpListener) -> Result<RunningServer> {
        let adapter = Arc::clone(&self.adapter);
        let (limits, grace, proxies) = (self.limits, self.grace, self.trusted_proxies.clone());
        if self.h2c {
            require_h2c(&*adapter)?;
        }
        if !self.local.is_empty() {
            require_local_handlers(&*adapter)?;
        }
        let opts = ServeOptions::new(listener)
            .local_handlers(self.local.clone())
            .limits(limits)
            .trusted_proxies(proxies)
            .h2c(self.h2c);
        let mut opts = opts;
        opts.events = self.events.clone();
        let opts = match self.challenge.clone() {
            Some(responder) => opts.acme_challenge(responder),
            None => opts,
        };
        let opts = match self.https_redirect.clone() {
            Some(redirect) => opts.redirect_to_https(redirect),
            None => opts,
        };
        #[cfg(feature = "tls")]
        let opts = match self.tls.clone() {
            None => opts,
            Some(acceptor) => {
                require_tls(&*adapter)?;
                opts.tls(acceptor)
            }
        };
        let opts = match grace {
            None => opts,
            Some(Some(period)) => opts.shutdown_grace(period),
            Some(None) => opts.no_shutdown_grace(),
        };
        adapter.serve(self.into_service(), opts).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use httpant_core::BoxFuture;

    #[test]
    fn a_server_says_which_adapter_it_runs_on() {
        assert_eq!(Server::new().adapter_id(), "hyper");
    }

    #[test]
    fn an_unknown_adapter_id_lists_the_ids_that_exist() {
        let err = Server::with_adapter("rocket")
            .err()
            .expect("rocket is not an adapter yet");
        assert_eq!(
            err.to_string(),
            format!("unknown adapter `rocket`: use one of {ADAPTER_IDS:?}")
        );
        assert!(Server::with_adapter("hyper").is_ok());
    }

    #[cfg(feature = "axum")]
    #[test]
    fn axum_is_chosen_by_id_when_compiled_in() {
        assert!(Server::with_adapter("axum").is_ok());
        assert!(ADAPTER_IDS.contains(&"axum"));
    }

    #[cfg(not(feature = "axum"))]
    #[test]
    fn axum_without_its_feature_says_which_feature_to_enable() {
        let err = Server::with_adapter("axum")
            .err()
            .expect("axum is not compiled in");
        assert_eq!(
            err.to_string(),
            "adapter `axum` is not compiled in: enable the `axum` feature"
        );
    }

    /// An adapter that only declares things; it is never started.
    struct Declares {
        h2c: httpant_core::Support,
        local_handlers: httpant_core::Support,
    }

    impl ServerAdapter for Declares {
        fn id(&self) -> &'static str {
            "declares"
        }

        fn capabilities(&self) -> httpant_core::Capabilities {
            let mut c = httpant_core::Capabilities::default();
            c.h2c = self.h2c;
            c.local_handlers = self.local_handlers;
            c
        }

        fn serve(
            &self,
            _svc: BoxService,
            _opts: ServeOptions,
        ) -> BoxFuture<'_, Result<RunningServer>> {
            Box::pin(async { unreachable!("this adapter is never started") })
        }
    }

    #[test]
    fn h2c_is_asked_only_of_an_adapter_that_declares_it() {
        use httpant_core::Support::{No, Yes};
        assert!(
            require_h2c(&Declares {
                h2c: Yes,
                local_handlers: No
            })
            .is_ok()
        );
        let err = require_h2c(&Declares {
            h2c: No,
            local_handlers: Yes,
        })
        .expect_err("h2c is not declared");
        assert!(
            matches!(
                err,
                Error::H2cNotSupported {
                    adapter: "declares"
                }
            ),
            "{err}"
        );
    }

    #[test]
    fn local_handlers_are_given_only_to_an_adapter_that_declares_them() {
        use httpant_core::Support::{No, Yes};
        assert!(
            require_local_handlers(&Declares {
                h2c: No,
                local_handlers: Yes
            })
            .is_ok()
        );
        let err = require_local_handlers(&Declares {
            h2c: Yes,
            local_handlers: No,
        })
        .expect_err("local handlers are not declared");
        assert!(
            matches!(
                err,
                Error::LocalHandlersNotSupported {
                    adapter: "declares"
                }
            ),
            "{err}"
        );
    }

    #[test]
    fn every_listed_adapter_id_is_known_to_with_adapter() {
        for id in ADAPTER_IDS {
            match Server::with_adapter(id) {
                Ok(server) => assert_eq!(server.adapter_id(), *id),
                Err(Error::AdapterNotCompiledIn { id: named }) => assert_eq!(named, *id),
                Err(other) => panic!("`{id}` is listed but with_adapter said: {other}"),
            }
        }
    }

    #[test]
    fn an_adapter_you_built_yourself_is_the_one_the_server_runs_on() {
        let server = Server::with_adapter_impl(Declares {
            h2c: httpant_core::Support::Unknown,
            local_handlers: httpant_core::Support::Unknown,
        });
        assert_eq!(server.adapter_id(), "declares");
        assert_ne!(server.adapter_id(), Server::new().adapter_id());
    }

    #[test]
    fn the_shutdown_grace_is_kept_as_given() {
        assert_eq!(Server::new().grace, None);
        let secs = Duration::from_secs(7);
        assert_eq!(Server::new().shutdown_grace(secs).grace, Some(Some(secs)));
        assert_eq!(Server::new().no_shutdown_grace().grace, Some(None));
        assert_eq!(
            Server::new().shutdown_grace(secs).no_shutdown_grace().grace,
            Some(None)
        );
    }

    #[test]
    fn a_local_route_is_recorded() {
        let server = Server::new();
        assert!(server.local.is_empty());
        let server = server.local_route(Method::GET, "/here", || || async { "here" });
        assert_eq!(server.local.len(), 1);
    }

    #[cfg(not(feature = "actix-web"))]
    #[test]
    fn actix_web_without_its_feature_says_which_feature_to_enable() {
        let err = Server::with_adapter("actix-web")
            .err()
            .expect("actix-web is not compiled in");
        assert_eq!(
            err.to_string(),
            "adapter `actix-web` is not compiled in: enable the `actix-web` feature"
        );
    }

    #[cfg(not(feature = "poem"))]
    #[test]
    fn poem_without_its_feature_says_which_feature_to_enable() {
        let err = Server::with_adapter("poem")
            .err()
            .expect("poem is not compiled in");
        assert_eq!(
            err.to_string(),
            "adapter `poem` is not compiled in: enable the `poem` feature"
        );
    }

    #[cfg(not(feature = "salvo"))]
    #[test]
    fn salvo_without_its_feature_says_which_feature_to_enable() {
        let err = Server::with_adapter("salvo")
            .err()
            .expect("salvo is not compiled in");
        assert_eq!(
            err.to_string(),
            "adapter `salvo` is not compiled in: enable the `salvo` feature"
        );
    }

    #[cfg(not(feature = "warp"))]
    #[test]
    fn warp_without_its_feature_says_which_feature_to_enable() {
        let err = Server::with_adapter("warp")
            .err()
            .expect("warp is not compiled in");
        assert_eq!(
            err.to_string(),
            "adapter `warp` is not compiled in: enable the `warp` feature"
        );
    }

    #[test]
    fn the_hyper_adapter_declares_what_it_does_not_do() {
        let c = HyperAdapter.capabilities();
        assert_eq!(c.local_handlers, httpant_core::Support::No);
        assert_eq!(c.graceful_shutdown, httpant_core::Support::Yes);
    }
}
