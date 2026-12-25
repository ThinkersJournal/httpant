// SPDX-License-Identifier: MIT OR Apache-2.0
use bytes::Bytes;
use http::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use http::{HeaderMap, StatusCode};

use crate::{Body, BoxError, Error, Response};

/// Anything that can become a [`Response`].
pub trait IntoResponse {
    /// Convert into a response.
    fn into_response(self) -> Response;
}

/// Put on the `500` that stands for a value that could not be written out, so that a status or headers given around the value are not applied to
/// it: `(StatusCode::CREATED, Json(v))` must not answer `201` when `v` was never sent.
#[derive(Clone)]
pub(crate) struct ConversionFailed;

fn with_type(body: Body, content_type: &'static str) -> Response {
    let mut res = Response::new(body);
    res.headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    res
}

/// A response with any body of bytes: a [`Response`] as it is, any other body wrapped into [`Body`].
impl<B> IntoResponse for http::Response<B>
where
    B: http_body::Body<Data = Bytes> + Send + 'static,
    B::Error: Into<BoxError>,
{
    fn into_response(self) -> Response {
        self.map(Body::new)
    }
}

impl IntoResponse for () {
    fn into_response(self) -> Response {
        Response::new(Body::empty())
    }
}

impl IntoResponse for StatusCode {
    fn into_response(self) -> Response {
        let mut res = Response::new(Body::empty());
        *res.status_mut() = self;
        res
    }
}

impl IntoResponse for &'static str {
    fn into_response(self) -> Response {
        with_type(
            Body::from_bytes(Bytes::from_static(self.as_bytes())),
            "text/plain; charset=utf-8",
        )
    }
}

impl IntoResponse for String {
    fn into_response(self) -> Response {
        with_type(Body::from_bytes(self), "text/plain; charset=utf-8")
    }
}

impl IntoResponse for Bytes {
    fn into_response(self) -> Response {
        with_type(Body::from_bytes(self), "application/octet-stream")
    }
}

impl IntoResponse for Vec<u8> {
    fn into_response(self) -> Response {
        Bytes::from(self).into_response()
    }
}

impl<T: IntoResponse> IntoResponse for (StatusCode, T) {
    fn into_response(self) -> Response {
        let mut res = self.1.into_response();
        if res.extensions().get::<ConversionFailed>().is_none() {
            *res.status_mut() = self.0;
        }
        res
    }
}

/// The headers are set on what `T` becomes: a name given here replaces `T`'s own header of that name (its `content-type`, for one), and a
/// name that is in the map more than once keeps all its values.
impl<T: IntoResponse> IntoResponse for (StatusCode, HeaderMap, T) {
    fn into_response(self) -> Response {
        let (status, headers, body) = self;
        let mut res = (status, body).into_response();
        if res.extensions().get::<ConversionFailed>().is_none() {
            res.headers_mut().extend(headers);
        }
        res
    }
}

/// Like the [`HeaderMap`] form, for a fixed list such as `[(header::LOCATION, HeaderValue::from_static("/new"))]`. A name listed twice is
/// sent twice.
impl<T: IntoResponse, const N: usize> IntoResponse
    for (StatusCode, [(HeaderName, HeaderValue); N], T)
{
    fn into_response(self) -> Response {
        let (status, list, body) = self;
        let mut headers = HeaderMap::new();
        for (name, value) in list {
            headers.append(name, value);
        }
        (status, headers, body).into_response()
    }
}

impl<T: IntoResponse, E: IntoResponse> IntoResponse for Result<T, E> {
    fn into_response(self) -> Response {
        match self {
            Ok(v) => v.into_response(),
            Err(e) => e.into_response(),
        }
    }
}

/// The default error mapper: the status from [`Error::status`] and its canonical reason as the body. Internal detail (the message, a
/// wrapped source error) is never put in the body.
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = self.status();
        (status, status.canonical_reason().unwrap_or("Error")).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn text(res: Response) -> String {
        res.into_body().text(1024).await.unwrap()
    }

    #[tokio::test]
    async fn str_is_200_text_plain() {
        let res = "hello".into_response();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[CONTENT_TYPE], "text/plain; charset=utf-8");
        assert_eq!(text(res).await, "hello");
    }

    #[tokio::test]
    async fn status_with_body_keeps_both() {
        let res = (StatusCode::IM_A_TEAPOT, "short and stout").into_response();
        assert_eq!(res.status().as_u16(), 418);
        assert_eq!(text(res).await, "short and stout");
    }

    #[tokio::test]
    async fn given_headers_replace_the_bodys_own_and_repeats_are_kept() {
        use http::header::SET_COOKIE;
        let res = (
            StatusCode::CREATED,
            [
                (CONTENT_TYPE, HeaderValue::from_static("application/json")),
                (SET_COOKIE, HeaderValue::from_static("a=1")),
                (SET_COOKIE, HeaderValue::from_static("b=2")),
            ],
            "{}",
        )
            .into_response();
        assert_eq!(res.status(), StatusCode::CREATED);
        let types: Vec<_> = res.headers().get_all(CONTENT_TYPE).iter().collect();
        assert_eq!(types, ["application/json"]);
        let cookies: Vec<_> = res.headers().get_all(SET_COOKIE).iter().collect();
        assert_eq!(cookies, ["a=1", "b=2"]);
        assert_eq!(text(res).await, "{}");
    }

    #[tokio::test]
    async fn a_header_map_keeps_the_content_type_it_does_not_name() {
        let mut headers = HeaderMap::new();
        headers.insert("x-id", HeaderValue::from_static("7"));
        let res = (StatusCode::OK, headers, "hi").into_response();
        assert_eq!(res.headers()["x-id"], "7");
        assert_eq!(res.headers()[CONTENT_TYPE], "text/plain; charset=utf-8");
    }

    #[tokio::test]
    async fn bare_status_has_empty_body() {
        let res = StatusCode::SERVICE_UNAVAILABLE.into_response();
        assert_eq!(res.status().as_u16(), 503);
        assert_eq!(text(res).await, "");
    }

    #[tokio::test]
    async fn bytes_are_not_reinterpreted_as_text() {
        let res = vec![0xffu8, 0x00, 0xfe].into_response();
        assert_eq!(res.headers()[CONTENT_TYPE], "application/octet-stream");
        assert_eq!(
            res.into_body().bytes(8).await.unwrap().as_ref(),
            &[0xff, 0x00, 0xfe]
        );
    }

    #[tokio::test]
    async fn result_maps_either_arm() {
        let ok: Result<&'static str, Error> = Ok("fine");
        assert_eq!(text(ok.into_response()).await, "fine");
        let err: Result<&'static str, Error> = Err(Error::BodyTooLarge { limit: 1 });
        let res = err.into_response();
        assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn default_error_mapper_leaks_no_internal_detail() {
        let secret = "db password hunter2 at 10.0.0.7";
        let res = Error::Body(secret.into()).into_response();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let body = text(res).await;
        assert_eq!(body, "Bad Request");
        assert!(!body.contains("hunter2"));
    }

    /// One of every variant. The `match` below has no wildcard, so adding a variant to `Error` stops this test compiling until the new one is
    /// listed here and so held to the README's "every `httpant::Error` prints as a sentence that ends with what to do next".
    fn every_variant() -> Vec<Error> {
        let all = vec![
            Error::BodyTooLarge { limit: 1 },
            Error::BodyTimeout {
                idle: std::time::Duration::from_secs(1),
            },
            Error::ConnectionLimitTooHigh {
                wanted: 1,
                needed: 2,
                available: 1,
            },
            Error::Body("x".into()),
            Error::NotUtf8,
            Error::Io(std::io::Error::other("x")),
            Error::UnknownAdapter {
                id: "x".into(),
                available: vec!["hyper"],
            },
            Error::AdapterNotCompiledIn {
                id: "rocket".into(),
            },
            Error::InvalidUrl {
                url: "x".into(),
                reason: "y",
            },
            Error::InvalidHeader { name: "x".into() },
            Error::UnsupportedScheme {
                scheme: "ftp".into(),
                adapter: "x",
            },
            Error::TlsNotSupported { adapter: "x" },
            Error::H2cNotSupported { adapter: "x" },
            Error::LocalHandlersNotSupported { adapter: "x" },
            Error::SchemeNotCompiledIn {
                scheme: "https".into(),
                feature: "https",
            },
            Error::PrivateAddress {
                address: std::net::Ipv4Addr::LOCALHOST.into(),
            },
            Error::TlsHandshake("x".into()),
            Error::Tls("x".into()),
            Error::Proxy("x".into()),
            Error::Redirect("x".into()),
            Error::Timeout(std::time::Duration::from_secs(1)),
            Error::ConnectTimeout(std::time::Duration::from_secs(1)),
            Error::ReadTimeout(std::time::Duration::from_secs(1)),
            Error::Request("x".into()),
            Error::JsonEncode("x".into()),
            Error::NotJson {
                content_type: "text/html".into(),
            },
            Error::InvalidJson {
                reason: "syntax error at line 1 column 1".into(),
            },
        ];
        // Exhaustive on purpose: no `_` arm.
        for e in &all {
            match e {
                Error::BodyTooLarge { .. }
                | Error::BodyTimeout { .. }
                | Error::ConnectionLimitTooHigh { .. }
                | Error::Body(_)
                | Error::NotUtf8
                | Error::Io(_)
                | Error::UnknownAdapter { .. }
                | Error::AdapterNotCompiledIn { .. }
                | Error::InvalidUrl { .. }
                | Error::InvalidHeader { .. }
                | Error::UnsupportedScheme { .. }
                | Error::TlsNotSupported { .. }
                | Error::H2cNotSupported { .. }
                | Error::LocalHandlersNotSupported { .. }
                | Error::SchemeNotCompiledIn { .. }
                | Error::PrivateAddress { .. }
                | Error::TlsHandshake(_)
                | Error::Tls(_)
                | Error::Proxy(_)
                | Error::Redirect(_)
                | Error::Timeout(_)
                | Error::ConnectTimeout(_)
                | Error::ReadTimeout(_)
                | Error::Request(_)
                | Error::JsonEncode(_)
                | Error::NotJson { .. }
                | Error::InvalidJson { .. } => {}
            }
        }
        all
    }

    #[test]
    fn every_error_variant_has_a_status_and_ends_with_advice() {
        // The last clause (after the last `; ` or `: `) must open with an action. These are the verbs the messages use.
        const ACTIONS: &[&str] = &[
            "raise",
            "use",
            "enable",
            "check",
            "read",
            "send",
            "ask",
            "leave",
            "treat",
            "lower",
            "fetch",
            "remove",
            "stream",
            "adjust",
            "write",
            "build",
            "terminate",
        ];
        for e in every_variant() {
            assert!(
                e.status().is_client_error() || e.status().is_server_error(),
                "{e:?}"
            );
            let text = e.to_string();
            // A clause break is `; ` or `: ` (the `://` in a URL is not one).
            let cut = [text.rfind("; "), text.rfind(": ")]
                .into_iter()
                .flatten()
                .max();
            let last = cut.map_or(text.as_str(), |i| &text[i + 2..]);
            assert!(
                ACTIONS.iter().any(|a| last.starts_with(a)),
                "{e:?} does not end with what to do next: {text}"
            );
        }
        assert_eq!(
            Error::AdapterNotCompiledIn {
                id: "rocket".into()
            }
            .to_string(),
            "adapter `rocket` is not compiled in: enable the `rocket` feature"
        );
    }

    /// README "A handler returns `()`, a `StatusCode`, a `&'static str`, a `String`, `Bytes`, a `Vec<u8>`, a `Response`, `(StatusCode, T)`,
    /// `(StatusCode, headers, T)` or a `Result<T, E>` of these": each one, with the status and body it gives. (`(StatusCode, headers, T)`
    /// is `given_headers_replace_the_bodys_own_and_repeats_are_kept`.)
    #[tokio::test]
    async fn every_return_type_the_readme_lists_becomes_the_response_it_says() {
        let unit = ().into_response();
        assert_eq!(unit.status(), StatusCode::OK);
        assert_eq!(text(unit).await, "");

        let status = StatusCode::NO_CONTENT.into_response();
        assert_eq!(status.status(), StatusCode::NO_CONTENT);

        let s = "static".into_response();
        assert_eq!(
            (s.status(), text(s).await),
            (StatusCode::OK, "static".to_owned())
        );

        let owned = String::from("owned").into_response();
        assert_eq!(
            (owned.status(), text(owned).await),
            (StatusCode::OK, "owned".to_owned())
        );

        let bytes = Bytes::from_static(b"raw").into_response();
        assert_eq!(bytes.status(), StatusCode::OK);
        assert_eq!(bytes.headers()[CONTENT_TYPE], "application/octet-stream");
        assert_eq!(text(bytes).await, "raw");

        let vec = b"vec".to_vec().into_response();
        assert_eq!(vec.headers()[CONTENT_TYPE], "application/octet-stream");
        assert_eq!(text(vec).await, "vec");

        let mut made = Response::new(Body::from_bytes("made"));
        *made.status_mut() = StatusCode::ACCEPTED;
        let made = made.into_response();
        assert_eq!(
            (made.status(), text(made).await),
            (StatusCode::ACCEPTED, "made".to_owned())
        );

        let pair = (StatusCode::CREATED, "pair").into_response();
        assert_eq!(
            (pair.status(), text(pair).await),
            (StatusCode::CREATED, "pair".to_owned())
        );

        let ok: Result<&'static str, StatusCode> = Ok("fine");
        let ok = ok.into_response();
        assert_eq!(
            (ok.status(), text(ok).await),
            (StatusCode::OK, "fine".to_owned())
        );
        let err: Result<&'static str, StatusCode> = Err(StatusCode::IM_A_TEAPOT);
        assert_eq!(err.into_response().status(), StatusCode::IM_A_TEAPOT);
    }
}
