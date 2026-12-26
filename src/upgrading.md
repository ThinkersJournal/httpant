# Upgrading

## From `web-server-abstraction` 1.0.x

HTTPAnt replaces that crate. It is a new API with no compatibility layer, because the old types are where the defects were
([what they were](https://github.com/ThinkersJournal/httpant/blob/main/docs/WEB-SERVER-ABSTRACTION-KNOWN-ISSUES.md)). It carries HTTP
serving and calling only: the old `auth`, `database`, `session`, `security`, `static_files`, `ffi`, `monitoring` and middleware modules have no
counterpart here.

| `web-server-abstraction` | `httpant` |
|---|---|
| `WebServer::new()` (axum by default feature) | `Server::new()` (hyper) |
| `WebServer::with_axum_adapter()` and the like | `Server::with_adapter("axum")?` with the cargo feature |
| `with_rocket_adapter()` | none: rocket is not supported |
| `.route(path, HttpMethod::GET, handler)` | `.route(Method::GET, path, handler)` or `.get(path, handler)` |
| `.put(..)`, `.patch(..)`, `.delete(..)` | the same names |
| `.head(..)`, `.options(..)`, `.trace(..)`, `.connect(..)` | `.route(Method::OPTIONS, path, handler)` and the like |
| `.middleware(..)` | [`.layer(..)`](crate::Server::layer) with a Tower layer |
| `server.bind(addr).await?.run().await?` | `let running = server.bind(addr).await?;` then see below |
| handler returns `Result<Response>` | handler returns anything [`IntoResponse`](crate::IntoResponse) |
| `types::{Request, Response, StatusCode, Headers, Body}` | the `http` crate's types and a streaming [`Body`](crate::Body) |
| `req.param("id")` | [`Path`](crate::Path) or [`PathParams`](crate::PathParams) |

Differences that compile and then behave differently:

- **There is no `run()`.** `bind` starts serving in the background and returns. If `main` returns, the program ends. Wait for your stop signal,
  then call `shutdown()` (see [the guide](crate::guide)).
- **The argument order of `route` changed:** the method comes first.
- **Path captures are percent-decoded**, and a capture that cannot be decoded safely is `400`.
- **Limits apply by default** (2 MiB body, and others): see [`Limits`](crate::server::Limits).
- **Paths match exactly.** `/a` and `/a/` differ on every adapter, including poem, where the old crate trimmed the slash.

The new shape, with a path capture, a `PUT` route and a status of your own:

```rust
use httpant::http::StatusCode;
use httpant::{Client, PathParams, Server};

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new()
        .put("/users/:id", |params: PathParams| async move {
            (StatusCode::CREATED, format!("user {}", params.get("id").unwrap_or("")))
        })
        .bind("127.0.0.1:0")
        .await?;
    let url = format!("http://{}/users/7", server.addr());
    let reply = Client::new().put(url).send().await?;
    assert_eq!(reply.status(), 201);
    assert_eq!(reply.text().await?, "user 7");
    server.shutdown().await
}
```

## Between `httpant` releases

Before 1.0 a breaking change bumps the second number. The full record is the
[CHANGELOG](https://github.com/ThinkersJournal/httpant/blob/main/CHANGELOG.md); this lists what can change a working program, between versions
published on crates.io.

### 0.5.x to 0.7.x

- **Cleartext HTTP/2 is off unless asked for** (axum, poem and salvo accepted it before). To keep it: the `http2` feature and
  `Server::h2c(true)`. warp still accepts it either way.
- **Minimum Rust is 1.89** (was 1.88).

### 0.10.x to the next release

- **Minimum Rust is 1.95** (was 1.89). Breaking by the pre-1.0 rule; the newest dependencies (`mime-infer` 4.1.0) need it.

### 0.7.x to 0.9.x

New limits that are on by default; each can be raised or switched off on [`Limits`](crate::server::Limits):

- a request body with no data for **60 s** while it is awaited now fails with `408`;
- at most **10,000** open connections (not enforced on warp). On Unix, `bind` fails if the open-file hard limit cannot hold them;
- a request head must arrive within **30 s** on hyper, actix-web and salvo. hyper had no such limit and actix-web used 5 s;
- a handler that returns a `1xx` status is answered `500`.

### Within 0.9.x

- **0.9.3:** the `salvo` feature needs `salvo_core` 1.2.2 or newer.
- **0.9.4:** a handler that panics is answered `500` (the connection used to close with no response), and warp no longer completes a response
  body that panicked part-way.
