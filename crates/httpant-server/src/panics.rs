// SPDX-License-Identifier: MIT OR Apache-2.0
//! A handler that panics (ROADMAP row 27): the answer is `500` with no body, on every adapter.
//!
//! Left to the web library, a panic ends the connection (or worse) and the client sees no answer at all. The one service every adapter runs
//! catches the unwind instead; the panic hook still runs, so the message is reported as any panic is. It covers the handler and the layers
//! put around routes with `.layer()`. It does not cover a panic while a response body is being streamed (the head has gone already), and it
//! cannot cover a build with `panic = "abort"`.

use std::convert::Infallible;
use std::future::poll_fn;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::task::Poll;

use httpant_core::http::StatusCode;
use httpant_core::{BoxFuture, BoxService, IntoResponse, Request, Response};
use tower::ServiceExt;

use crate::ServerEvent;
use crate::events::Events;

/// Wrap `svc` so a panic becomes `500`. `pass` turns it off (conformance mutant only).
pub(crate) fn wrap(pass: bool, events: Events, svc: BoxService) -> BoxService {
    if pass {
        return svc;
    }
    BoxService::new(tower::service_fn(move |req: Request| {
        let svc = svc.clone();
        let events = events.clone();
        let method = req.method().as_str().to_owned();
        let path = printable(req.uri().path());
        let mut run: BoxFuture<'static, Response> = Box::pin(async move {
            svc.oneshot(req)
                .await
                .unwrap_or_else(|e: Infallible| match e {})
        });
        async move {
            let res = poll_fn(|cx| {
                // Unwind safety: the future is not polled again after it panicked, only dropped.
                match catch_unwind(AssertUnwindSafe(|| run.as_mut().poll(cx))) {
                    Ok(poll) => poll,
                    Err(_) => {
                        events.emit(&ServerEvent::HandlerPanicked {
                            method: method.clone(),
                            path: path.clone(),
                        });
                        Poll::Ready(StatusCode::INTERNAL_SERVER_ERROR.into_response())
                    }
                }
            })
            .await;
            Ok::<_, Infallible>(res)
        }
    }))
}

/// A client-supplied path made safe to write into a log line.
fn printable(path: &str) -> String {
    path.bytes()
        .take(256)
        .map(|b| {
            if b.is_ascii_graphic() {
                char::from(b)
            } else {
                '?'
            }
        })
        .collect()
}
