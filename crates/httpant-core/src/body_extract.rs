// SPDX-License-Identifier: MIT OR Apache-2.0
//! Extractors that read the request body: the last argument of a handler, at most one. [`Json`] is also a response.
//!
//! ```
//! # use httpant_core::{Form, Json, Router};
//! #[derive(serde::Deserialize)]
//! struct Greeting { name: String }
//!
//! let router = Router::new()
//!     .post("/json", |Json(g): Json<Greeting>| async move { format!("hello {}", g.name) })
//!     // Field names that are not known in advance: take the form as a list of pairs.
//!     .post("/form", |Form(pairs): Form<Vec<(String, String)>>| async move { pairs.len().to_string() })
//!     // A limit of 64 KiB instead of the default.
//!     .post("/small", |Json(g): Json<Greeting, 65536>| async move { g.name });
//! # let _ = router;
//! ```
//!
//! Each reads at most `LIMIT` bytes, by default [`DEFAULT_BODY_LIMIT`]; a longer body is answered `413`. The server's own body limit applies as
//! well, so a `LIMIT` above it changes nothing until the server's limit is raised too. A body that stops arriving is `408`. No refusal repeats
//! what the client sent.
use bytes::Bytes;
use http::StatusCode;
use http::header::{CONTENT_TYPE, HeaderValue};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::extract::{decodes_to_utf8, plain};
use crate::response::ConversionFailed;
use crate::{Body, BoxFuture, DEFAULT_BODY_LIMIT, IntoResponse, Request, Response};

/// Something a handler can take as its **last** argument, built by consuming the request, body included. On failure the `Err` is the response
/// sent instead of running the handler.
pub trait FromBody: Sized + Send + 'static {
    /// Build the value from the request, or the response to answer with.
    fn from_body(req: Request) -> BoxFuture<'static, Result<Self, Box<Response>>>;
}

/// The whole body as bytes, at most `LIMIT` of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyBytes<const LIMIT: usize = DEFAULT_BODY_LIMIT>(pub Bytes);

/// The whole body as UTF-8 text, at most `LIMIT` bytes; a body that is not UTF-8 is answered `400`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyText<const LIMIT: usize = DEFAULT_BODY_LIMIT>(pub String);

/// A JSON body as a value of type `T`: an argument that reads the request, or a return value that writes the response.
///
/// Returned from a handler, `Json(value)` answers `200` with `value` as `application/json`; `(status, Json(value))` sets another status. A
/// value that cannot be written as JSON (a map whose keys are not strings, a `Serialize` that fails) answers `500`, without the status or
/// headers given around it and without saying why.
///
/// As an argument:
///
/// `415` unless the `Content-Type` is `application/json` (or `application/...+json`), `413` over `LIMIT`, `400` for a body that is not JSON,
/// `422` for JSON that does not fit `T`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Json<T, const LIMIT: usize = DEFAULT_BODY_LIMIT>(pub T);

/// An HTML form body (`application/x-www-form-urlencoded`) as a value of type `T`: a struct, a map, or `Vec<(String, String)>` where the field
/// names are not known in advance or repeat.
///
/// `415` for any other `Content-Type` (`multipart/form-data` included), `413` over `LIMIT`, `400` for bytes that are not UTF-8 once decoded,
/// `422` for fields that do not fit `T`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form<T, const LIMIT: usize = DEFAULT_BODY_LIMIT>(pub T);

/// The body as a stream, unread: the limit is whatever the reader passes to [`Body::bytes`], plus the server's own.
impl FromBody for Body {
    fn from_body(req: Request) -> BoxFuture<'static, Result<Self, Box<Response>>> {
        Box::pin(async move { Ok(req.into_body()) })
    }
}

async fn read(body: Body, limit: usize) -> Result<Bytes, Box<Response>> {
    body.bytes(limit)
        .await
        .map_err(|e| Box::new(e.into_response()))
}

impl<const LIMIT: usize> FromBody for BodyBytes<LIMIT> {
    fn from_body(req: Request) -> BoxFuture<'static, Result<Self, Box<Response>>> {
        Box::pin(async move { read(req.into_body(), LIMIT).await.map(BodyBytes) })
    }
}

impl<const LIMIT: usize> FromBody for BodyText<LIMIT> {
    fn from_body(req: Request) -> BoxFuture<'static, Result<Self, Box<Response>>> {
        Box::pin(async move {
            let bytes = read(req.into_body(), LIMIT).await?;
            String::from_utf8(bytes.into()).map(BodyText).map_err(|_| {
                plain(
                    StatusCode::BAD_REQUEST,
                    "bad request: the body is not valid UTF-8",
                )
            })
        })
    }
}

/// The `Content-Type` without its parameters, in lower case; empty when there is none or it is not text.
fn media_type(req: &Request) -> String {
    req.headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(|v| v.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_json(media: &str) -> bool {
    media == "application/json" || (media.starts_with("application/") && media.ends_with("+json"))
}

impl<T: DeserializeOwned + Send + 'static, const LIMIT: usize> FromBody for Json<T, LIMIT> {
    fn from_body(req: Request) -> BoxFuture<'static, Result<Self, Box<Response>>> {
        Box::pin(async move {
            // Checked before reading. It also means a plain HTML form on another site cannot post to a JSON route.
            if !is_json(&media_type(&req)) {
                return Err(plain(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "unsupported media type: send JSON with `Content-Type: application/json`",
                ));
            }
            let bytes = read(req.into_body(), LIMIT).await?;
            // Syntax first, so that a body that is not JSON is `400` even where `T` would have objected before the parser reached the fault.
            if serde_json::from_slice::<serde::de::IgnoredAny>(&bytes).is_err() {
                return Err(plain(
                    StatusCode::BAD_REQUEST,
                    "bad request: the body is not valid JSON",
                ));
            }
            serde_json::from_slice::<T>(&bytes).map(Json).map_err(|_| {
                plain(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "unprocessable content: the JSON does not have the fields or kinds of value this route expects",
                )
            })
        })
    }
}

// Only for the default `LIMIT`, which means nothing here: with one impl, `Json(value)` needs no type annotation.
impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        match serde_json::to_vec(&self.0) {
            Ok(bytes) => {
                let mut res = Response::new(Body::from(bytes));
                res.headers_mut()
                    .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
                res
            }
            Err(_) => {
                let mut res = *plain(StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error");
                res.extensions_mut().insert(ConversionFailed);
                res
            }
        }
    }
}

impl<T: DeserializeOwned + Send + 'static, const LIMIT: usize> FromBody for Form<T, LIMIT> {
    fn from_body(req: Request) -> BoxFuture<'static, Result<Self, Box<Response>>> {
        Box::pin(async move {
            if media_type(&req) != "application/x-www-form-urlencoded" {
                return Err(plain(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "unsupported media type: send the form as `application/x-www-form-urlencoded`",
                ));
            }
            let bytes = read(req.into_body(), LIMIT).await?;
            // As for `Query`: the form decoder would replace bytes that are not UTF-8, giving the handler a value the client did not send.
            let text = std::str::from_utf8(&bytes)
                .ok()
                .filter(|t| decodes_to_utf8(t))
                .ok_or_else(|| {
                    plain(
                        StatusCode::BAD_REQUEST,
                        "bad request: the form is not valid UTF-8",
                    )
                })?;
            serde_urlencoded::from_str::<T>(text).map(Form).map_err(|_| {
                plain(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "unprocessable content: the form does not have the fields or kinds of value this route expects",
                )
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use http::HeaderMap;
    use serde::Deserialize;
    use tower::ServiceExt;

    use crate::{Body, BodyBytes, BodyText, Form, Headers, Json, Path, Router, State};

    #[derive(Deserialize)]
    struct Greeting {
        name: String,
    }

    #[derive(Deserialize)]
    struct Ids {
        #[serde(rename = "x-request-id")]
        id: u32,
        #[serde(rename = "x-trace")]
        trace: Option<String>,
    }

    #[derive(Clone)]
    struct Prefix(&'static str);

    async fn send(r: &Router, uri: &str, headers: &[(&str, &[u8])], body: &[u8]) -> (u16, String) {
        let mut req = http::Request::builder().method("POST").uri(uri);
        for (name, value) in headers {
            req = req.header(*name, http::HeaderValue::from_bytes(value).unwrap());
        }
        let req = req.body(Body::from(body.to_vec())).unwrap();
        let res = r.clone().into_service().oneshot(req).await.unwrap();
        let status = res.status().as_u16();
        (status, res.into_body().text(4096).await.unwrap())
    }

    const JSON: (&str, &[u8]) = ("content-type", b"application/json");
    const FORM: (&str, &[u8]) = ("content-type", b"application/x-www-form-urlencoded");

    fn router() -> Router {
        Router::new()
            .post("/json", |Json(g): Json<Greeting>| async move { g.name })
            .post(
                "/small",
                |Json(g): Json<Greeting, 16>| async move { g.name },
            )
            .post("/form", |Form(g): Form<Greeting>| async move { g.name })
            .post(
                "/pairs",
                |Form(p): Form<Vec<(String, String)>>| async move { format!("{p:?}") },
            )
            .post("/bytes", |BodyBytes(b): BodyBytes<4>| async move {
                b.len().to_string()
            })
            .post("/text", |t: BodyText| async move { t.0 })
            .post(
                "/stream",
                |b: Body| async move { b.text(64).await.unwrap() },
            )
            .post("/headers", |Headers(h): Headers<Ids>| async move {
                format!("{}|{:?}", h.id, h.trace)
            })
            .post("/map", |h: HeaderMap| async move { h.len().to_string() })
            // State, two other extractors and the body, in one handler.
            .post(
                "/all/:id",
                |State(p): State<Prefix>,
                 Path(m): Path<HashMap<String, String>>,
                 h: HeaderMap,
                 Json(g): Json<Greeting>| async move {
                    format!("{}|{}|{}|{}", p.0, m["id"], h.len(), g.name)
                },
            )
            // The same four extractors in two other orders; only the body is last.
            .post(
                "/order-a/:id",
                |h: HeaderMap,
                 Path(m): Path<HashMap<String, String>>,
                 State(p): State<Prefix>,
                 Json(g): Json<Greeting>| async move {
                    format!("{}|{}|{}|{}", p.0, m["id"], h.len(), g.name)
                },
            )
            .post(
                "/order-b/:id",
                |Path(m): Path<HashMap<String, String>>,
                 State(p): State<Prefix>,
                 h: HeaderMap,
                 Json(g): Json<Greeting>| async move {
                    format!("{}|{}|{}|{}", p.0, m["id"], h.len(), g.name)
                },
            )
            .state(Prefix("s"))
    }

    #[tokio::test]
    async fn json_is_parsed_whatever_the_spelling_of_its_content_type() {
        let r = router();
        for ct in [
            "application/json",
            "Application/JSON; charset=utf-8",
            "application/problem+json",
        ] {
            let got = send(
                &r,
                "/json",
                &[("content-type", ct.as_bytes())],
                br#"{"name":"a"}"#,
            )
            .await;
            assert_eq!(got, (200, "a".to_owned()), "{ct}");
        }
    }

    /// Headers, body, expected status.
    type Refusal = (&'static [(&'static str, &'static [u8])], &'static [u8], u16);

    #[tokio::test]
    async fn json_refusals_have_their_own_statuses_and_do_not_echo_input() {
        let r = router();
        let cases: &[Refusal] = &[
            (&[], br#"{"name":"SECRET"}"#, 415),
            (
                &[("content-type", b"text/plain")],
                br#"{"name":"SECRET"}"#,
                415,
            ),
            (&[JSON], b"{\"name\":\"SECRET\"", 400),
            (&[JSON], b"{\"name\":7,SECRET", 400),
            (&[JSON], b"{\"name\":\"a\"} SECRET", 400),
            (&[JSON], br#"{"other":"SECRET"}"#, 422),
            (&[JSON], br#"{"name":7}"#, 422),
        ];
        for (headers, body, status) in cases {
            let (got, text) = send(&r, "/json", headers, body).await;
            assert_eq!(got, *status, "{}", String::from_utf8_lossy(body));
            assert!(
                !text.contains("SECRET"),
                "the response repeated client input"
            );
        }
    }

    #[tokio::test]
    async fn a_body_over_the_limit_in_the_type_is_413() {
        let r = router();
        assert_eq!(send(&r, "/small", &[JSON], br#"{"name":"a"}"#).await.0, 200);
        assert_eq!(
            send(&r, "/small", &[JSON], br#"{"name":"abcdefgh"}"#)
                .await
                .0,
            413
        );
        assert_eq!(
            send(&r, "/bytes", &[], b"abcd").await,
            (200, "4".to_owned())
        );
        assert_eq!(send(&r, "/bytes", &[], b"abcde").await.0, 413);
    }

    #[tokio::test]
    async fn forms_are_parsed_into_a_struct_or_a_list_of_pairs() {
        let r = router();
        assert_eq!(
            send(&r, "/form", &[FORM], b"name=a+b%21").await,
            (200, "a b!".to_owned())
        );
        assert_eq!(
            send(&r, "/pairs", &[FORM], b"v.x=1&v.x=2&action=save").await,
            (
                200,
                r#"[("v.x", "1"), ("v.x", "2"), ("action", "save")]"#.to_owned()
            )
        );
        assert_eq!(send(&r, "/form", &[JSON], b"name=a").await.0, 415);
        assert_eq!(send(&r, "/form", &[FORM], b"name=%FF").await.0, 400);
        assert_eq!(send(&r, "/form", &[FORM], b"name=\xff").await.0, 400);
        assert_eq!(send(&r, "/form", &[FORM], b"other=1").await.0, 422);
    }

    #[tokio::test]
    async fn json_is_a_response_and_a_failed_one_keeps_nothing_given_around_it() {
        use std::collections::BTreeMap;

        use http::StatusCode;
        use http::header::{CONTENT_TYPE, HeaderValue, LOCATION};

        // No annotation anywhere: returning `Json(value)` has to infer.
        let r = Router::new()
            .post("/ok", || async { Json(vec![1, 2]) })
            .post("/created", || async {
                let at = [(LOCATION, HeaderValue::from_static("/n"))];
                (StatusCode::CREATED, at, Json("made"))
            })
            .post("/bad", || async {
                let at = [(LOCATION, HeaderValue::from_static("/n"))];
                // A map with keys that are not strings cannot be written as JSON.
                (StatusCode::CREATED, at, Json(BTreeMap::from([((1, 2), 3)])))
            })
            .post("/bad-status-only", || async {
                (StatusCode::CREATED, Json(BTreeMap::from([((1, 2), 3)])))
            });
        for (uri, status, content_type, location, body) in [
            ("/ok", 200, "application/json", false, "[1,2]"),
            ("/created", 201, "application/json", true, r#""made""#),
            (
                "/bad",
                500,
                "text/plain; charset=utf-8",
                false,
                "Internal Server Error",
            ),
            (
                "/bad-status-only",
                500,
                "text/plain; charset=utf-8",
                false,
                "Internal Server Error",
            ),
        ] {
            let req = http::Request::post(uri).body(Body::empty()).unwrap();
            let res = r.clone().into_service().oneshot(req).await.unwrap();
            assert_eq!(res.status().as_u16(), status, "{uri}");
            assert_eq!(res.headers()[CONTENT_TYPE], content_type, "{uri}");
            assert_eq!(res.headers().contains_key(LOCATION), location, "{uri}");
            assert_eq!(res.into_body().text(64).await.unwrap(), body, "{uri}");
        }
    }

    #[tokio::test]
    async fn text_and_stream_bodies() {
        let r = router();
        assert_eq!(send(&r, "/text", &[], b"hi").await, (200, "hi".to_owned()));
        assert_eq!(send(&r, "/text", &[], b"\xff").await.0, 400);
        assert_eq!(
            send(&r, "/stream", &[], b"hi").await,
            (200, "hi".to_owned())
        );
    }

    #[tokio::test]
    async fn headers_are_parsed_by_name() {
        let r = router();
        let id: (&str, &[u8]) = ("X-Request-Id", b"7");
        assert_eq!(
            send(&r, "/headers", &[id], b"").await,
            (200, "7|None".to_owned())
        );
        assert_eq!(
            send(
                &r,
                "/headers",
                &[id, ("x-trace", b"t"), ("accept", b"*/*")],
                b""
            )
            .await,
            (200, "7|Some(\"t\")".to_owned())
        );
        // Missing, of the wrong kind, repeated, not UTF-8.
        assert_eq!(send(&r, "/headers", &[], b"").await.0, 400);
        let (status, text) = send(&r, "/headers", &[("x-request-id", b"SECRET")], b"").await;
        assert_eq!(status, 400);
        assert!(!text.contains("SECRET"));
        assert_eq!(send(&r, "/headers", &[id, id], b"").await.0, 400);
        assert_eq!(
            send(&r, "/headers", &[id, ("x-trace", b"\xff")], b"")
                .await
                .0,
            400
        );
        assert_eq!(
            send(&r, "/map", &[id, id], b"").await,
            (200, "2".to_owned())
        );
    }

    #[tokio::test]
    async fn state_reaches_the_handler_next_to_other_extractors() {
        let got = send(&router(), "/all/9", &[JSON], br#"{"name":"n"}"#).await;
        assert_eq!(got, (200, "s|9|1|n".to_owned()));
    }

    #[tokio::test]
    async fn the_order_of_state_path_and_headers_before_the_body_does_not_matter() {
        let want = (200, "s|9|1|n".to_owned());
        for uri in ["/all/9", "/order-a/9", "/order-b/9"] {
            assert_eq!(
                send(&router(), uri, &[JSON], br#"{"name":"n"}"#).await,
                want,
                "{uri}"
            );
        }
    }

    #[tokio::test]
    async fn state_nobody_gave_is_500_and_the_handler_does_not_run() {
        let r = Router::new().post("/", |_s: State<Prefix>| async { "ran" });
        let (status, text) = send(&r, "/", &[], b"").await;
        assert_eq!(status, 500);
        assert!(!text.contains("Prefix") && text != "ran");
    }
}
