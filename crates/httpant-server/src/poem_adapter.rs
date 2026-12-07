// SPDX-License-Identifier: MIT OR Apache-2.0
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use futures_util::StreamExt;
use http_body::{Body as _, Frame, SizeHint};
use http_body_util::BodyExt;
use httpant_core::http;
use httpant_core::{Body, BoxFuture, BoxService, Bytes, Capabilities, Request, Result, Support};
use poem::listener::TcpAcceptor;
use tokio::sync::oneshot;
use tower::ServiceExt;

use crate::{RunningServer, ServeOptions, ServerAdapter};

/// poem 3 serving the one boxed service as its only endpoint: poem's routing, extractors and middleware are not used, so route matching
/// and error mapping stay identical to every other adapter. The conversion is the whole adapter.
#[derive(Clone, Copy, Debug, Default)]
pub struct PoemAdapter;

impl ServerAdapter for PoemAdapter {
    fn id(&self) -> &'static str {
        "poem"
    }

    fn capabilities(&self) -> Capabilities {
        let mut c = Capabilities::default();
        // Measured by conformance cases 8 and 9 (the test `declared_capabilities_match_the_measured_ones`), not asserted.
        c.streaming_request_bodies = Support::Yes;
        c.streaming_response_bodies = Support::Yes;
        c.graceful_shutdown = Support::Yes;
        // Not measurable by this suite: a handler that is not `Send` cannot be written against the `Send` service contract.
        c.local_handlers = Support::No;
        // poem takes any `Acceptor`, so HTTPAnt hands it streams that have already been through the TLS handshake (`poem_tls.rs`); proved by case 17.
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
            let acceptor = crate::connections::GatedPoemAcceptor {
                inner: TcpAcceptor::from_std(opts.listener)?,
                gate,
                events: opts.events.clone(),
            };
            // poem wants a `Sync` endpoint and the boxed service is only `Send`: keep it behind a mutex held just long enough to clone it.
            let shared = Arc::new(Mutex::new(svc));
            let endpoint = poem::endpoint::make(move |req: poem::Request| {
                let svc = shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                async move { Ok::<_, Infallible>(handle(svc, req).await) }
            });
            let (stop, stopped) = oneshot::channel::<()>();
            #[cfg(feature = "tls")]
            if let Some(tls) = opts.tls.clone() {
                #[cfg(feature = "http2")]
                let tls = tls.alpn_protocols(&[b"h2", b"http/1.1"]);
                let acceptor = crate::poem_tls::TlsPoemAcceptor::new(acceptor, tls);
                let task = tokio::spawn(async move {
                    let _ = poem::Server::new_with_acceptor(acceptor)
                        .run_with_graceful_shutdown(
                            endpoint,
                            async move {
                                let _ = stopped.await;
                            },
                            None,
                        )
                        .await;
                });
                return Ok(RunningServer::new(addr, stop, task, grace));
            }
            // Off by default: guard each connection so the HTTP/2 preface ends it (`preface_guard.rs`); `h2c(true)` serves poem's own acceptor.
            if !opts.h2c {
                let acceptor = crate::preface_guard::poem_acceptor::GuardedPoemAcceptor(acceptor);
                let task = tokio::spawn(async move {
                    let _ = poem::Server::new_with_acceptor(acceptor)
                        .run_with_graceful_shutdown(
                            endpoint,
                            async move {
                                let _ = stopped.await;
                            },
                            None,
                        )
                        .await;
                });
                return Ok(RunningServer::new(addr, stop, task, grace));
            }
            let task = tokio::spawn(async move {
                let _ = poem::Server::new_with_acceptor(acceptor)
                    .run_with_graceful_shutdown(
                        endpoint,
                        async move {
                            let _ = stopped.await;
                        },
                        None,
                    )
                    .await;
            });
            Ok(RunningServer::new(addr, stop, task, grace))
        })
    }
}

async fn handle(svc: BoxService, mut req: poem::Request) -> poem::Response {
    let http1 = req.version() < http::Version::HTTP_2;
    let declared = req
        .headers()
        .get(http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let mut builder = http::Request::builder()
        .method(req.method().clone())
        .uri(req.uri().clone());
    for (name, value) in req.headers() {
        builder = builder.header(name, value);
    }
    let peer = req.remote_addr().as_socket_addr().copied();
    let stream = req.take_body().into_bytes_stream();
    let Ok(request) = builder.body(Body::new(StreamBody {
        stream: Box::pin(stream),
        declared,
    })) else {
        return poem::Response::builder()
            .status(http::StatusCode::BAD_REQUEST)
            .finish();
    };
    let mut request: Request = request;
    if let Some(peer) = peer {
        request.extensions_mut().insert(crate::PeerAddr(peer));
    }
    #[cfg(feature = "tls")]
    if req.scheme() == &poem::http::uri::Scheme::HTTPS {
        request.extensions_mut().insert(crate::TlsConnection);
    }
    let res = svc
        .oneshot(request)
        .await
        .unwrap_or_else(|e: Infallible| match e {});
    let (parts, body) = res.into_parts();
    let mut out = poem::Response::builder().status(parts.status);
    for (name, value) in &parts.headers {
        // Framing is decided below from the body, never copied from a header.
        if name == http::header::CONTENT_LENGTH || name == http::header::TRANSFER_ENCODING {
            continue;
        }
        out = out.header(name, value);
    }
    // A body of known length keeps its `Content-Length` (and so does HEAD); an unknown one is sent chunked.
    if let Some(len) = body.size_hint().exact() {
        out = out.header(http::header::CONTENT_LENGTH, len);
    }
    let stream = futures_util::stream::unfold(body, move |mut body| async move {
        loop {
            match body.frame().await? {
                Ok(frame) => match frame.into_data() {
                    Ok(data) => return Some((Ok::<Bytes, std::io::Error>(data), body)),
                    Err(_) => continue,
                },
                // poem 3.1.12 polls a failed HTTP/1 connection once more (`server.rs`, `serve_connection`), and hyper then writes the
                // last chunk: the cut body would look complete. Unwinding drops the connection first; `resume_unwind` runs no panic
                // hook, and poem catches it. With `panic = "abort"` nothing can be unwound, so the body is never finished instead.
                Err(_) if http1 => {
                    #[cfg(panic = "unwind")]
                    std::panic::resume_unwind(Box::new("the response body failed"));
                    #[cfg(not(panic = "unwind"))]
                    std::future::pending::<()>().await;
                }
                Err(e) => return Some((Err(std::io::Error::other(e)), body)),
            }
        }
    });
    out.body(poem::Body::from_bytes_stream(stream))
}

/// A poem request body as an `http_body::Body`, with the declared length as its size hint so an over-limit body is refused on its head.
struct StreamBody {
    stream: Pin<
        Box<dyn futures_util::Stream<Item = std::result::Result<Bytes, std::io::Error>> + Send>,
    >,
    declared: Option<u64>,
}

impl http_body::Body for StreamBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, std::io::Error>>> {
        self.stream
            .poll_next_unpin(cx)
            .map(|item| item.map(|chunk| chunk.map(Frame::data)))
    }

    fn size_hint(&self) -> SizeHint {
        self.declared
            .map_or_else(SizeHint::new, SizeHint::with_exact)
    }
}
