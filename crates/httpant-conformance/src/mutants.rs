// SPDX-License-Identifier: MIT OR Apache-2.0
//! Known-bad variants of the reference adapter. Each reproduces a defect the survey measured in the old crate
//! (`docs/OLD-CRATE-SURVEY.md`), implemented as a wrapper around the service the adapter runs.

use std::convert::Infallible;

use httpant_core::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use httpant_core::{Body, BoxFuture, BoxService, Request, Response, Result};
use httpant_server::RunningServer;
use tower::ServiceExt;

use crate::consts::BODY_LIMIT;

/// One way of being wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutant {
    /// Unknown request methods are served as GET (old: axum, actix, warp, salvo, poem).
    FoldMethodToGet,
    /// Statuses outside a short list are sent as 200 (old: axum, warp).
    ClampStatus,
    /// Layers are stored and never run (old: all six).
    NoMiddleware,
    /// Headers held in a `HashMap<String, String>`: repeats collapse, non-UTF8 values vanish (old: the core `Headers` type).
    HashMapHeaders,
    /// The handler's request body is always empty (old: salvo, poem).
    EmptyRequestBody,
    /// Response bodies pass through `String::from_utf8_lossy` (old: warp).
    LossyResponseBody,
    /// An oversize request body is silently cut at the limit and the handler runs (old: rocket's 2 MB).
    TruncateRequestBody,
    /// Every handler sees `GET /` (old: warp).
    HardCodeGetRoot,
    /// A trailing slash is trimmed before routing (old: poem).
    TrimTrailingSlash,
    /// The whole response is collected before the first byte is sent (frameworks that buffer).
    BufferResponseBody,
    /// The whole request body is collected before the handler runs (frameworks that buffer).
    BufferRequestBody,
    /// Shutdown cuts every connection at once, in-flight requests included.
    AbortOnShutdown,
    /// Every response says `Connection: close`, so the connection cannot be reused.
    ForceConnectionClose,
    /// One request at a time: a global lock held across the handler.
    SerialiseRequests,
    /// A HEAD response loses the headers the GET response has.
    HeadStripsHeaders,
    /// Shutdown waits for requests in flight for ever, whatever grace period it is given.
    NoShutdownGrace,
    /// Every peer is believed when it says who the client is, trusted or not.
    TrustAnyPeer,
    /// No peer is believed when it says who the client is, the configured proxy included.
    IgnoreTrustedProxies,
    /// The default limits, except that request targets are not limited.
    NoUriLimit,
    /// The default limits, except that header fields are not counted.
    NoHeaderCountLimit,
    /// The default limits, except that header bytes are not limited.
    NoHeaderBytesLimit,
    /// The default limits, except that request bodies are not limited.
    NoBodyLimit,
    /// The path is percent-decoded before routing, so an encoded `/` or `..` becomes a real separator or dot segment.
    DecodeBeforeRouting,
    /// TLS was asked for and the listener serves cleartext HTTP.
    ServeTlsInClear,
    /// The server ignores `Connection: close`: the connection stays open after a response to a request that asked for it to close.
    IgnoreConnectionClose,
    /// The server ignores `Expect: 100-continue`: no `100 Continue` is sent, so a client that waits for it before sending the body waits for ever.
    SkipExpectContinue,
    /// The TLS listener offers `h2` in front of a server that speaks only HTTP/1.1 (a server written for this mutant: every real adapter
    /// that terminates TLS serves HTTP/2).
    OffersH2WithoutServingIt,
    /// A cleartext listener accepts the HTTP/2 prior-knowledge preface although `h2c` was not asked for.
    H2cOnByDefault,
    /// `h2c(true)` is asked for and the listener still refuses the HTTP/2 preface.
    IgnoresH2cRequest,
    /// The default limits, except that an unread request body is not drained before an answer is sent, so the connection is closed with
    /// that body unread (a TCP reset on some stacks, which discards the answer).
    NoDrain,
    /// The default limits, except that a request body that stalls is waited for for ever.
    NoBodyReadTimeout,
    /// The default limits, except that the number of connections is not limited.
    NoConnectionLimit,
    /// The default limits, except that a request head that never completes is waited for for ever (or for as long as the library's own default).
    NoHeaderReadTimeout,
    /// Local routes (handlers that are not `Send`) with the request body limit off.
    LocalNoBodyLimit,
    /// Local routes with no trusted proxy believed.
    LocalIgnoresProxies,
    /// Local routes with the ACME challenge prefix left to the application.
    LocalNoChallenge,
    /// Local routes with the HTTPS redirect off.
    LocalNoRedirect,
    /// Local routes whose shutdown waits for ever.
    LocalNoGrace,
    /// A handler's `1xx` status is passed to the web library as given, not turned into `500`.
    PassInterimStatuses,
    /// A handler's panic is left to the web library, not turned into `500`.
    PassHandlerPanics,
}

impl Mutant {
    /// The limits the subject serves a mutant with: the defaults, minus the one the mutant is about.
    pub fn limits(self) -> httpant_server::Limits {
        self.limits_over(httpant_server::Limits::default())
    }

    /// `base` (the limits a case chose), minus the one the mutant is about.
    pub fn limits_over(self, base: httpant_server::Limits) -> httpant_server::Limits {
        let mut l = base;
        match self {
            Mutant::NoUriLimit => l.max_uri_len = None,
            Mutant::NoHeaderCountLimit => l.max_headers = None,
            Mutant::NoHeaderBytesLimit => l.max_header_bytes = None,
            Mutant::NoBodyLimit => l.max_body_bytes = None,
            Mutant::NoDrain => l.max_drain_bytes = 0,
            Mutant::NoBodyReadTimeout => l.body_read_timeout = std::time::Duration::ZERO,
            Mutant::NoConnectionLimit => l.max_connections = 0,
            Mutant::NoHeaderReadTimeout => l.header_read_timeout = std::time::Duration::ZERO,
            Mutant::LocalNoBodyLimit => l.max_body_bytes = None,
            _ => {}
        }
        l
    }

    /// A mutant of case 24, served on the adapter that runs local routes instead of the reference.
    pub fn is_local(self) -> bool {
        matches!(
            self,
            Mutant::LocalNoBodyLimit
                | Mutant::LocalIgnoresProxies
                | Mutant::LocalNoChallenge
                | Mutant::LocalNoRedirect
                | Mutant::LocalNoGrace
        )
    }

    /// Stable short id.
    pub fn id(self) -> &'static str {
        match self {
            Mutant::FoldMethodToGet => "fold-method-to-get",
            Mutant::ClampStatus => "clamp-status",
            Mutant::NoMiddleware => "no-middleware",
            Mutant::HashMapHeaders => "hashmap-headers",
            Mutant::EmptyRequestBody => "empty-request-body",
            Mutant::LossyResponseBody => "lossy-response-body",
            Mutant::TruncateRequestBody => "truncate-request-body",
            Mutant::HardCodeGetRoot => "hard-code-get-root",
            Mutant::TrimTrailingSlash => "trim-trailing-slash",
            Mutant::BufferResponseBody => "buffer-response-body",
            Mutant::BufferRequestBody => "buffer-request-body",
            Mutant::AbortOnShutdown => "abort-on-shutdown",
            Mutant::ForceConnectionClose => "force-connection-close",
            Mutant::SerialiseRequests => "serialise-requests",
            Mutant::HeadStripsHeaders => "head-strips-headers",
            Mutant::DecodeBeforeRouting => "decode-before-routing",
            Mutant::NoShutdownGrace => "no-shutdown-grace",
            Mutant::TrustAnyPeer => "trust-any-peer",
            Mutant::IgnoreTrustedProxies => "ignore-trusted-proxies",
            Mutant::NoUriLimit => "no-uri-limit",
            Mutant::NoHeaderCountLimit => "no-header-count-limit",
            Mutant::NoHeaderBytesLimit => "no-header-bytes-limit",
            Mutant::NoBodyLimit => "no-body-limit",
            Mutant::ServeTlsInClear => "serve-tls-in-clear",
            Mutant::OffersH2WithoutServingIt => "offers-h2-without-serving-it",
            Mutant::H2cOnByDefault => "h2c-on-by-default",
            Mutant::IgnoresH2cRequest => "ignores-h2c-request",
            Mutant::IgnoreConnectionClose => "ignore-connection-close",
            Mutant::SkipExpectContinue => "skip-expect-continue",
            Mutant::NoDrain => "no-drain",
            Mutant::NoBodyReadTimeout => "no-body-read-timeout",
            Mutant::NoConnectionLimit => "no-connection-limit",
            Mutant::NoHeaderReadTimeout => "no-header-read-timeout",
            Mutant::LocalNoBodyLimit => "local-no-body-limit",
            Mutant::LocalIgnoresProxies => "local-ignores-proxies",
            Mutant::LocalNoChallenge => "local-no-challenge",
            Mutant::LocalNoRedirect => "local-no-redirect",
            Mutant::LocalNoGrace => "local-no-grace",
            Mutant::PassInterimStatuses => "pass-interim-statuses",
            Mutant::PassHandlerPanics => "pass-handler-panics",
        }
    }
}

type Step = fn(BoxService, Request) -> BoxFuture<'static, Response>;

/// Wrap `svc` so every request goes through `mutant`'s defect.
pub fn apply(mutant: Mutant, svc: BoxService) -> BoxService {
    let step: Step = match mutant {
        // The defect is in how the subject builds or runs the service, not in the service.
        Mutant::NoMiddleware
        | Mutant::AbortOnShutdown
        | Mutant::NoShutdownGrace
        | Mutant::TrustAnyPeer
        | Mutant::IgnoreTrustedProxies
        | Mutant::NoUriLimit
        | Mutant::NoHeaderCountLimit
        | Mutant::NoHeaderBytesLimit
        | Mutant::NoBodyLimit
        | Mutant::NoDrain
        | Mutant::NoBodyReadTimeout
        | Mutant::NoConnectionLimit
        | Mutant::NoHeaderReadTimeout
        | Mutant::LocalNoBodyLimit
        | Mutant::LocalIgnoresProxies
        | Mutant::LocalNoChallenge
        | Mutant::LocalNoRedirect
        | Mutant::LocalNoGrace
        | Mutant::PassInterimStatuses
        | Mutant::PassHandlerPanics
        | Mutant::ServeTlsInClear
        | Mutant::OffersH2WithoutServingIt
        | Mutant::H2cOnByDefault
        | Mutant::IgnoresH2cRequest
        | Mutant::IgnoreConnectionClose
        | Mutant::SkipExpectContinue => return svc,
        Mutant::FoldMethodToGet => fold_method_to_get,
        Mutant::ClampStatus => clamp_status,
        Mutant::HashMapHeaders => hashmap_headers,
        Mutant::EmptyRequestBody => empty_request_body,
        Mutant::LossyResponseBody => lossy_response_body,
        Mutant::TruncateRequestBody => truncate_request_body,
        Mutant::HardCodeGetRoot => hard_code_get_root,
        Mutant::TrimTrailingSlash => trim_trailing_slash,
        Mutant::BufferResponseBody => buffer_response_body,
        Mutant::BufferRequestBody => buffer_request_body,
        Mutant::ForceConnectionClose => force_connection_close,
        Mutant::SerialiseRequests => serialise_requests,
        Mutant::HeadStripsHeaders => head_strips_headers,
        Mutant::DecodeBeforeRouting => decode_before_routing,
    };
    BoxService::new(tower::service_fn(move |req: Request| {
        let svc = svc.clone();
        async move { Ok::<_, Infallible>(step(svc, req).await) }
    }))
}

async fn call(svc: BoxService, req: Request) -> Response {
    svc.oneshot(req).await.unwrap()
}

fn fold_method_to_get(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let standard = [
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::HEAD,
            Method::OPTIONS,
            Method::PATCH,
        ];
        if !standard.contains(req.method()) {
            *req.method_mut() = Method::GET;
        }
        call(svc, req).await
    })
}

fn clamp_status(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let mut res = call(svc, req).await;
        if !matches!(res.status().as_u16(), 200 | 201 | 400 | 404 | 500) {
            *res.status_mut() = StatusCode::OK;
        }
        res
    })
}

fn collapse(headers: &HeaderMap) -> HeaderMap {
    let mut out = HeaderMap::new();
    for (name, value) in headers {
        if value.to_str().is_ok() {
            out.insert(name.clone(), value.clone()); // insert, not append: last value wins
        }
    }
    out
}

fn hashmap_headers(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        *req.headers_mut() = collapse(req.headers());
        let mut res = call(svc, req).await;
        *res.headers_mut() = collapse(res.headers());
        res
    })
}

fn empty_request_body(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        *req.body_mut() = Body::empty();
        call(svc, req).await
    })
}

fn lossy_response_body(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let (parts, body) = call(svc, req).await.into_parts();
        let bytes = body.bytes(64 * 1024 * 1024).await.unwrap_or_default();
        Response::from_parts(
            parts,
            Body::from_bytes(String::from_utf8_lossy(&bytes).into_owned()),
        )
    })
}

fn truncate_request_body(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let declared = req
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        if declared > BODY_LIMIT {
            // Cut at the limit and carry on, as if the body had fit.
            *req.body_mut() = Body::from_bytes(vec![b'x'; BODY_LIMIT]);
        }
        call(svc, req).await
    })
}

fn hard_code_get_root(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        *req.method_mut() = Method::GET;
        *req.uri_mut() = Uri::from_static("/");
        call(svc, req).await
    })
}

fn trim_trailing_slash(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let path = req.uri().path();
        let trimmed = if path.len() > 1 {
            path.trim_end_matches('/')
        } else {
            path
        };
        let trimmed = if trimmed.is_empty() { "/" } else { trimmed };
        let rebuilt = match req.uri().query() {
            Some(q) => format!("{trimmed}?{q}"),
            None => trimmed.to_owned(),
        };
        if let Ok(uri) = rebuilt.parse::<Uri>() {
            *req.uri_mut() = uri;
        }
        call(svc, req).await
    })
}

fn buffer_response_body(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let (parts, body) = call(svc, req).await.into_parts();
        let bytes = body.bytes(64 * 1024 * 1024).await.unwrap_or_default();
        Response::from_parts(parts, Body::from_bytes(bytes))
    })
}

fn buffer_request_body(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let (parts, body) = req.into_parts();
        let bytes = body.bytes(64 * 1024 * 1024).await.unwrap_or_default();
        call(svc, Request::from_parts(parts, Body::from_bytes(bytes))).await
    })
}

fn force_connection_close(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let mut res = call(svc, req).await;
        res.headers_mut()
            .insert("connection", HeaderValue::from_static("close"));
        res
    })
}

static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn serialise_requests(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let _turn = ONE_AT_A_TIME.lock().await;
        call(svc, req).await
    })
}

fn head_strips_headers(svc: BoxService, req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let head = req.method() == Method::HEAD;
        let mut res = call(svc, req).await;
        if head {
            res.headers_mut().clear();
            *res.body_mut() = Body::empty();
        }
        res
    })
}

/// A copy of the reference accept loop whose shutdown drops every connection immediately: the defect [`Mutant::AbortOnShutdown`] stands for.
pub fn serve_aborting(svc: BoxService, listener: std::net::TcpListener) -> Result<RunningServer> {
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tokio::sync::oneshot;
    use tokio::task::JoinSet;

    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let (stop, mut stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        let mut conns = JoinSet::new();
        loop {
            tokio::select! {
                _ = &mut stopped => break,
                accepted = listener.accept() => {
                    let Ok((stream, _)) = accepted else { continue };
                    let svc = svc.clone();
                    conns.spawn(async move {
                        let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                            svc.clone().oneshot(req.map(Body::new))
                        });
                        let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
                    });
                }
            }
        }
        // Dropping the set aborts every connection task: nothing in flight is allowed to finish.
        drop(conns);
    });
    Ok(RunningServer::new(
        addr,
        stop,
        task,
        httpant_server::Grace::new(None),
    ))
}

/// A TLS server that speaks HTTP/1.1 only, behind an acceptor that offers `h2` first: the defect [`Mutant::OffersH2WithoutServingIt`] stands
/// for. Every real adapter that terminates TLS serves HTTP/2 now, so the defect needs a server written for it.
pub fn serve_http1_only_behind_h2_offer(
    svc: BoxService,
    opts: httpant_server::ServeOptions,
) -> Result<RunningServer> {
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tokio::sync::oneshot;
    use tokio::task::JoinSet;

    let grace = opts.grace();
    let svc = opts.wrap(svc);
    let tls = opts
        .tls
        .clone()
        .expect("this mutant is only started with TLS")
        .alpn_protocols(&[b"h2", b"http/1.1"]);
    opts.listener.set_nonblocking(true)?;
    let addr = opts.listener.local_addr()?;
    let listener = tokio::net::TcpListener::from_std(opts.listener)?;
    let (stop, mut stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        let mut conns = JoinSet::new();
        loop {
            tokio::select! {
                _ = &mut stopped => break,
                accepted = listener.accept() => {
                    let Ok((stream, peer)) = accepted else { continue };
                    let (svc, tls) = (svc.clone(), tls.clone());
                    conns.spawn(async move {
                        let Ok(stream) = tls.accept(stream).await else { return };
                        let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                            let mut req: Request = req.map(Body::new);
                            req.extensions_mut().insert(httpant_server::PeerAddr(peer));
                            req.extensions_mut().insert(httpant_server::TlsConnection);
                            svc.clone().oneshot(req)
                        });
                        let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
                    });
                }
            }
        }
    });
    Ok(RunningServer::new(addr, stop, task, grace))
}

/// A stream that drops whole header lines from what the server reads, so the HTTP/1.1 layer above it never sees them: a server that
/// ignores that header. The lines are matched whole and without case (`connection: close`), and only in what is read, never in what is
/// written.
struct Stripping {
    inner: tokio::net::TcpStream,
    lines: &'static [&'static str],
}

impl Stripping {
    fn filter(&self, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        for line in data.split_inclusive(|b| *b == b'\n') {
            let text = String::from_utf8_lossy(line).to_ascii_lowercase();
            if self.lines.contains(&text.trim_end()) {
                continue;
            }
            out.extend_from_slice(line);
        }
        out
    }
}

impl tokio::io::AsyncRead for Stripping {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let mut tmp = vec![0u8; buf.remaining()];
        let mut read = tokio::io::ReadBuf::new(&mut tmp);
        match std::pin::Pin::new(&mut self.inner).poll_read(cx, &mut read) {
            std::task::Poll::Ready(Ok(())) => {
                let got = read.filled();
                let kept = self.filter(got);
                if kept.is_empty() && !got.is_empty() {
                    // The whole chunk was a dropped line: ask again rather than report a false end of stream.
                    cx.waker().wake_by_ref();
                    return std::task::Poll::Pending;
                }
                buf.put_slice(&kept);
                std::task::Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

impl tokio::io::AsyncWrite for Stripping {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// A copy of the reference accept loop whose connections never see the header lines in `lines`: the defects [`Mutant::IgnoreConnectionClose`]
/// (`connection: close`) and [`Mutant::SkipExpectContinue`] (`expect: 100-continue`) stand for. Both behaviours are decided below the service,
/// by the HTTP/1.1 layer, so the defect has to be in what that layer is given. The real application still runs on top.
pub fn serve_stripping(
    svc: BoxService,
    listener: std::net::TcpListener,
    lines: &'static [&'static str],
) -> Result<RunningServer> {
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tokio::sync::oneshot;
    use tokio::task::JoinSet;

    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let (stop, mut stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        let mut conns = JoinSet::new();
        loop {
            tokio::select! {
                _ = &mut stopped => break,
                accepted = listener.accept() => {
                    let Ok((stream, _)) = accepted else { continue };
                    let svc = svc.clone();
                    conns.spawn(async move {
                        let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                            svc.clone().oneshot(req.map(Body::new))
                        });
                        let io = Stripping { inner: stream, lines };
                        let _ = http1::Builder::new().serve_connection(TokioIo::new(io), service).await;
                    });
                }
            }
        }
        drop(conns);
    });
    Ok(RunningServer::new(
        addr,
        stop,
        task,
        httpant_server::Grace::new(None),
    ))
}

fn decode_before_routing(svc: BoxService, mut req: Request) -> BoxFuture<'static, Response> {
    Box::pin(async move {
        let path = req.uri().path();
        let decoded = path
            .replace("%2F", "/")
            .replace("%2f", "/")
            .replace("%2e", ".")
            .replace("%2E", ".");
        let rebuilt = match req.uri().query() {
            Some(q) => format!("{decoded}?{q}"),
            None => decoded,
        };
        if let Ok(uri) = rebuilt.parse::<Uri>() {
            *req.uri_mut() = uri;
        }
        call(svc, req).await
    })
}
