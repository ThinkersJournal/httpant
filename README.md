# HTTPAnt

**Serve HTTP and call HTTP once, on the web library you choose: hyper, axum, actix-web, poem, salvo or warp.**

```rust
use httpant::{Client, Server};
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let app = Server::new().get("/", || async { "hello" });
    let server = app.bind("127.0.0.1:0").await?;
    let url = format!("http://{}/", server.addr());
    let text = Client::new().get(url).send().await?.text().await?;
    assert_eq!(text, "hello");
    Ok(())
}
```

That is the whole program. To try it: `cargo new hello && cd hello`, run the two `cargo add` commands under Install, replace the generated `src/main.rs` with the program, and `cargo run`.
`127.0.0.1:0` asks the operating system for a free port, and `server.addr()` is the one it chose. The program prints nothing: it serves `hello`, fetches it and checks it with `assert_eq!`, so a run that exits with status 0 worked. It is compiled and run in this repository's CI, so it cannot rot.
A handler returns anything that is `IntoResponse` (a `&str` here). That is: `&'static str`, `String`, `Bytes`, `Vec<u8>`, `()`, a `StatusCode`, `Json<T>`, a whole `http::Response`, an `httpant::Error`, `(StatusCode, T)`, `(StatusCode, HeaderMap, T)` and `Result<T, E>` when both are themselves `IntoResponse`; nothing else is, so a type of your own needs its own `impl IntoResponse`. `httpant::Result<T>` is `Result<T, httpant::Error>`, and every `httpant::Error`
prints (with `{}`) as a sentence that ends with what to do next.

```rust
# use httpant::http::{HeaderMap, StatusCode};
# use httpant::{Bytes, Error, IntoResponse, Json};
# fn is<T: IntoResponse>() {}
# fn all() {
is::<&'static str>();
is::<String>();
is::<Bytes>();
is::<Vec<u8>>();
is::<()>();
is::<StatusCode>();
is::<Json<Vec<u8>>>();
is::<httpant::http::Response<String>>();
is::<Error>();
is::<(StatusCode, String)>();
is::<(StatusCode, HeaderMap, String)>();
is::<Result<String, Error>>();
# }
```

## Install

```sh
cargo add httpant
cargo add tokio --features macros,rt-multi-thread    # for #[tokio::main]
```

The default build serves on hyper and needs no feature and no C compiler (it does need `tokio`, from the `cargo add` above). Features, all off by default (add with `--features a,b`):

| Feature | What it adds |
|---|---|
| `axum`, `actix-web`, `poem`, `salvo`, `warp` | serve on that web library instead of hyper (see [Choose the web library](#choose-the-web-library)) |
| `tls` | terminate TLS in the server (rustls; not on warp, see [What it does not do](#what-it-does-not-do-yet)) from a `CertSource` (a trait, `httpant::server::CertSource`) you provide |
| `http2` | HTTP/2 over TLS (needs `tls` for that; actix-web is served without HTTP/2 here, see below); cleartext HTTP/2 by `Server::h2c(true)` (warp serves it whether or not you ask), below |
| `https` | the client calls `https://` URLs |

`tls` and `https` compile AWS-LC, a C library, so those builds need a C compiler (see [What you get](#what-you-get)). A later example that
uses `serde_json` or `serde` needs them in your `Cargo.toml` too (`cargo add serde_json`; `cargo add serde --features derive`). The examples here are
each a whole program: put one in `src/main.rs`, or in `src/bin/<name>.rs` and run it with `cargo run --bin <name>`.

## Routes, request bodies and limits

A path parameter is written `:name` (not `{name}`, which is matched as literal text), a final `*name` takes the rest of the path, and a handler
that needs the raw body takes the `Request` (a JSON or form body can be taken as `Json<T>` or `Form<T>` instead, below):

```rust
use httpant::server::Limits;
use httpant::{Client, PathParams, Request, Server};
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let mut limits = Limits::default();
    limits.max_body_bytes = Some(1024); // the server's limit, on every route; over it the answer is 413
    let server = Server::new()
        .limits(limits)
        .get("/hello/:name", |p: PathParams| async move {
            format!("Hello, {}!", p.get("name").unwrap_or(""))
        })
        // The handler gives its own limit as well; the smaller of the two applies.
        .post("/echo", |req: Request| async move { req.into_body().text(64 * 1024).await })
        .bind("127.0.0.1:0")
        .await?;
    let base = format!("http://{}", server.addr());
    let client = Client::new();
    let hello = client.get(format!("{base}/hello/ada")).send().await?;
    assert_eq!(hello.status(), 200);
    assert_eq!(hello.text().await?, "Hello, ada!");
    let echoed = client.post(format!("{base}/echo")).body("hi").send().await?;
    assert_eq!(echoed.text().await?, "hi");
    let big = client.post(format!("{base}/echo")).body("x".repeat(2000)).send().await?;
    assert_eq!(big.status(), 413);
    server.shutdown().await
}
```

`bind` starts serving and returns at once with a `RunningServer`; drop it and the server stops accepting connections, while a request already in flight is still answered (both run on all six adapters), so a program that should stay up keeps it. Such a program waits for something before it calls `shutdown()`: for Ctrl-C that is `tokio::signal::ctrl_c().await`
(tokio feature `signal`); the [production guide](https://docs.rs/httpant/latest/httpant/guide/) also shows `SIGTERM`. The guide has a JSON handler and how the client sends headers and reads the status.
The client sends a JSON body with `.json(&value)` (see below). A handler takes the body as a closure argument, `|Json(n): Json<Names>| async move { ... }`, where `Names` derives `serde::Deserialize` (add `serde` with the `derive` feature).

A `*name` capture is read like a `:name` one, with `p.get("name")`. It is the rest of the path without its leading slash, empty when there is nothing after the prefix:

```rust
use httpant::{Client, PathParams, Server};
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new()
        .get("/files/*path", |p: PathParams| async move { format!("[{}]", p.get("path").unwrap_or("?")) })
        .bind("127.0.0.1:0")
        .await?;
    let base = format!("http://{}", server.addr());
    let client = Client::new();
    assert_eq!(client.get(format!("{base}/files/a/b.txt")).send().await?.text().await?, "[a/b.txt]");
    assert_eq!(client.get(format!("{base}/files/")).send().await?.text().await?, "[]");
    server.shutdown().await
}
```

## Status, headers, JSON and shared state

A handler returns `()`, a `StatusCode`, a `&'static str`, a `String`, `Bytes`, a `Vec<u8>`, a `Response`, `(StatusCode, T)`, `(StatusCode, headers, T)` or a `Result<T, E>`
of these (`E` too: an `Err` is answered as its `E` would be). `headers` is a `HeaderMap` or an array of `(HeaderName, HeaderValue)`; one given there replaces the header of the same name that `T` sets. `StatusCode`, `header` and the other `http` types are in
`httpant::http`, on the server and on the client. A handler reads a JSON or form body by taking `Json<T>` or `Form<T>` as its last argument, and shared state by
taking `State<T>` (given once with `Server::state`; a closure's captures work too). Returning `Json(value)` writes any `serde::Serialize`
value as `application/json` (the example builds its value with `serde_json`, which you add with `cargo add serde_json`).

```rust
use httpant::http::{StatusCode, header::CONTENT_TYPE};
use httpant::{Client, Json, Request, Server};
use std::sync::{Arc, Mutex};
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let names = Arc::new(Mutex::new(Vec::<String>::new()));
    let server = Server::new()
        .post("/names", move |req: Request| {
            let names = names.clone();
            async move {
                // A request header; the client sets it with `.header(name, value)`.
                let name = req.headers().get("x-name").and_then(|v| v.to_str().ok()).unwrap_or("anonymous").to_string();
                let json = {
                    let mut names = names.lock().expect("not poisoned");
                    names.push(name);
                    serde_json::json!({ "count": names.len() })
                };
                (StatusCode::CREATED, Json(json))
            }
        })
        .bind("127.0.0.1:0")
        .await?;
    let url = format!("http://{}/names", server.addr());
    let reply = Client::new().post(url).header("x-name", "ada").send().await?;
    assert_eq!(reply.status(), StatusCode::CREATED);
    assert_eq!(reply.headers()[CONTENT_TYPE], "application/json");
    assert_eq!(reply.text().await?, r#"{"count":1}"#);
    server.shutdown().await
}
```

A handler can take several of these as arguments: the capture and the shared value first, and the body (`Json<T>` or `Form<T>`, which consumes
the request) last. `Server::state(value)` needs `T: Clone + Send + Sync + 'static`, so put anything large behind an `Arc`. A `Form<T>` is read from an `application/x-www-form-urlencoded` body (`415` for any other content type), `T` derives `serde::Deserialize`:

```rust
use httpant::http::header::CONTENT_TYPE;
use httpant::{Client, Form, PathParams, Server, State};
use serde::Deserialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Deserialize)]
struct Signup {
    name: String,
}

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let joined = Arc::new(AtomicUsize::new(0));
    let server = Server::new()
        .state(joined)
        .post("/teams/:team", |p: PathParams, State(joined): State<Arc<AtomicUsize>>, Form(who): Form<Signup>| async move {
            let n = joined.fetch_add(1, Ordering::SeqCst) + 1;
            format!("{} joined {} (member {n})", who.name, p.get("team").unwrap_or(""))
        })
        .bind("127.0.0.1:0")
        .await?;
    let url = format!("http://{}/teams/red", server.addr());
    let client = Client::new();
    let form = |body: &'static str| client.post(url.clone()).header(CONTENT_TYPE, "application/x-www-form-urlencoded").body(body);
    assert_eq!(form("name=ada").send().await?.text().await?, "ada joined red (member 1)");
    assert_eq!(form("name=grace").send().await?.text().await?, "grace joined red (member 2)");
    assert_eq!(client.post(url).body("name=x").send().await?.status(), 415);
    server.shutdown().await
}
```

The client sends and reads JSON too: `.json(&value)` (any `serde::Serialize` value) writes the body and sets `Content-Type: application/json` (unless you set one), and
`.json::<T>()` on the reply reads it into a type, after checking that the reply says it is JSON. A reply that is not JSON, one over the size
limit (2 MiB; `.json_limited::<T>(max_bytes)` on the reply sets another) or one that does not fit `T` is an error that says which (for a text reply: `the response is not JSON (its content type is text/plain): read it as text or bytes instead`); none of them echoes the body. `T` derives
`serde::Deserialize` (`cargo add serde --features derive`).

```rust
use httpant::http::StatusCode;
use httpant::{Client, Json, Server};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Names { names: Vec<String> }
#[derive(Serialize, Deserialize)]
struct Count { count: usize }

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new()
        .post("/count", |Json(n): Json<Names>| async move {
            (StatusCode::CREATED, Json(Count { count: n.names.len() }))
        })
        .bind("127.0.0.1:0")
        .await?;
    let url = format!("http://{}/count", server.addr());
    let reply = Client::new().post(url).json(&Names { names: vec!["x".into(), "y".into()] }).send().await?;
    assert_eq!(reply.status(), StatusCode::CREATED);
    assert_eq!(reply.json::<Count>().await?.count, 2);
    server.shutdown().await
}
```

A client can look host names up your own way, for a test or for custom DNS: implement `Resolve` (a host name in, addresses out) and give it to the
builder with `.resolver(..)`. It is asked for names only, never for an IP address written in the URL. The private-address guard (the `refuse_private_addresses(true)` option, described under [What it does not do](#what-it-does-not-do-yet)) still wraps it: with
`refuse_private_addresses(true)` the addresses your resolver returns are filtered like the system's, so a name that resolves only to a private address
is refused with `Error::PrivateAddress`, and the address a connection really reaches is checked again.

```rust
use httpant::{BoxError, BoxFuture, Client, Error, Resolve};
use std::net::IpAddr;

/// Every name is the private address 10.0.0.5.
struct Internal;
impl Resolve for Internal {
    fn resolve(&self, _host: &str) -> BoxFuture<'static, Result<Vec<IpAddr>, BoxError>> {
        Box::pin(async { Ok(vec!["10.0.0.5".parse().unwrap()]) })
    }
}

#[tokio::main]
async fn main() {
    let client = Client::builder()
        .refuse_private_addresses(true)
        .resolver(Internal)
        .build()
        .unwrap();
    let err = client.get("http://internal.example/").send().await.unwrap_err();
    println!("{err}"); // refused to connect to the private address 10.0.0.5: ...
    assert!(matches!(err, Error::PrivateAddress { .. }));
}
```

## Choose the web library

The default is hyper. Any other library is a cargo feature of the same name and one id in the code. This is the first program with one call
changed (`Server::new()` became `Server::with_adapter("hyper")?`); nothing else moves:

```rust
use httpant::{Client, Server};
#[tokio::main]
async fn main() -> httpant::Result<()> {
    // "hyper" is always there; "axum", "actix-web", "poem", "salvo" and "warp" after `cargo add httpant --features axum` (and so on).
    let app = Server::with_adapter("hyper")?.get("/", || async { "hello" });
    let server = app.bind("127.0.0.1:0").await?;
    let url = format!("http://{}/", server.addr());
    let text = Client::new().get(url).send().await?.text().await?;
    assert_eq!(text, "hello");
    Ok(())
}
```

To run the same program on axum, take two steps: add the feature (`cargo add httpant --features axum`) and change the id in the code. The request is
served by axum; the client and the handler are the same. `Server::adapter_id()` says which library a server will run on (it is how a start-up log can
show the id that came from your settings). Naming an id whose feature is off is a different mistake from naming one that does not exist; both are described next. This block is compiled by `cargo test --doc`
and the same program is run, with axum on, by a test in `crates/httpant-conformance/tests/readme_claims.rs`:

```rust,no_run
use httpant::{Client, Server};
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let app = Server::with_adapter("axum")?.get("/", || async { "hello" });
    assert_eq!(app.adapter_id(), "axum");
    let server = app.bind("127.0.0.1:0").await?;
    let url = format!("http://{}/", server.addr());
    let text = Client::new().get(url).send().await?.text().await?;
    assert_eq!(text, "hello");
    Ok(())
}
```

Two different mistakes get two different messages, each ending with what to do. An id that does not exist: ``unknown adapter `nonexistent`: use one of ["hyper"]``
(it lists the ids this build has). An id that exists but whose feature is off: ``adapter `axum` is not compiled in: enable the `axum` feature``.
The id can come from your settings instead of your code. To see either message, match on the result (it is an ordinary `Result`, and the error prints with `{}`):

```rust
use httpant::Server;
fn main() {
    match Server::with_adapter("nonexistent") {
        Ok(_) => unreachable!("there is no such adapter"),
        Err(e) => println!("{e}"),
    }
}
```

Past the first program: the [production guide](https://docs.rs/httpant/latest/httpant/guide/) ([source](https://github.com/ThinkersJournal/httpant/blob/main/src/guide.md)):
routing, errors, shutting down on a signal, layers (Tower middleware, added with `Server::layer`), limits, TLS, and what is not offered.
What is defended by default and what is your job: [SECURITY.md](https://github.com/ThinkersJournal/httpant/blob/main/SECURITY.md).

## What you get

Every web library sits behind the same **conformance suite** (26 server cases and 9 client cases over real sockets, each with deliberately broken adapters it must catch),
so the same program behaves the same on each. What each one does, as measured and not as claimed:
[docs/CAPABILITY-MATRIX.md](https://github.com/ThinkersJournal/httpant/blob/main/docs/CAPABILITY-MATRIX.md).

- **Safe defaults, with an escape hatch.** Requests are limited before a handler runs: request target (path and query) 8 KiB, 64 header fields, 16 KiB of headers, body 2 MiB
  (`Limits`); `shutdown()` waits 30 s for requests in flight, then ends them. Change the limits with `Server::limits` and the 30 s with `Server::shutdown_grace`.
- **Real HTTP.** Unknown methods are not turned into `GET`, every status code reaches the client as sent, repeated headers stay repeated, and
  bodies stream. (The crate this replaces, `web-server-abstraction`, did none of these: [what it got wrong](https://github.com/ThinkersJournal/httpant/blob/main/docs/WEB-SERVER-ABSTRACTION-KNOWN-ISSUES.md).)
- **Behind a proxy or CDN.** The client address and scheme are believed from `X-Forwarded-For` / `X-Forwarded-Proto` only from peers you list (`Server::trusted_proxies`); nobody
  is trusted by default. A handler reads the result from the request's extensions as `httpant::server::Origin` (client address, scheme, and whether it
  came through a trusted proxy).
- **TLS in the server** (feature `tls`, rustls): certificates come from a `CertSource` you provide, asked once per handshake, so a renewed certificate
  serves the next connection with no restart. HTTP/2 over TLS (feature `http2`), the ACME HTTP-01 and TLS-ALPN-01 hooks, a port-80 redirect, audit
  events and a read-back of what a listener really serves are there too. HTTPAnt does not do ACME, storage or renewal: that is the source's job.
- **A client half** with the same shape: `Client::new().get(url).send().await?`. `Client::builder()` sets the connect timeout (`connect_timeout`, 10 s), the request timeout (`timeout`, 30 s, until the response head arrives) and the read
  timeout (`read_timeout`, 30 s, between chunks of the body), each a `Duration` and all finite by default; `.bearer(token)` keeps the token out of `Debug` and out of every error, and the same holds for a URL's query string.

**Building `tls` or `https`** compiles AWS-LC, a C library (rustls with the `aws-lc-rs` provider), so the build needs a C compiler; NASM is not
needed on Windows. The key exchange prefers the post-quantum `X25519MLKEM768`. To use another rustls provider, install it as the process default
(`CryptoProvider::install_default`) before you build a server or a client; HTTPAnt uses that one instead. The default build needs none of this.

**Writing a `CertSource`** (feature `tls`; the example also needs `https` and `rcgen` to run, so it makes its own throwaway certificate). The trait has one
method you must write, `cert_for(server_name)`: it answers the name in the client's hello with `Ok(Some(cert))`, or `Ok(None)` for a name it does not
serve (that handshake is refused; no other name's certificate is used instead). `FixedCert` is the one-certificate source. Give a source to the
server with `.tls(TlsAcceptor::new(source))`. A real source reads the PEM files your certificate tool writes.

```rust
# #[cfg(all(feature = "tls", feature = "https"))]
use httpant::server::{CertSource, CertSourceError, ServerCert, TlsAcceptor};
# #[cfg(all(feature = "tls", feature = "https"))]
use httpant::{BoxFuture, Client, Server};
# #[cfg(all(feature = "tls", feature = "https"))]
use std::{collections::HashMap, sync::Arc};

# #[cfg(all(feature = "tls", feature = "https"))]
struct ByName(HashMap<String, Arc<ServerCert>>);

# #[cfg(all(feature = "tls", feature = "https"))]
impl CertSource for ByName {
    fn cert_for<'a>(
        &'a self,
        server_name: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Option<Arc<ServerCert>>, CertSourceError>> {
        let found = server_name.and_then(|name| self.0.get(name)).cloned();
        Box::pin(async move { Ok(found) })
    }
}

# #[cfg(all(feature = "tls", feature = "https"))]
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).expect("a test certificate");
    let (chain, key) = (made.cert.pem(), made.signing_key.serialize_pem());
    let cert = Arc::new(ServerCert::from_pem(chain.as_bytes(), key.as_bytes())?);

    let source = ByName(HashMap::from([("localhost".to_owned(), cert)]));
    let server = Server::new()
        .tls(TlsAcceptor::new(source))
        .get("/", || async { "over TLS" })
        .bind("127.0.0.1:0")
        .await?;

    let client = Client::builder().add_root_pem(chain).build()?;
    let url = format!("https://localhost:{}/", server.addr().port());
    assert_eq!(client.get(url).send().await?.text().await?, "over TLS");
    server.shutdown().await
}
# #[cfg(not(all(feature = "tls", feature = "https")))]
# fn main() {}
```

**`http2` without `tls`** builds and runs: the feature adds HTTP/2 over TLS when `tls` is on, and without `tls` the server stays cleartext. A cleartext
listener on hyper, axum, poem or salvo serves HTTP/1.1 only, until you ask for HTTP/2 by prior knowledge (h2c) with `Server::h2c(true)` (needs `http2`); HTTP/1.1 clients are served
either way. warp cannot refuse it, so it serves h2c whether or not you ask, and `h2c(true)` is accepted on warp with or without `http2`. actix-web is served without HTTP/2 (its own HTTP/2 needs the `h2` 0.3 line, left off for the advisory under What it does not do): `h2c(true)` makes `bind` fail with `Error::H2cNotSupported` instead of
serving HTTP/1.1 where you asked for h2c. Run with only `http2` on, one adapter at a time (`tests/h2c.rs`): on hyper, axum, poem and salvo h2c is off by default and HTTP/1.1 is unaffected,
and a real HTTP/2 client is served once `h2c(true)` is set; warp and actix-web behave as just said.

```rust
# #[cfg(feature = "http2")]
use httpant::{Client, Server};

# #[cfg(feature = "http2")]
#[tokio::main]
async fn main() -> httpant::Result<()> {
    let server = Server::new().h2c(true).get("/", || async { "hello" }).bind("127.0.0.1:0").await?;
    let url = format!("http://{}/", server.addr());
    assert_eq!(Client::new().get(url).send().await?.text().await?, "hello"); // an HTTP/1.1 client, still served
    server.shutdown().await
}
# #[cfg(not(feature = "http2"))]
# fn main() {}
```

**Behind a proxy** (`Server::trusted_proxies`, which takes a `TrustedProxies`): `TrustedProxies::none()` trusts nobody, and `.parse("10.0.0.0/8")`, `.address(ip)` or `.network(ip, prefix)` add
peers. A handler reads the result as `req.extensions().get::<Origin>()` (a `Copy` value with `client`, `scheme` and `via_trusted_proxy`). The same request, from a trusted peer and from an untrusted one:

```rust
use httpant::server::{Origin, TrustedProxies};
use httpant::{Client, Request, Server};

async fn seen(req: Request) -> String {
    let origin = req.extensions().get::<Origin>().copied().expect("the server sets it");
    format!("{} {:?} {}", origin.client, origin.scheme, origin.via_trusted_proxy)
}

#[tokio::main]
async fn main() -> httpant::Result<()> {
    let trusting = TrustedProxies::none().parse("127.0.0.1").expect("an address");
    let behind = Server::new().trusted_proxies(trusting).get("/", seen).bind("127.0.0.1:0").await?;
    let alone = Server::new().get("/", seen).bind("127.0.0.1:0").await?;
    let ask = |addr| Client::new().get(format!("http://{addr}/")).header("x-forwarded-for", "203.0.113.9").header("x-forwarded-proto", "https");
    assert_eq!(ask(behind.addr()).send().await?.text().await?, "203.0.113.9 Https true");
    assert_eq!(ask(alone.addr()).send().await?.text().await?, "127.0.0.1 Http false");
    behind.shutdown().await?;
    alone.shutdown().await
}
```

## What it does not do (yet)

- It is not a web framework: no ORM, auth, sessions or templating.
- The client calls `https://` only with the `https` feature (`cargo add httpant --features https`): rustls, TLS 1.2 and 1.3, the bundled Mozilla
  roots (or, opt-in, the operating system's store: `root_store(RootStore::Os)` or `RootStore::Both`) plus any CA you add with `add_root_pem`, the certificate and the host name verified, and no switch to turn that off. **rustls does not check
  certificate revocation**, so a certificate that was revoked but has not expired is still accepted. Without the feature an `https://` URL is an error
  that names it. The client follows no redirects unless you ask: `follow_redirects(max)` (never from https to http; credentials dropped when the scheme, host or port changes; a streamed body is not resent). It uses a proxy only if you call `proxy("http://host:port")` (https URLs, by CONNECT; a plain http URL is then an error, and the private-address guard then judges the proxy, which `build` makes you acknowledge with `guard_judges_proxy(true)`). For a URL someone else chose (a health probe), `Client::builder().refuse_private_addresses(true)` refuses loopback, private-network, link-local (the cloud metadata address) and other non-public addresses, judged on the address actually connected to.
- TLS termination is in hyper, axum, actix-web, poem and salvo; warp serves behind an edge (a proxy or CDN in front of the program) that terminates it, and refuses a TLS acceptor by name
  instead of serving in clear. rocket is not supported: it answers an unknown method such as `PROPFIND` with `400` before a route is tried
  ([measured](https://github.com/ThinkersJournal/httpant/blob/main/docs/ROCKET-PROBE.md)).
- Cleartext HTTP/2 is not uniform across the libraries (the matrix shows which accept it). actix-web terminates TLS but speaks HTTP/1.1 only: its HTTP/2 needs the `h2` 0.3 line, which has an advisory with no fix in that line (RUSTSEC-2026-0258), so that feature is left off and no `h2` 0.3 is in this repository's `Cargo.lock` (a test checks it).

## Status

Pre-1.0: a breaking change bumps the second number (0.5 to 0.6). Minimum supported Rust version: 1.95 (`rust-version` in `Cargo.toml`; CI checks the default build, `tls`, `http2`, `https` and every server adapter on it). No feature
needs a newer compiler than that.
[CHANGELOG](https://github.com/ThinkersJournal/httpant/blob/main/CHANGELOG.md), [design](https://github.com/ThinkersJournal/httpant/blob/main/docs/HTTPANT-DESIGN.md),
[security policy](https://github.com/ThinkersJournal/httpant/blob/main/SECURITY.md).

## Coming from `web-server-abstraction`

That crate (1.0.x) is end of life, and security fixes go here only. How to move: [upgrading](https://github.com/ThinkersJournal/httpant/blob/main/src/upgrading.md). Its known defects, with the evidence:
[docs/WEB-SERVER-ABSTRACTION-KNOWN-ISSUES.md](https://github.com/ThinkersJournal/httpant/blob/main/docs/WEB-SERVER-ABSTRACTION-KNOWN-ISSUES.md).

## Licence

MIT or Apache-2.0, at your option.
