# Running HTTPAnt in production

Every `rust` block on this page is compiled and run by `cargo test` in the repository (the TLS one when the `tls` and `https` features are on,
which CI does), except where a block says it is only compiled. Each is a whole program; copy one and change it.

Your `Cargo.toml` needs `httpant`, `tokio` (features `macros`, `rt-multi-thread`) and, for the blocks that use them, `serde` (`derive`), `tower`
and tokio's `signal` feature.

## Routes, extractors and request bodies

A path is made of literal segments, `:name` (one non-empty segment) and a final `*name` (the rest of the path). Matching is exact: `/a` and `/a/`
are different paths. A known path with the wrong method answers `405` with `Allow`; an unknown path answers `404`.

A handler is an async function or closure that takes nothing, the whole [`Request`](crate::Request), or one to four extractors
([`Path`](crate::Path), [`Query`](crate::Query), [`Headers`](crate::Headers), [`State`](crate::State), [`PathParams`](crate::PathParams),
`HeaderMap`, or your own [`FromRequest`](crate::FromRequest)). A value that does not fit its type is answered `400` before the handler runs. The last
argument may instead read the body: [`Json`](crate::Json), [`Form`](crate::Form), [`BodyText`](crate::BodyText), [`BodyBytes`](crate::BodyBytes) or
the unread [`Body`](crate::Body). Extractors cannot be mixed with `Request`. Shared state is a `State` or whatever the closure captures.

```rust
use std::sync::Arc;

use httpant::{Client, Path, PathParams, Query, Request, Server};

#[derive(serde::Deserialize)]
struct Item {
    id: u32,
}

#[derive(serde::Deserialize)]
struct Page {
    page: Option<u32>,
}

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let name = Arc::new(String::from("shop"));
    let server = Server::new()
        .get("/items/:id", |Path(item): Path<Item>, Query(q): Query<Page>| async move {
            format!("item {} page {}", item.id, q.page.unwrap_or(1))
        })
        .get("/files/*path", |params: PathParams| async move {
            params.get("path").unwrap_or("").to_owned()
        })
        .get("/name", move || {
            let name = Arc::clone(&name);
            async move { name.as_str().to_owned() }
        })
        .post("/echo", |req: Request| async move {
            // Read the body with a limit of your own; over it, the error answers 413.
            req.into_body().text(64 * 1024).await
        })
        .delete("/items/:id", |Path(item): Path<Item>| async move {
            format!("deleted {}", item.id)
        })
        .bind("127.0.0.1:0")
        .await?;
    let base = format!("http://{}", server.addr());
    let client = Client::new();

    let text = client.get(format!("{base}/items/7?page=2")).send().await?.text().await?;
    assert_eq!(text, "item 7 page 2");
    assert_eq!(client.get(format!("{base}/items/seven")).send().await?.status(), 400);
    let text = client.get(format!("{base}/files/a/b.txt")).send().await?.text().await?;
    assert_eq!(text, "a/b.txt");
    assert_eq!(client.get(format!("{base}/name")).send().await?.text().await?, "shop");
    let echoed = client.post(format!("{base}/echo")).body("hi").send().await?;
    assert_eq!(echoed.text().await?, "hi");
    // `put`, `patch` and `delete` have helpers like `get` and `post`; `route(method, ..)` takes any method.
    let deleted = client.delete(format!("{base}/items/7")).send().await?;
    assert_eq!(deleted.text().await?, "deleted 7");
    assert_eq!(client.post(format!("{base}/name")).send().await?.status(), 405);
    server.shutdown().await
}
```

## JSON, headers and status

[`Json<T>`](crate::Json) reads a JSON body: `415` without a JSON `Content-Type`, `413` over the limit (2 MiB, or `Json<T, 65536>` for another),
`400` for a body that is not JSON, `422` for JSON that does not fit `T`. [`Form<T>`](crate::Form) does the same for an HTML form.
[`Headers<T>`](crate::Headers) reads named headers and [`State<T>`](crate::State) a value given to the server once. To write JSON, use
`serde_json` (add it to your `Cargo.toml`) and set the content type. On the client,
`header` adds a request header, and the response has `status()` and `headers()`; a status such as `404` is a response, not an `Err`.

```rust
use httpant::http::{StatusCode, header::CONTENT_TYPE};
use httpant::{Client, Headers, IntoResponse, Json, Response, Server, State};

#[derive(serde::Deserialize)]
struct Greeting {
    name: String,
}

#[derive(serde::Deserialize)]
struct Caller {
    #[serde(rename = "x-caller")]
    caller: Option<String>,
}

#[derive(Clone)]
struct Word(&'static str);

// The extractor that reads the body comes last.
async fn greet(State(word): State<Word>, Headers(h): Headers<Caller>, Json(greeting): Json<Greeting>) -> Response {
    let from = h.caller.unwrap_or_else(|| "nobody".to_owned());
    let body = serde_json::json!({ word.0: greeting.name, "from": from });
    let mut response = body.to_string().into_response();
    response.headers_mut().insert(CONTENT_TYPE, "application/json".parse().expect("a valid value"));
    response
}

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new().state(Word("hello")).post("/greet", greet).bind("127.0.0.1:0").await?;
    let url = format!("http://{}/greet", server.addr());
    let client = Client::new();

    let reply = client
        .post(&url)
        .header("content-type", "application/json")
        .body(r#"{"name":"ada"}"#)
        .send()
        .await?;
    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(reply.headers()[CONTENT_TYPE], "application/json");
    assert_eq!(reply.text().await?, r#"{"from":"nobody","hello":"ada"}"#);

    let refused = client.post(&url).body("not json").send().await?;
    assert_eq!(refused.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    server.shutdown().await
}
```

## Errors

A handler may return `Result<T, E>` where both are [`IntoResponse`](crate::IntoResponse). Give your error type the status and the words the
client should see, and keep the detail for your own log. `httpant::Error` already does this: it answers with the status's standard reason and
never puts its message in the body. A handler that panics is answered `500`.

```rust
use httpant::http::StatusCode;
use httpant::{Client, IntoResponse, Path, Response, Server};

enum AppError {
    NotFound,
    Database(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "no such user").into_response(),
            AppError::Database(detail) => {
                eprintln!("database: {detail}");
                (StatusCode::INTERNAL_SERVER_ERROR, "try again later").into_response()
            }
        }
    }
}

#[derive(serde::Deserialize)]
struct User {
    id: u32,
}

async fn user(Path(user): Path<User>) -> Result<String, AppError> {
    match user.id {
        1 => Ok("ada".to_owned()),
        2 => Err(AppError::Database("connection refused at 10.0.0.7".to_owned())),
        _ => Err(AppError::NotFound),
    }
}

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new().get("/users/:id", user).bind("127.0.0.1:0").await?;
    let base = format!("http://{}/users", server.addr());
    let client = Client::new();
    assert_eq!(client.get(format!("{base}/1")).send().await?.text().await?, "ada");
    assert_eq!(client.get(format!("{base}/3")).send().await?.status(), 404);
    let failed = client.get(format!("{base}/2")).send().await?;
    assert_eq!(failed.status(), 500);
    assert_eq!(failed.text().await?, "try again later");
    server.shutdown().await
}
```

## Shutting down on a signal

[`RunningServer::shutdown`](crate::RunningServer::shutdown) stops accepting, lets requests in flight finish and returns. After the grace period
(30 s unless you set [`shutdown_grace`](crate::Server::shutdown_grace)) what is still running is ended with `503`. Set the grace below the time
your process manager waits before it kills the process.

This block is only compiled, because it waits for a signal. On Unix a process manager usually sends `SIGTERM`, so wait for that as well.

```rust,no_run
use std::time::Duration;

use httpant::Server;

async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).expect("install the SIGTERM handler");
        tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await.expect("install the Ctrl-C handler");
}

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new()
        .get("/", || async { "hello" })
        .shutdown_grace(Duration::from_secs(20))
        .bind("0.0.0.0:8080")
        .await?;
    stop_signal().await;
    server.shutdown().await
}
```

## Layers (middleware)

[`Server::layer`](crate::Server::layer) takes a Tower layer. The layers wrap the whole router, wherever in the builder chain you call it: routes
added afterwards and the `404` / `405` answers go through them too. The last layer added sees the request first. HTTPAnt's limits run before any
layer. To leave a route outside a check, the layer has to look at the path itself.

```rust
use std::convert::Infallible;

use httpant::http::StatusCode;
use httpant::{BoxService, Client, IntoResponse, Request, Server};
use tower::ServiceExt;

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let require_key = tower::layer::layer_fn(|inner: BoxService| {
        tower::service_fn(move |req: Request| {
            let inner = inner.clone();
            async move {
                // A real check compares secrets in constant time.
                if req.headers().get("x-api-key").is_some_and(|v| v == "let-me-in") {
                    inner.oneshot(req).await
                } else {
                    Ok::<_, Infallible>(StatusCode::UNAUTHORIZED.into_response())
                }
            }
        })
    });
    let server = Server::new()
        .layer(require_key)
        .get("/added-after-the-layer", || async { "secret" })
        .bind("127.0.0.1:0")
        .await?;
    let url = format!("http://{}/added-after-the-layer", server.addr());
    let client = Client::new();
    assert_eq!(client.get(&url).send().await?.status(), 401);
    let unknown = format!("http://{}/no-such-route", server.addr());
    assert_eq!(client.get(unknown).send().await?.status(), 401);
    let allowed = client.get(&url).header("x-api-key", "let-me-in").send().await?;
    assert_eq!(allowed.text().await?, "secret");
    server.shutdown().await
}
```

## Limits, proxies, events and settings

The defaults are listed on [`Limits`](crate::server::Limits), including which of them an adapter cannot enforce. There is no limit on how long a
handler runs unless you add one: `TimeoutLayer` from `tower-http`, through `.layer()`, bounds the time until the response head (not a body
that is still streaming). Its trace, CORS and compression layers apply the same way. Behind a proxy or load balancer, list it in
[`TrustedProxies`](crate::server::TrustedProxies), or every client appears to be the proxy. Register
[`on_event`](crate::Server::on_event) so that failed accepts and handler panics reach your log. [`ServerSettings`](crate::server::ServerSettings)
carries the adapter, address, grace and limits from a configuration file;
[`Server::adapter_id`](crate::Server::adapter_id) says which adapter you got.

```rust
use httpant::server::{Limits, Origin, ServerEvent, TrustedProxies};
use httpant::{Client, Request, Server};

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let proxies = TrustedProxies::none().parse("127.0.0.1").expect("a valid address");
    let server = Server::new()
        .limits(Limits::default().max_body_bytes(16))
        .trusted_proxies(proxies)
        .on_event(|event: &ServerEvent| eprintln!("server event: {event:?}"))
        .post("/who", |req: Request| async move {
            req.extensions().get::<Origin>().map(|o| o.client.to_string()).unwrap_or_default()
        })
        .bind("127.0.0.1:0")
        .await?;
    let url = format!("http://{}/who", server.addr());
    let client = Client::new();
    let seen = client.post(&url).header("x-forwarded-for", "203.0.113.9").send().await?;
    assert_eq!(seen.text().await?, "203.0.113.9");
    assert_eq!(client.post(&url).body("seventeen bytes!!").send().await?.status(), 413);
    server.shutdown().await
}
```

## TLS and https

With the `tls` feature the server terminates TLS with certificates from a [`CertSource`](crate::server::CertSource), asked once per handshake.
[`FixedCert`](crate::server::FixedCert) serves one certificate; to renew without a restart, write a source that returns the current one. HTTPAnt
does no ACME, storage or renewal. With the `https` feature the client calls `https://` URLs and verifies the certificate.

In production, read the PEM files your certificate tool writes. The block makes a throwaway certificate with `rcgen` so that it can run.

```rust
# #[cfg(all(feature = "tls", feature = "https"))]
use httpant::server::{FixedCert, ServerCert, TlsAcceptor};
# #[cfg(all(feature = "tls", feature = "https"))]
use httpant::{Client, Server};

# #[cfg(all(feature = "tls", feature = "https"))]
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).expect("a test certificate");
    let (chain, key) = (made.cert.pem(), made.signing_key.serialize_pem());

    let cert = ServerCert::from_pem(chain.as_bytes(), key.as_bytes())?;
    let server = Server::new()
        .tls(TlsAcceptor::new(FixedCert::new(cert)))
        .get("/", || async { "over TLS" })
        .bind("127.0.0.1:0")
        .await?;

    // `add_root_pem` is for a private CA or a test certificate; a public certificate needs no builder.
    let client = Client::builder().add_root_pem(chain).build()?;
    let url = format!("https://localhost:{}/", server.addr().port());
    assert_eq!(client.get(url).send().await?.text().await?, "over TLS");
    server.shutdown().await
}
# #[cfg(not(all(feature = "tls", feature = "https")))]
# fn main() {}
```

## What is not offered

HTTPAnt has no helpers for WebSockets or other protocol upgrades (a handler's `101` answers `500`), multipart forms, static files, cookies,
sessions, authentication, compression, CORS or templates, and no JSON response type (see [JSON, headers and status](#json-headers-and-status)).
