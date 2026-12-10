// SPDX-License-Identifier: MIT OR Apache-2.0
use std::future::Future;

use crate::extract::Extracted;
use crate::{BoxFuture, FromBody, FromRequest, IntoResponse, Request, Response};

#[doc(hidden)]
pub struct NoArgs;
#[doc(hidden)]
pub struct WithRequest;
#[doc(hidden)]
pub struct WithBody<T>(std::marker::PhantomData<fn() -> T>);

/// An async function (or closure) that answers a request and returns anything [`IntoResponse`]. It takes nothing, the [`Request`], or from one
/// to four extractors ([`Path`](crate::Path), [`Query`](crate::Query), [`Headers`](crate::Headers), [`State`](crate::State),
/// [`PathParams`](crate::PathParams), or your own [`FromRequest`]), the last of which may instead read the body ([`FromBody`], for example
/// [`Json`](crate::Json) or [`Form`](crate::Form)). They are built before the handler runs; one that fails is answered instead, and the handler does not run. Path parameters are also in the
/// request's extensions as [`PathParams`](crate::PathParams).
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used as a handler",
    label = "not a handler",
    note = "a handler is an `async` function or closure that is `Clone + Send + Sync + 'static`, whose future is `Send`",
    note = "it takes nothing, the `Request`, or one to four extractors (`FromRequest`), of which only the last may read the body (`FromBody`, such as `Json`)",
    note = "its return type must be `IntoResponse`: for example `&'static str`, `String`, `StatusCode`, `(StatusCode, T)`, `(StatusCode, HeaderMap, T)`, `Response` or a `Result` of these"
)]
pub trait Handler<Marker>: Clone + Send + Sync + 'static {
    /// Run the handler.
    fn call(self, req: Request) -> BoxFuture<'static, Response>;
}

impl<F, Fut, R> Handler<NoArgs> for F
where
    F: Fn() -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = R> + Send + 'static,
    R: IntoResponse,
{
    fn call(self, _req: Request) -> BoxFuture<'static, Response> {
        Box::pin(async move { self().await.into_response() })
    }
}

impl<F, Fut, R> Handler<WithRequest> for F
where
    F: Fn(Request) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = R> + Send + 'static,
    R: IntoResponse,
{
    fn call(self, req: Request) -> BoxFuture<'static, Response> {
        Box::pin(async move { self(req).await.into_response() })
    }
}

macro_rules! extractors {
    ($($t:ident),+) => {
        #[allow(non_snake_case)]
        impl<F, Fut, R, $($t),+> Handler<Extracted<($($t,)+)>> for F
        where
            F: Fn($($t),+) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = R> + Send + 'static,
            R: IntoResponse,
            $($t: FromRequest),+
        {
            fn call(self, req: Request) -> BoxFuture<'static, Response> {
                Box::pin(async move {
                    $(let $t = match $t::from_request(&req) {
                        Ok(v) => v,
                        Err(res) => return *res,
                    };)+
                    drop(req);
                    self($($t),+).await.into_response()
                })
            }
        }
    };
}

macro_rules! body_extractors {
    ($($t:ident),*) => {
        #[allow(non_snake_case)]
        impl<F, Fut, R, B, $($t),*> Handler<WithBody<($($t,)* B,)>> for F
        where
            F: Fn($($t,)* B) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = R> + Send + 'static,
            R: IntoResponse,
            B: FromBody,
            $($t: FromRequest),*
        {
            fn call(self, req: Request) -> BoxFuture<'static, Response> {
                Box::pin(async move {
                    $(let $t = match $t::from_request(&req) {
                        Ok(v) => v,
                        Err(res) => return *res,
                    };)*
                    // The body is read last, so a request the other arguments refuse is answered without waiting for it.
                    let body = match B::from_body(req).await {
                        Ok(v) => v,
                        Err(res) => return *res,
                    };
                    self($($t,)* body).await.into_response()
                })
            }
        }
    };
}

body_extractors!();
body_extractors!(T1);
body_extractors!(T1, T2);
body_extractors!(T1, T2, T3);

extractors!(T1);
extractors!(T1, T2);
extractors!(T1, T2, T3);
extractors!(T1, T2, T3, T4);
