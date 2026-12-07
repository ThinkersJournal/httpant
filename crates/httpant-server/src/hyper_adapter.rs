// SPDX-License-Identifier: MIT OR Apache-2.0
use httpant_core::{Body, BoxFuture, BoxService, Capabilities, Request, Result, Support};
#[cfg(not(feature = "http2"))]
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinSet;
use tower::ServiceExt;

use crate::{PeerAddr, RunningServer, ServeOptions, ServerAdapter};

/// The reference adapter: hyper 1.x over HTTP/1.1, no framework on top. The conversion is the whole adapter.
#[derive(Clone, Copy, Debug, Default)]
pub struct HyperAdapter;

impl ServerAdapter for HyperAdapter {
    fn id(&self) -> &'static str {
        "hyper"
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
        // HTTP/2 is offered on TLS listeners only (ALPN `h2`); proved by conformance case 18. Cleartext stays HTTP/1.1.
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
        // `Limits::header_read_timeout` is set on the library's own head timer; conformance case 23.
        c.header_read_timeout = Support::Yes;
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
            let listener = TcpListener::from_std(opts.listener)?;
            #[cfg(feature = "tls")]
            let tls = opts.tls.clone();
            // This adapter serves HTTP/2, so its TLS listener offers it (first), HTTP/1.1 after.
            #[cfg(all(feature = "tls", feature = "http2"))]
            let tls = tls.map(|t| t.alpn_protocols(&[b"h2", b"http/1.1"]));
            let h2c = opts.h2c;
            let events = opts.events.clone();
            let header_timeout = opts.limits.header_read_timeout;
            let (stop, mut stopped) = oneshot::channel::<()>();
            let task = tokio::spawn(async move {
                let (drain, draining) = watch::channel(false);
                let mut conns = JoinSet::new();
                let mut backoff = crate::events::AcceptBackoff::new();
                'accept: loop {
                    // A slot first, then the accept: at the connection limit nothing is accepted and clients wait in the OS queue.
                    let permit = loop {
                        tokio::select! {
                            _ = &mut stopped => break 'accept,
                            permit = gate.admit() => break permit,
                            Some(_) = conns.join_next(), if !conns.is_empty() => {}
                        }
                    };
                    tokio::select! {
                        _ = &mut stopped => break 'accept,
                        accepted = listener.accept() => {
                            let (stream, peer) = match accepted {
                                Ok(accepted) => accepted,
                                Err(e) => {
                                    tokio::select! {
                                        _ = &mut stopped => break 'accept,
                                        () = backoff.failed(&events, &e) => continue,
                                    }
                                }
                            };
                            backoff = crate::events::AcceptBackoff::new();
                            let svc = svc.clone();
                            let draining = draining.clone();
                            #[cfg(feature = "tls")]
                            let tls = tls.clone();
                            conns.spawn(async move {
                                // Held until the connection ends, handshake included.
                                let stream = crate::write_idle::WriteIdle::new(stream, permit.write_idle);
                                let _permit = permit;
                                #[cfg(feature = "tls")]
                                if let Some(acceptor) = tls {
                                    // A failed handshake (unknown name, bad client, timeout) ends only this connection.
                                    let Ok(stream) = acceptor.accept(stream).await else { return };
                                    return serve_conn(
                                        stream,
                                        peer,
                                        svc,
                                        draining,
                                        (true, false),
                                        header_timeout,
                                    )
                                    .await;
                                }
                                serve_conn(
                                    stream,
                                    peer,
                                    svc,
                                    draining,
                                    (false, h2c),
                                    header_timeout,
                                )
                                .await;
                            });
                        }
                        Some(_) = conns.join_next(), if !conns.is_empty() => {}
                    }
                }
                // Graceful: stop accepting (the socket closes), tell every connection to finish, and return only when they have.
                drop(listener);
                let _ = drain.send(true);
                while conns.join_next().await.is_some() {}
            });
            Ok(RunningServer::new(addr, stop, task, grace))
        })
    }
}

/// Serve one connection (cleartext or already through the TLS handshake) until it ends or the server drains.
async fn serve_conn<I>(
    io: I,
    peer: std::net::SocketAddr,
    svc: BoxService,
    mut draining: watch::Receiver<bool>,
    (over_tls, h2c): (bool, bool),
    header_timeout: std::time::Duration,
) where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
        let mut req: Request = req.map(Body::new);
        req.extensions_mut().insert(PeerAddr(peer));
        #[cfg(feature = "tls")]
        if over_tls {
            req.extensions_mut().insert(crate::TlsConnection);
        }
        let _ = over_tls;
        svc.clone().oneshot(req)
    });
    // A connection that errors (peer reset, malformed request) ends only that connection.
    #[cfg(not(feature = "http2"))]
    let conn = {
        let mut builder = http1::Builder::new();
        if !header_timeout.is_zero() {
            // The head must arrive within the time, counted from when the connection starts waiting for one.
            builder
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(header_timeout);
        }
        builder.serve_connection(TokioIo::new(io), service)
    };
    // HTTP/2 where TLS negotiated it; a cleartext listener is HTTP/1.1 (no h2c by prior knowledge) unless `h2c(true)` was asked for.
    #[cfg(not(feature = "http2"))]
    let _ = h2c;
    #[cfg(feature = "http2")]
    let builder = {
        let builder =
            hyper_util::server::conn::auto::Builder::new(hyper_util::rt::TokioExecutor::new());
        if over_tls || h2c {
            builder
        } else {
            builder.http1_only()
        }
    };
    #[cfg(feature = "http2")]
    let mut builder = builder;
    #[cfg(feature = "http2")]
    if !header_timeout.is_zero() {
        builder
            .http1()
            .timer(hyper_util::rt::TokioTimer::new())
            .header_read_timeout(header_timeout);
    }
    #[cfg(feature = "http2")]
    let conn = builder.serve_connection(TokioIo::new(io), service);
    tokio::pin!(conn);
    tokio::select! {
        _ = conn.as_mut() => {}
        _ = async { let _ = draining.wait_for(|d| *d).await; } => {
            // Finish the request in flight, then close; an idle keep-alive connection closes at once.
            conn.as_mut().graceful_shutdown();
            let _ = conn.await;
        }
    }
}
