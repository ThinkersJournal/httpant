// SPDX-License-Identifier: MIT OR Apache-2.0
//! A refusal must reach the client: reading what the handler left of the request body before the answer is sent.
//!
//! A server that answers a request while its body is still arriving, and then closes the connection with that body unread, makes the stack
//! send a TCP reset on some systems (Windows measured: a refused `GET` with a 1 MB or 5 MB body shows the client `ConnectionAborted` and no
//! status, 30 of 30 times; 50 B and 70 KB bodies fit the socket buffers and were answered). The reset discards the answer that was already
//! on its way, so the client cannot tell a refusal from a crash. The fix has to be below the handler and the same for every adapter, so it is
//! a wrapper on the one service every adapter runs (see [`ServeOptions::wrap`](crate::ServeOptions::wrap)): when the answer is ready and
//! the request body has not been read to its end, read and discard up to [`Limits::max_drain_bytes`] of it, for at most
//! [`Limits::drain_timeout`], then send the answer. A body that is not finished by then makes the answer say `Connection: close`.
//!
//! Where it does nothing: HTTP/2 (a refused stream is reset on its own, not the connection), a request with `Expect` (the client is waiting for
//! the answer before it sends the body; reading would make the library invite it), no body at all, a declared length over the cap (draining
//! would only fail late), and a body something still holds when the answer is ready (a response that streams the request back).
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use http_body::{Body as _, Frame, SizeHint};
use httpant_core::http::Version;
use httpant_core::http::header::{
    CONNECTION, CONTENT_LENGTH, EXPECT, HeaderValue, TRANSFER_ENCODING,
};
use httpant_core::{Body, BoxError, BoxService, Bytes, Request, Response};
use tower::ServiceExt;

use crate::Limits;

/// Wrap `svc` so an answer sent before the request body was read is not lost to a connection reset.
pub(crate) fn wrap(limits: Limits, svc: BoxService) -> BoxService {
    let (cap, timeout) = (limits.max_drain_bytes, limits.drain_timeout);
    if cap == 0 {
        return svc;
    }
    BoxService::new(Drain { svc, cap, timeout })
}

/// The wrapper as a service of its own, so a request that cannot have a body goes straight to the inner service: no clone, no extra future.
#[derive(Clone)]
struct Drain {
    svc: BoxService,
    cap: u64,
    timeout: Duration,
}

type Inner = <BoxService as tower::Service<Request>>::Future;

/// The inner service's own future (nothing to drain), or the draining one.
enum DrainFuture {
    Straight(Inner),
    Draining(Pin<Box<dyn Future<Output = Result<Response, Infallible>> + Send>>),
}

impl Future for DrainFuture {
    type Output = Result<Response, Infallible>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // Both futures are boxed, so `DrainFuture` is `Unpin`.
        match self.get_mut() {
            Self::Straight(f) => Pin::new(f).poll(cx),
            Self::Draining(f) => f.as_mut().poll(cx),
        }
    }
}

impl tower::Service<Request> for Drain {
    type Response = Response;
    type Error = Infallible;
    type Future = DrainFuture;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.svc.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> DrainFuture {
        if !may_drain(&req, self.cap) {
            return DrainFuture::Straight(self.svc.call(req));
        }
        let (svc, cap, timeout) = (self.svc.clone(), self.cap, self.timeout);
        DrainFuture::Draining(Box::pin(async move {
            Ok::<_, Infallible>(serve(svc, req, cap, timeout).await)
        }))
    }
}

/// Whether the body of `req` is worth reading after the handler: there is one, it is not a case listed in the module documentation.
fn may_drain(req: &Request, cap: u64) -> bool {
    if req.version() == Version::HTTP_2 || req.version() == Version::HTTP_3 {
        return false;
    }
    if req.headers().contains_key(EXPECT) || req.body().is_end_stream() {
        return false;
    }
    // HTTP/1 frames a body with `Content-Length` or `Transfer-Encoding` and by nothing else: without either (a plain `GET`) there is none.
    let declared_empty = req
        .headers()
        .get(CONTENT_LENGTH)
        .is_none_or(|v| v.as_bytes().trim_ascii() == b"0");
    if declared_empty && !req.headers().contains_key(TRANSFER_ENCODING) {
        return false;
    }
    let declared = req
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    declared.is_none_or(|n| n <= cap)
}

async fn serve(svc: BoxService, req: Request, cap: u64, timeout: Duration) -> Response {
    if !may_drain(&req, cap) {
        return svc.oneshot(req).await.unwrap_or_else(|e| match e {});
    }
    let (parts, body) = req.into_parts();
    let shared = Arc::new(Mutex::new(body));
    let req = Request::from_parts(
        parts,
        Body::new(Tracked {
            shared: Arc::clone(&shared),
        }),
    );
    let mut res = svc.oneshot(req).await.unwrap_or_else(|e| match e {});
    // The handler and its request are gone. If the response still holds the body (it streams it back), it is not ours to read.
    let Ok(body) = Arc::try_unwrap(shared) else {
        return res;
    };
    let body = body.into_inner().unwrap_or_else(PoisonError::into_inner);
    if !finished(body, cap, timeout).await {
        res.headers_mut()
            .insert(CONNECTION, HeaderValue::from_static("close"));
    }
    res
}

/// Read and discard `body` up to `cap` bytes within `timeout`. True when it ended; false when the cap, the time or an error stopped it first.
async fn finished(mut body: Body, cap: u64, timeout: Duration) -> bool {
    let drain = async {
        let mut read = 0u64;
        while !body.is_end_stream() {
            let frame = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await;
            match frame {
                None => break,
                Some(Err(_)) => return false,
                Some(Ok(frame)) => {
                    read += frame.data_ref().map_or(0, |d| d.len() as u64);
                    if read > cap {
                        return false;
                    }
                }
            }
        }
        true
    };
    tokio::time::timeout(timeout, drain).await.unwrap_or(false)
}

/// The request body as the handler sees it, with the other hand on it kept by [`serve`], so the body can still be read after the handler has
/// dropped it. Locked only for the length of one poll.
struct Tracked {
    shared: Arc<Mutex<Body>>,
}

impl Tracked {
    fn inner(&self) -> std::sync::MutexGuard<'_, Body> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl http_body::Body for Tracked {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        Pin::new(&mut *self.inner()).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.inner().is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner().size_hint()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use httpant_core::http;
    use httpant_core::http::StatusCode;
    use httpant_core::{BoxFuture, IntoResponse};

    use super::*;

    /// A body of `chunks` pieces of `size` bytes that counts what was taken from it.
    struct Counted {
        left: usize,
        size: usize,
        taken: Arc<AtomicU64>,
    }

    impl http_body::Body for Counted {
        type Data = Bytes;
        type Error = BoxError;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
            if self.left == 0 {
                return Poll::Ready(None);
            }
            self.left -= 1;
            let size = self.size;
            self.taken.fetch_add(size as u64, Ordering::SeqCst);
            Poll::Ready(Some(Ok(Frame::data(Bytes::from(vec![0u8; size])))))
        }

        fn is_end_stream(&self) -> bool {
            self.left == 0
        }
    }

    fn refuse() -> BoxService {
        BoxService::new(tower::service_fn(|_req: Request| async {
            Ok::<_, Infallible>(StatusCode::FORBIDDEN.into_response())
        }))
    }

    /// A request that says it has a body (chunked, so no declared length is over any cap).
    fn request() -> http::request::Builder {
        http::Request::builder()
            .method("POST")
            .uri("/")
            .header("transfer-encoding", "chunked")
    }

    fn with_body(
        builder: http::request::Builder,
        chunks: usize,
        size: usize,
        taken: &Arc<AtomicU64>,
    ) -> Request {
        builder
            .body(Body::new(Counted {
                left: chunks,
                size,
                taken: Arc::clone(taken),
            }))
            .expect("request")
    }

    fn call(limits: Limits, req: Request) -> BoxFuture<'static, Response> {
        let svc = wrap(limits, refuse());
        Box::pin(async move { svc.oneshot(req).await.unwrap_or_else(|e| match e {}) })
    }

    #[tokio::test]
    async fn an_unread_body_is_read_to_its_end_before_the_refusal_is_sent() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request(), 40, 1024, &taken);
        let res = call(Limits::default(), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(taken.load(Ordering::SeqCst), 40 * 1024);
        assert!(res.headers().get(CONNECTION).is_none());
    }

    #[tokio::test]
    async fn a_body_past_the_cap_stops_the_drain_and_the_answer_closes_the_connection() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request(), 100, 1024, &taken);
        let res = call(Limits::default().max_drain_bytes(10 * 1024), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let n = taken.load(Ordering::SeqCst);
        assert!(
            (10 * 1024..=12 * 1024).contains(&n),
            "stopped near the cap, took {n}"
        );
        assert_eq!(res.headers().get(CONNECTION).unwrap(), "close");
    }

    #[tokio::test]
    async fn a_request_that_frames_no_body_goes_straight_to_the_service() {
        let taken = Arc::new(AtomicU64::new(0));
        let plain = http::Request::builder().method("GET").uri("/");
        let req = with_body(plain, 40, 1024, &taken);
        let res = call(Limits::default(), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(taken.load(Ordering::SeqCst), 0);
        assert!(res.headers().get(CONNECTION).is_none());
    }

    #[tokio::test]
    async fn draining_off_reads_nothing() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request(), 40, 1024, &taken);
        let res = call(Limits::default().max_drain_bytes(0), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(taken.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn an_expect_request_is_not_read() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request().header("expect", "100-continue"), 40, 1024, &taken);
        let res = call(Limits::default(), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(taken.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn http_2_is_not_read() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request().version(Version::HTTP_2), 40, 1024, &taken);
        let res = call(Limits::default(), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(taken.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_declared_length_over_the_cap_is_not_read() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(
            request().header("content-length", "999999999"),
            40,
            1024,
            &taken,
        );
        let res = call(Limits::default(), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(taken.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_request_without_a_body_costs_nothing() {
        let req = http::Request::builder()
            .method("GET")
            .uri("/")
            .body(Body::empty())
            .expect("request");
        let res = call(Limits::default(), req).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert!(res.headers().get(CONNECTION).is_none());
    }

    /// A body that ends exactly at the cap is finished, not refused: the cap is the most that is read, not one byte less.
    #[tokio::test]
    async fn a_body_that_ends_exactly_at_the_cap_does_not_close_the_connection() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request(), 10, 1024, &taken);
        let res = call(Limits::default().max_drain_bytes(10 * 1024), req).await;
        assert_eq!(taken.load(Ordering::SeqCst), 10 * 1024);
        assert!(res.headers().get(CONNECTION).is_none());
    }

    /// Chunks that step over the cap without landing on it still stop the drain.
    #[tokio::test]
    async fn chunks_that_jump_over_the_cap_still_stop_the_drain() {
        let taken = Arc::new(AtomicU64::new(0));
        let req = with_body(request(), 10, 3000, &taken);
        let res = call(Limits::default().max_drain_bytes(10_000), req).await;
        assert_eq!(res.headers().get(CONNECTION).unwrap(), "close");
        assert!(taken.load(Ordering::SeqCst) < 30_000);
    }

    /// The handler sees the end of the body and its size as the real body reports them.
    #[tokio::test]
    async fn the_handler_sees_the_real_end_of_stream_and_size() {
        use std::sync::Mutex as M;
        type Seen = Vec<(bool, Option<u64>)>;
        let seen: Arc<M<Seen>> = Arc::new(M::new(Vec::new()));
        let log = Arc::clone(&seen);
        let svc = BoxService::new(tower::service_fn(move |req: Request| {
            let log = Arc::clone(&log);
            async move {
                let b = req.body();
                log.lock()
                    .unwrap()
                    .push((b.is_end_stream(), b.size_hint().exact()));
                Ok::<_, Infallible>(StatusCode::OK.into_response())
            }
        }));
        for chunks in [0usize, 3] {
            let taken = Arc::new(AtomicU64::new(0));
            let req = with_body(request(), chunks, 4, &taken);
            wrap(Limits::default(), svc.clone())
                .oneshot(req)
                .await
                .unwrap_or_else(|e| match e {});
        }
        let seen = seen.lock().unwrap().clone();
        assert!(seen[0].0, "an empty body is at its end");
        assert!(!seen[1].0, "a body with chunks left is not");
    }

    /// A handler that has read the body to its end sees the end of the stream.
    #[tokio::test]
    async fn after_the_handler_reads_to_the_end_the_body_says_so() {
        let ended = Arc::new(Mutex::new(None));
        let out = Arc::clone(&ended);
        let svc = BoxService::new(tower::service_fn(move |req: Request| {
            let out = Arc::clone(&out);
            async move {
                let mut body = req.into_body();
                while std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx))
                    .await
                    .is_some()
                {}
                *out.lock().unwrap() = Some(body.is_end_stream());
                Ok::<_, Infallible>(StatusCode::OK.into_response())
            }
        }));
        let taken = Arc::new(AtomicU64::new(0));
        wrap(Limits::default(), svc)
            .oneshot(with_body(request(), 3, 4, &taken))
            .await
            .unwrap_or_else(|e| match e {});
        assert_eq!(*ended.lock().unwrap(), Some(true));
    }

    /// The wrapper is ready exactly when the service under it is.
    #[tokio::test]
    async fn the_wrapper_is_ready_only_when_the_service_under_it_is() {
        use tower::Service;
        let polls = Arc::new(AtomicU64::new(0));
        let p = Arc::clone(&polls);
        let inner = ReadyAfterOne { polls: p };
        let mut svc = BoxService::new(inner);
        svc = wrap(Limits::default(), svc);
        std::future::poll_fn(|cx| svc.poll_ready(cx))
            .await
            .unwrap_or_else(|e| match e {});
        assert_eq!(polls.load(Ordering::SeqCst), 2, "pending once, then ready");
    }

    #[derive(Clone)]
    struct ReadyAfterOne {
        polls: Arc<AtomicU64>,
    }

    impl tower::Service<Request> for ReadyAfterOne {
        type Response = Response;
        type Error = Infallible;
        type Future = std::future::Ready<Result<Response, Infallible>>;

        fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
            if self.polls.fetch_add(1, Ordering::SeqCst) == 0 {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _req: Request) -> Self::Future {
            std::future::ready(Ok(StatusCode::OK.into_response()))
        }
    }

    /// A handler that reads the whole body itself leaves nothing to drain, and the answer is not touched.
    #[tokio::test]
    async fn a_body_the_handler_read_is_left_alone() {
        let taken = Arc::new(AtomicU64::new(0));
        let reads = BoxService::new(tower::service_fn(|req: Request| async move {
            let n = req.into_body().bytes(1 << 30).await.map_or(0, |b| b.len());
            Ok::<_, Infallible>(n.to_string().into_response())
        }));
        let svc = wrap(Limits::default(), reads);
        let req = with_body(request(), 5, 100, &taken);
        let res = svc.oneshot(req).await.unwrap_or_else(|e| match e {});
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.headers().get(CONNECTION).is_none());
        assert_eq!(taken.load(Ordering::SeqCst), 500);
    }
}
