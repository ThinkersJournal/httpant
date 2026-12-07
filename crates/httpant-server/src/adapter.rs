// SPDX-License-Identifier: MIT OR Apache-2.0
use std::net::SocketAddr;
use std::time::Duration;

use httpant_core::{BoxFuture, BoxService, Capabilities, Error, Result};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use std::sync::Arc;

use crate::{ChallengeResponder, DEFAULT_SHUTDOWN_GRACE, Grace, Limits, TrustedProxies};

/// What an adapter is given to serve on.
#[derive(Debug)]
#[non_exhaustive]
pub struct ServeOptions {
    /// An already-bound listening socket, so a supervisor (systemd, WebHostAnt) can hand one over. Binding to port 0 and reading the real
    /// address back from [`RunningServer::addr`] is part of the contract.
    pub listener: std::net::TcpListener,
    /// What the server accepts before a handler runs.
    pub limits: Limits,
    /// Peers trusted to say who the client is (default: none), see [`Origin`](crate::Origin).
    pub trusted_proxies: TrustedProxies,
    /// Answers the ACME HTTP-01 challenge prefix before any route, see [`ChallengeResponder`] (default: none, the prefix is the application's).
    pub challenge: Option<Arc<dyn ChallengeResponder>>,
    /// Redirect cleartext requests for the listed hosts to HTTPS, see [`HttpsRedirect`](crate::HttpsRedirect) (default: none).
    pub https_redirect: Option<crate::HttpsRedirect>,
    /// Serve cleartext HTTP/2 by prior knowledge (h2c) on `listener`; off by default, see [`ServeOptions::h2c`]. Ignored on a TLS listener, where
    /// HTTP/2 is chosen by ALPN.
    pub h2c: bool,
    /// The routes whose handlers are not `Send`; an adapter that runs them installs them on each worker thread, see [`LocalHandlers`](crate::LocalHandlers).
    pub local_handlers: crate::LocalHandlers,
    pass_interim: bool,
    pass_panics: bool,
    pub(crate) events: crate::events::Events,
    /// Terminate TLS on `listener` with this acceptor (feature `tls`). Adapters whose [`Capabilities::tls`] is not `Yes` are refused before they start.
    #[cfg(feature = "tls")]
    pub tls: Option<crate::TlsAcceptor>,
    grace: Grace,
}

impl ServeOptions {
    /// Serve on this socket.
    pub fn new(listener: std::net::TcpListener) -> Self {
        Self {
            listener,
            limits: Limits::default(),
            trusted_proxies: TrustedProxies::none(),
            challenge: None,
            https_redirect: None,
            h2c: false,
            local_handlers: crate::LocalHandlers::new(),
            pass_interim: false,
            pass_panics: false,
            events: crate::events::Events::default(),
            #[cfg(feature = "tls")]
            tls: None,
            grace: Grace::new(Some(DEFAULT_SHUTDOWN_GRACE)),
        }
    }

    /// Accept the HTTP/2 prior-knowledge preface on a cleartext listener (h2c). Off by default on every adapter that can refuse it, so one program
    /// behaves the same whichever library it runs on; an adapter that cannot serve h2c returns [`Error::H2cNotSupported`] at start (see
    /// [`Capabilities::h2c`](httpant_core::Capabilities)). Needs the `http2` feature.
    pub fn h2c(mut self, on: bool) -> Self {
        self.h2c = on;
        self
    }

    /// The routes whose handlers are not `Send`, see [`LocalHandlers`](crate::LocalHandlers). Only an adapter whose
    /// [`Capabilities::local_handlers`](httpant_core::Capabilities) is `Yes` may be given any (`Server` checks, with [`require_local_handlers`](crate::require_local_handlers)).
    pub fn local_handlers(mut self, local: crate::LocalHandlers) -> Self {
        self.local_handlers = local;
        self
    }

    /// Report failures to `sink`, see [`ServerEvents`](crate::ServerEvents).
    pub fn on_event(mut self, sink: impl crate::ServerEvents) -> Self {
        self.events = crate::events::Events::new(sink);
        self
    }

    /// Leave a handler's panic to the web library instead of answering `500`. Only for the conformance suite's mutant.
    #[doc(hidden)]
    pub fn pass_handler_panics(mut self) -> Self {
        self.pass_panics = true;
        self
    }

    /// Do not turn a handler's `1xx` status into `500`. For the conformance suite's mutant only: with this on, adapters disagree about what
    /// a `1xx` answer does (ROADMAP row 20).
    #[doc(hidden)]
    pub fn pass_interim_statuses(mut self) -> Self {
        self.pass_interim = true;
        self
    }

    /// Serve with these limits instead of the defaults.
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Trust these peers to forward the client's address and scheme (`X-Forwarded-For`, `X-Forwarded-Proto`); nobody is trusted by default.
    pub fn trusted_proxies(mut self, proxies: TrustedProxies) -> Self {
        self.trusted_proxies = proxies;
        self
    }

    /// Redirect cleartext requests for the listed hosts to HTTPS, see [`HttpsRedirect`](crate::HttpsRedirect).
    pub fn redirect_to_https(mut self, redirect: crate::HttpsRedirect) -> Self {
        self.https_redirect = Some(redirect);
        self
    }

    /// Answer `/.well-known/acme-challenge/<token>` from `responder` before the application's routes.
    pub fn acme_challenge(mut self, responder: Arc<dyn ChallengeResponder>) -> Self {
        self.challenge = Some(responder);
        self
    }

    /// Terminate TLS on the listener, see [`TlsAcceptor`](crate::TlsAcceptor).
    #[cfg(feature = "tls")]
    pub fn tls(mut self, acceptor: crate::TlsAcceptor) -> Self {
        self.tls = Some(acceptor);
        self
    }

    /// How long [`RunningServer::shutdown`] waits for requests in flight before ending them (default 30 s).
    pub fn shutdown_grace(mut self, period: Duration) -> Self {
        self.grace = Grace::new(Some(period));
        self
    }

    /// Wait for requests in flight for ever: one request that never finishes then holds `shutdown()` for ever. Say so in the code that asks.
    pub fn no_shutdown_grace(mut self) -> Self {
        self.grace = Grace::new(None);
        self
    }

    /// The connection limit as a gate the accept loop passes through (see [`ConnectionGate`](crate::ConnectionGate)). Fails, before anything is
    /// accepted, when the process cannot hold that many connections.
    pub fn connection_gate(&self) -> Result<crate::ConnectionGate> {
        Ok(crate::ConnectionGate::new(self.limits.max_connections)?
            .write_idle(self.limits.write_idle_timeout))
    }

    /// The grace period and its switch; an adapter hands it to [`RunningServer::new`].
    pub fn grace(&self) -> Grace {
        self.grace.clone()
    }

    /// The service an adapter must serve: `svc` behind this server's limits, its shutdown switch and the [`Origin`](crate::Origin) of each request (the adapter must put a [`PeerAddr`](crate::PeerAddr) in the request's extensions first). Every adapter calls this on the service
    /// it is given (conformance cases 14 and 15).
    pub fn wrap(&self, svc: BoxService) -> BoxService {
        self.grace.wrap(crate::idle::wrap(
            self.limits,
            crate::drain::wrap(
                self.limits,
                self.limits.wrap(crate::challenge::wrap(
                    self.challenge.clone(),
                    crate::edge::wrap(
                        self.trusted_proxies.clone(),
                        crate::hosts::wrap(crate::redirect::wrap(
                            self.https_redirect.clone(),
                            crate::interim::wrap(
                                self.pass_interim,
                                crate::panics::wrap(self.pass_panics, self.events.clone(), svc),
                            ),
                        )),
                    ),
                )),
            ),
        ))
    }
}

/// One web library behind HTTPAnt. An adapter's only job is to run the one boxed service and feed it requests: it never sees routes.
pub trait ServerAdapter: Send + Sync + 'static {
    /// The id the adapter is chosen by: `"hyper"`, `"axum"`, ...
    fn id(&self) -> &'static str;

    /// What the adapter can and cannot do, as established by the conformance run.
    fn capabilities(&self) -> Capabilities;

    /// Start serving `svc` on `opts.listener`. Returns once the socket is accepting.
    fn serve(&self, svc: BoxService, opts: ServeOptions) -> BoxFuture<'_, Result<RunningServer>>;
}

/// How long after a forced end of the requests in flight the web library gets to stop by itself before its task is aborted.
pub const FORCE_WAIT: Duration = Duration::from_secs(5);

/// A server that is accepting connections.
#[derive(Debug)]
pub struct RunningServer {
    addr: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
    grace: Grace,
}

impl RunningServer {
    /// Built by adapters: the bound address, a signal that makes the accept loop stop, the accept loop's task, and the [`Grace`] from
    /// [`ServeOptions::grace`].
    pub fn new(
        addr: SocketAddr,
        stop: oneshot::Sender<()>,
        task: JoinHandle<()>,
        grace: Grace,
    ) -> Self {
        Self {
            addr,
            stop: Some(stop),
            task,
            grace,
        }
    }

    /// The address the server is really listening on (the port is real even when 0 was asked for).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stop accepting new connections, let every request in flight finish, close idle keep-alive connections, and return once they have
    /// (conformance case 9).
    ///
    /// Requests still running when the grace period ends (see [`ServeOptions::shutdown_grace`], 30 s by default) are ended: the handler is
    /// dropped, the client gets `503` with `Connection: close` (a response already streaming is cut), and `shutdown` returns (conformance
    /// case 15). If the web library still has not stopped [`FORCE_WAIT`] after that, its task is aborted and `shutdown` returns anyway.
    pub async fn shutdown(mut self) -> Result<()> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let Some(period) = self.grace.period() else {
            return self.join().await;
        };
        if let Ok(done) = tokio::time::timeout(period, &mut self.task).await {
            return done.map_err(|e| Error::Io(std::io::Error::other(e)));
        }
        self.grace.force();
        match tokio::time::timeout(FORCE_WAIT, &mut self.task).await {
            Ok(done) => done.map_err(|e| Error::Io(std::io::Error::other(e))),
            Err(_) => {
                self.task.abort();
                Ok(())
            }
        }
    }

    /// Wait until the server stops by itself (it does not, unless it fails).
    pub async fn join(self) -> Result<()> {
        self.task
            .await
            .map_err(|e| Error::Io(std::io::Error::other(e)))
    }
}
