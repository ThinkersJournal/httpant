// SPDX-License-Identifier: MIT OR Apache-2.0
use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use actix_web::body::{BodyStream, SizedStream};
use actix_web::dev::ServerHandle;
use actix_web::http::header::{HeaderName, HeaderValue};
use actix_web::{App, HttpRequest, HttpResponse, HttpServer, web};
use futures_util::StreamExt;
use http_body::{Body as _, Frame, SizeHint};
use http_body_util::BodyExt;
use httpant_core::http::{self, Method, Uri};
use httpant_core::{
    Body, BoxFuture, BoxService, Bytes, Capabilities, Error, Request, Result, Support,
};
use tokio::sync::{mpsc, oneshot};
use tower::ServiceExt;

use crate::{RunningServer, ServeOptions, ServerAdapter};

/// actix-web 4 serving the one boxed service as its default service: actix's own routing and extractors are not used, so route matching and
/// error mapping stay identical to every other adapter.
///
/// actix runs its own single-threaded workers (`actix-rt`) on a thread of its own, so the request payload, which is `!Send`, never crosses a
/// thread: a pump task on the worker moves it chunk by chunk, with back-pressure, into the `Send` [`Body`] the service reads. Nothing is
/// buffered, unlike `actix-tower` (design `docs/ACTIX-ADAPTER-NOTES.md`, option C: no Tower middleware inside actix).
#[derive(Clone, Copy, Debug, Default)]
pub struct ActixAdapter;

impl ServerAdapter for ActixAdapter {
    fn id(&self) -> &'static str {
        "actix-web"
    }

    fn capabilities(&self) -> Capabilities {
        let mut c = Capabilities::default();
        // Measured by conformance cases 8 and 9 (the test `declared_capabilities_match_the_measured_ones`), not asserted.
        c.streaming_request_bodies = Support::Yes;
        c.streaming_response_bodies = Support::Yes;
        c.graceful_shutdown = Support::Yes;
        // `Server::local_route`: the handler instance lives on each worker thread (`local.rs`); conformance case 24.
        c.local_handlers = Support::Yes;
        // HTTPAnt's own acceptor runs the handshake and hands the finished stream to `actix_http::HttpService` (`actix_tls.rs`); proved by case 17.
        c.tls = if cfg!(feature = "tls") {
            Support::Yes
        } else {
            Support::No
        };
        // HTTP/1.1 only, on purpose: actix-http's HTTP/2 is the `h2` 0.3 line, which has an advisory with no 0.3 fix (RUSTSEC-2026-0258, empty DATA
        // frames queued without limit; patched only in h2 0.4.16), and `cargo deny` fails on it. So `h2` is never offered on this adapter's TLS
        // listener (conformance case 18 holds that: a client offering `h2` is given `http/1.1`).
        c.http2 = Support::No;
        // Served without HTTP/2 (see above), so no h2c either: it always refuses the preface, and `h2c(true)` is a named error at start (conformance case 19).
        c.h2c = Support::No;
        c.h2c_refusable = Support::Yes;
        // `Limits::max_connections`: the accept loop takes a slot before it accepts (`connections.rs`); conformance case 22.
        c.connection_limit = Support::Yes;
        // `Limits::header_read_timeout` is set on the library's own head timer; conformance case 23.
        c.header_read_timeout = Support::Yes;
        // `Limits::write_idle_timeout` works on the TLS listener only (`actix_tls.rs`): the cleartext listener is actix's own.
        c.write_idle_timeout = Support::No;
        c
    }

    fn serve(&self, svc: BoxService, opts: ServeOptions) -> BoxFuture<'_, Result<RunningServer>> {
        Box::pin(async move {
            let grace = opts.grace();
            let svc = opts.wrap(svc);
            // The TLS listener passes through the gate itself; the plain one uses actix's own limit below, but the check that the process can hold
            // that many connections still runs first, on both.
            #[cfg(feature = "tls")]
            let gate = opts.connection_gate()?;
            #[cfg(not(feature = "tls"))]
            opts.connection_gate()?;
            let max_connections = opts.limits.max_connections;
            let local = opts.local_handlers.clone();
            #[cfg(feature = "tls")]
            let events = opts.events.clone();
            let header_timeout = opts.limits.header_read_timeout;
            #[cfg(feature = "tls")]
            if let Some(tls) = opts.tls.clone() {
                return crate::actix_tls::serve(
                    svc,
                    opts.listener,
                    tls,
                    grace,
                    gate,
                    header_timeout,
                    (local, events),
                )
                .await;
            }
            let addr = opts.listener.local_addr()?;
            let listener = opts.listener;
            // actix has its own shutdown timeout (30 s by default), after which it drops connections unanswered. It must never fire first:
            // HTTPAnt ends what is left at the end of its grace period (`503`), and `RunningServer::shutdown` gives that `FORCE_WAIT`.
            let actix_shutdown_secs = grace.period().map_or(u64::MAX, |p| {
                p.saturating_add(crate::FORCE_WAIT)
                    .as_secs()
                    .saturating_add(1)
            });
            let (handle_tx, handle_rx) = oneshot::channel::<std::io::Result<ServerHandle>>();
            let (done_tx, done_rx) = oneshot::channel::<()>();
            std::thread::Builder::new()
                .name("httpant-actix".into())
                .spawn(move || {
                    actix_web::rt::System::new().block_on(async move {
                        let built = HttpServer::new(move || {
                            // Runs on each worker thread: this worker's own instances of the local handlers.
                            local.install();
                            let svc = svc.clone();
                            App::new().default_service(web::to(
                                move |req: HttpRequest, payload: web::Payload| {
                                    handle(svc.clone(), req, payload, None::<()>)
                                },
                            ))
                        })
                        .workers(2)
                        // The time a client has to send a request head; actix's own default is 5 s, here the same setting as everywhere. Zero is none.
                        .client_request_timeout(header_timeout)
                        // actix counts connections per worker and pauses accepting at its limit, as the gate does; two workers share the total.
                        .max_connections(if max_connections == 0 {
                            usize::MAX
                        } else {
                            max_connections.div_ceil(2)
                        })
                        // actix-web lingers 5 s by default after it has answered a request whose body was not read to its end, reading
                        // and discarding what the client keeps sending, with no limit on the bytes (measured: all of a 256 MiB chunked
                        // flood at a 256 KiB drain cap, httpant#72). Zero ends the connection after the answer, as the other adapters
                        // do; what HTTPAnt itself drains first is `Limits::max_drain_bytes`. (The TLS listener in `actix_tls.rs` builds
                        // its `HttpService` without this timeout, so it never lingered.)
                        .client_disconnect_timeout(std::time::Duration::ZERO)
                        .shutdown_timeout(actix_shutdown_secs)
                        .disable_signals()
                        .listen(listener)
                        .map(HttpServer::run);
                        match built {
                            Ok(server) => {
                                let _ = handle_tx.send(Ok(server.handle()));
                                let _ = server.await;
                            }
                            Err(e) => {
                                let _ = handle_tx.send(Err(e));
                            }
                        }
                    });
                    let _ = done_tx.send(());
                })?;
            let handle = handle_rx
                .await
                .map_err(|_| Error::Io(std::io::Error::other("actix thread ended early")))??;
            let (stop, stopped) = oneshot::channel::<()>();
            let task = tokio::spawn(async move {
                // A dropped `RunningServer` stops the server too, as in the other adapters.
                let _ = stopped.await;
                // Graceful: stop accepting, finish requests in flight, close idle connections.
                handle.stop(true).await;
                let _ = done_rx.await;
            });
            Ok(RunningServer::new(addr, stop, task, grace))
        })
    }
}

/// `guard` (TLS serving only) is held until the response body has been written, so shutdown can wait for exactly the requests in flight.
pub(crate) async fn handle<G: 'static>(
    svc: BoxService,
    req: HttpRequest,
    payload: web::Payload,
    guard: Option<G>,
) -> HttpResponse {
    let Ok(mut request) = to_request(&req, payload) else {
        return HttpResponse::BadRequest().finish();
    };
    if let Some(peer) = req.peer_addr() {
        request.extensions_mut().insert(crate::PeerAddr(peer));
    }
    #[cfg(feature = "tls")]
    if guard.is_some() {
        // Only the TLS path passes a guard, and it only serves connections this server terminated TLS on.
        request.extensions_mut().insert(crate::TlsConnection);
    }
    let res = svc
        .oneshot(request)
        .await
        .unwrap_or_else(|e: Infallible| match e {});
    let (parts, body) = res.into_parts();
    let status = actix_web::http::StatusCode::from_u16(parts.status.as_u16())
        .unwrap_or(actix_web::http::StatusCode::INTERNAL_SERVER_ERROR);
    let mut out = HttpResponse::build(status);
    let sized = body.size_hint().exact();
    for (name, value) in &parts.headers {
        // actix writes the framing headers itself from the body it is given.
        if name == http::header::CONTENT_LENGTH || name == http::header::TRANSFER_ENCODING {
            continue;
        }
        if let (Ok(n), Ok(v)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(value.as_bytes()),
        ) {
            out.append_header((n, v));
        }
    }
    let stream = futures_util::stream::unfold((body, guard), |(mut body, guard)| async move {
        loop {
            match body.frame().await? {
                Ok(frame) => match frame.into_data() {
                    Ok(data) => {
                        return Some((Ok::<_, Box<dyn std::error::Error>>(data), (body, guard)));
                    }
                    Err(_) => continue,
                },
                Err(e) => return Some((Err(e as Box<dyn std::error::Error>), (body, guard))),
            }
        }
    });
    match sized {
        Some(len) => out.body(SizedStream::new(len, stream)),
        None => out.body(BodyStream::new(stream)),
    }
}

fn to_request(req: &HttpRequest, mut payload: web::Payload) -> std::result::Result<Request, ()> {
    let method = Method::from_bytes(req.method().as_str().as_bytes()).map_err(|_| ())?;
    let uri: Uri = req.uri().to_string().parse().map_err(|_| ())?;
    let mut builder = http::Request::builder().method(method).uri(uri);
    for (name, value) in req.headers() {
        builder = builder.header(name.as_str(), value.as_bytes());
    }
    // Capacity 1: the pump reads the next chunk only when the service has taken the last, so a slow handler slows the sender.
    let (tx, rx) = mpsc::channel::<std::result::Result<Bytes, std::io::Error>>(1);
    actix_web::rt::spawn(async move {
        while let Some(chunk) = payload.next().await {
            let chunk = chunk.map_err(std::io::Error::other);
            let failed = chunk.is_err();
            if tx.send(chunk).await.is_err() || failed {
                break;
            }
        }
    });
    // The declared length is the size hint, so a body over the handler's limit is refused on its head, as on the other adapters.
    let declared = req
        .headers()
        .get(actix_web::http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    builder
        .body(Body::new(ChannelBody(rx, declared)))
        .map_err(|_| ())
}

/// The `Send` end of the payload pump.
struct ChannelBody(
    mpsc::Receiver<std::result::Result<Bytes, std::io::Error>>,
    Option<u64>,
);

impl http_body::Body for ChannelBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, std::io::Error>>> {
        self.0
            .poll_recv(cx)
            .map(|item| item.map(|chunk| chunk.map(Frame::data)))
    }

    fn size_hint(&self) -> SizeHint {
        self.1.map_or_else(SizeHint::new, SizeHint::with_exact)
    }
}
