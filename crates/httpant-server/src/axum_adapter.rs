// SPDX-License-Identifier: MIT OR Apache-2.0
use std::convert::Infallible;
use std::sync::{Arc, Mutex, PoisonError};

use httpant_core::{Body, BoxFuture, BoxService, Capabilities, Request, Result, Support};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tower::ServiceExt;

use crate::{PeerAddr, RunningServer, ServeOptions, ServerAdapter};

/// axum 0.8 serving the one boxed service as its fallback: axum's own routing, extractors and `Router` are not used, so route matching and
/// error mapping stay identical to every other adapter. The conversion is the whole adapter.
#[derive(Clone, Copy, Debug, Default)]
pub struct AxumAdapter;

impl ServerAdapter for AxumAdapter {
    fn id(&self) -> &'static str {
        "axum"
    }

    fn capabilities(&self) -> Capabilities {
        let mut c = Capabilities::default();
        // Measured by conformance cases 8 and 9 (the test `declared_capabilities_match_the_measured_ones`), not asserted.
        c.streaming_request_bodies = Support::Yes;
        c.streaming_response_bodies = Support::Yes;
        c.graceful_shutdown = Support::Yes;
        // Not measurable by this suite: a handler that is not `Send` cannot be written against the `Send` service contract.
        c.local_handlers = Support::No;
        // Measured by the TLS test in `tls_tests` and conformance case 17, not asserted.
        c.tls = if cfg!(feature = "tls") {
            Support::Yes
        } else {
            Support::No
        };
        // HTTP/2 is offered on TLS listeners only (ALPN `h2`); its connection builder serves it. Proved by conformance case 18.
        c.http2 = if cfg!(all(feature = "tls", feature = "http2")) {
            Support::Yes
        } else {
            Support::No
        };
        // Cleartext HTTP/2 only when asked for (`h2c(true)`) and only with the `http2` feature; off by default. Proved by conformance case 19.
        c.h2c = if cfg!(feature = "http2") {
            Support::Yes
        } else {
            Support::No
        };
        c.h2c_refusable = Support::Yes;
        // `Limits::max_connections`: the accept loop takes a slot before it accepts (`connections.rs`); conformance case 22.
        c.connection_limit = Support::Yes;
        // The library gives HTTPAnt no way to set a head read timeout, so it keeps its own default (measured in `docs/LIMITS-BY-ADAPTER.md`); case 23 holds this.
        c.header_read_timeout = Support::No;
        // `Limits::write_idle_timeout`: HTTPAnt wraps the connection's stream (`write_idle.rs`); `tests/write_idle.rs`.
        c.write_idle_timeout = Support::Yes;
        c
    }

    fn serve(&self, svc: BoxService, opts: ServeOptions) -> BoxFuture<'_, Result<RunningServer>> {
        Box::pin(async move {
            let grace = opts.grace();
            let svc = opts.wrap(svc);
            let gate = opts.connection_gate()?;
            opts.listener.set_nonblocking(true)?;
            let addr = opts.listener.local_addr()?;
            let listener = crate::connections::GatedListener {
                inner: TcpListener::from_std(opts.listener)?,
                gate,
                events: opts.events.clone(),
            };
            // axum wants a `Sync` service and the boxed one is only `Send`: keep it behind a mutex held just long enough to clone it.
            let shared = Arc::new(Mutex::new(svc));
            let app = axum::Router::new().fallback_service(tower::service_fn(
                move |req: axum::extract::Request| {
                    let svc = shared
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    async move {
                        let mut req: Request = req.map(Body::new);
                        let peer = req
                            .extensions()
                            .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
                            .map(|c| c.0);
                        if let Some(peer) = peer {
                            req.extensions_mut().insert(PeerAddr(peer));
                        }
                        if let Some(c) = req
                            .extensions()
                            .get::<axum::extract::ConnectInfo<
                                crate::preface_guard::axum_listener::GuardedPeer,
                            >>()
                            .copied()
                        {
                            req.extensions_mut().insert(PeerAddr(c.0.0));
                        }
                        #[cfg(feature = "tls")]
                        if let Some(c) = req
                            .extensions()
                            .get::<axum::extract::ConnectInfo<crate::tls_listener::TlsPeer>>()
                            .copied()
                        {
                            req.extensions_mut().insert(PeerAddr(c.0.0));
                            req.extensions_mut().insert(crate::TlsConnection);
                        }
                        let res = svc
                            .oneshot(req)
                            .await
                            .unwrap_or_else(|e: Infallible| match e {});
                        Ok::<_, Infallible>(res.map(axum::body::Body::new))
                    }
                },
            ));
            let (stop, stopped) = oneshot::channel::<()>();
            #[cfg(feature = "tls")]
            if let Some(acceptor) = opts.tls.clone() {
                #[cfg(feature = "http2")]
                let acceptor = acceptor.alpn_protocols(&[b"h2", b"http/1.1"]);
                let listener = crate::tls_listener::TlsListener::new(listener, acceptor);
                let task = tokio::spawn(async move {
                    let _ = axum::serve(
                        listener,
                        app.into_make_service_with_connect_info::<crate::tls_listener::TlsPeer>(),
                    )
                    .with_graceful_shutdown(async move {
                        let _ = stopped.await;
                    })
                    .await;
                });
                return Ok(RunningServer::new(addr, stop, task, grace));
            }
            // Off by default: guard each connection so the HTTP/2 preface ends it (`preface_guard.rs`); `h2c(true)` serves axum's own listener.
            if !opts.h2c {
                let listener = crate::preface_guard::axum_listener::GuardedListener(listener);
                let task = tokio::spawn(async move {
                    let _ = axum::serve(
                        listener,
                        app.into_make_service_with_connect_info::<crate::preface_guard::axum_listener::GuardedPeer>(),
                    )
                    .with_graceful_shutdown(async move {
                        let _ = stopped.await;
                    })
                    .await;
                });
                return Ok(RunningServer::new(addr, stop, task, grace));
            }
            let task = tokio::spawn(async move {
                let _ = axum::serve(
                    listener,
                    app.into_make_service_with_connect_info::<
                        crate::preface_guard::axum_listener::GuardedPeer,
                    >(),
                )
                .with_graceful_shutdown(async move {
                    let _ = stopped.await;
                })
                .await;
            });
            Ok(RunningServer::new(addr, stop, task, grace))
        })
    }
}
