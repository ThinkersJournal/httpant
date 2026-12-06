// SPDX-License-Identifier: MIT OR Apache-2.0
//! More than one `Host` header (ROADMAP row 40). RFC 9112 section 3.2 says a server MUST answer `400` to an HTTP/1.1 request with more than one
//! `Host` field line. Measured at `7eadf7a`: actix-web does; hyper, axum, poem, salvo and warp pass the request on (the handler sees the first), so
//! a proxy that routes on one `Host` and an origin that routes on the other disagree about which site the request is for. The one service every
//! adapter runs answers `400` before routing, so they agree. (HTTP/2 carries no `Host` line, so it never matches there.)

use std::convert::Infallible;

use httpant_core::http::{StatusCode, header::HOST};
use httpant_core::{BoxService, IntoResponse, Request};
use tower::ServiceExt;

/// Wrap `svc` so a request with two or more `Host` header lines is answered `400` and never reaches routing.
pub(crate) fn wrap(svc: BoxService) -> BoxService {
    BoxService::new(tower::service_fn(move |req: Request| {
        let svc = svc.clone();
        async move {
            if req.headers().get_all(HOST).iter().count() > 1 {
                return Ok::<_, Infallible>(StatusCode::BAD_REQUEST.into_response());
            }
            svc.oneshot(req).await
        }
    }))
}
