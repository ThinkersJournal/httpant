// SPDX-License-Identifier: MIT OR Apache-2.0
//! README claims that no other test ran as written (claim-to-command audit, 2026-11-19). Each test names the README sentence it holds.
//! The conformance suite samples six status codes and two unknown methods; the README says "every status code" and "unknown methods are not
//! turned into `GET`", so the sweeps here run the whole range on every adapter this crate builds.

use std::net::SocketAddr;
use std::time::Duration;

use httpant_client::Client;
use httpant_core::http::StatusCode;
use httpant_core::{Error, IntoResponse, PathParams, Request, Response};
use httpant_server::{Limits, Origin, ServeOptions, Server, TrustedProxies};

const IDS: &[&str] = &["hyper", "axum", "actix-web", "poem", "salvo", "warp"];

async fn status(req: Request) -> StatusCode {
    req.extensions()
        .get::<PathParams>()
        .and_then(|p| p.get("code"))
        .and_then(|c| c.parse::<u16>().ok())
        .and_then(|c| StatusCode::from_u16(c).ok())
        .unwrap_or(StatusCode::BAD_REQUEST)
}

async fn origin(req: Request) -> Response {
    match req.extensions().get::<Origin>() {
        Some(o) => format!("{}|{}", o.client, o.via_trusted_proxy).into_response(),
        None => "none".into_response(),
    }
}

async fn raw(addr: SocketAddr, request: &[u8]) -> String {
    // Blocking sockets on a separate thread: the test's own runtime has one thread and the server needs it.
    let request = request.to_vec();
    tokio::task::spawn_blocking(move || raw_blocking(addr, &request))
        .await
        .unwrap()
}

fn raw_blocking(addr: SocketAddr, request: &[u8]) -> String {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(request).unwrap();
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    while let Ok(n) = s.read(&mut buf) {
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        if out.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn status_line(response: &str) -> &str {
    response.lines().next().unwrap_or("")
}

/// "every status code reaches the client as sent": 200 to 599, each, on every adapter. (1xx are interim, not a final answer; not run.)
#[tokio::test]
async fn every_final_status_code_reaches_the_client_as_sent_on_every_adapter() {
    for id in IDS {
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/status/:code", status)
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let client = Client::new();
        let mut wrong = Vec::new();
        for code in 200u16..=599 {
            let url = format!("http://{}/status/{code}", server.addr());
            match client.get(url).send().await {
                Ok(res) if res.status().as_u16() == code => {}
                Ok(res) => wrong.push(format!("{code} arrived as {}", res.status())),
                Err(e) => wrong.push(format!("{code}: {e}")),
            }
        }
        let _ = server.shutdown().await;
        assert!(
            wrong.is_empty(),
            "{id}: {} of 400 wrong: {wrong:?}",
            wrong.len()
        );
    }
}

/// "Unknown methods are not turned into `GET`": a route that exists only for GET, asked with a method nobody registered, on every adapter.
#[tokio::test]
async fn an_unknown_method_is_never_answered_as_get_on_every_adapter() {
    for id in IDS {
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/", || async { "hello" })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let control = raw(
            server.addr(),
            b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            status_line(&control).contains(" 200"),
            "{id}: control GET: {control:?}"
        );
        for method in ["PROPFIND", "MKCOL", "BREW", "PURGE"] {
            let line = raw(
                server.addr(),
                format!("{method} / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes(),
            )
            .await;
            assert!(
                !line.contains("hello") && !status_line(&line).contains(" 200"),
                "{id}: {method} was answered as GET: {line:?}"
            );
            assert!(
                status_line(&line).contains(" 405")
                    || status_line(&line).contains(" 404")
                    || status_line(&line).contains(" 501"),
                "{id}: {method} got {:?}, expected a refusal",
                status_line(&line)
            );
        }
        let _ = server.shutdown().await;
    }
}

/// "Safe defaults ...: request target (path and query) 8 KiB, 64 header fields, 16 KiB of headers, body 2 MiB (`Limits`)": the numbers, then the enforcement on every
/// adapter. (The 30 s is checked as a constant, and that `ServeOptions::new` starts with it; waiting it out is not run.)
#[test]
fn the_readme_default_numbers_are_the_defaults() {
    let d = Limits::default();
    assert_eq!(d.max_uri_len, Some(8 * 1024));
    assert_eq!(d.max_headers, Some(64));
    assert_eq!(d.max_header_bytes, Some(16 * 1024));
    assert_eq!(d.max_body_bytes, Some(2 * 1024 * 1024));
    assert_eq!(
        httpant_server::DEFAULT_SHUTDOWN_GRACE,
        Duration::from_secs(30)
    );
}

/// The 30 s default is what a fresh `ServeOptions` carries, and the two setters replace it (no wait is involved).
#[test]
fn a_new_serve_options_carries_the_default_grace_and_the_setters_replace_it() {
    let listener = || std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    assert_eq!(
        ServeOptions::new(listener()).grace().period(),
        Some(Duration::from_secs(30))
    );
    assert_eq!(
        ServeOptions::new(listener())
            .shutdown_grace(Duration::from_secs(5))
            .grace()
            .period(),
        Some(Duration::from_secs(5))
    );
    assert_eq!(
        ServeOptions::new(listener())
            .no_shutdown_grace()
            .grace()
            .period(),
        None
    );
}

#[tokio::test]
async fn the_default_limits_refuse_what_the_readme_says_on_every_adapter() {
    for id in IDS {
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/", || async { "ok" })
            .post("/", || async { "ok" })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let a = server.addr();
        let ok = raw(a, b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").await;
        assert!(status_line(&ok).contains(" 200"), "{id}: control: {ok:?}");
        let long = format!(
            "GET /{} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
            "a".repeat(8 * 1024 + 1)
        );
        let r = raw(a, long.as_bytes()).await;
        assert!(
            status_line(&r).contains(" 414")
                || status_line(&r).contains(" 431")
                || status_line(&r).contains(" 400"),
            "{id}: target 8 KiB + 1: {r:?}"
        );
        let mut many = String::from("GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n");
        for i in 0..80 {
            many.push_str(&format!("x-{i}: 1\r\n"));
        }
        many.push_str("\r\n");
        let r = raw(a, many.as_bytes()).await;
        assert!(
            !status_line(&r).contains(" 200"),
            "{id}: 80 header fields were accepted: {r:?}"
        );
        let fat = format!(
            "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\nx-big: {}\r\n\r\n",
            "b".repeat(17 * 1024)
        );
        let r = raw(a, fat.as_bytes()).await;
        assert!(
            !status_line(&r).contains(" 200"),
            "{id}: 17 KiB of headers were accepted: {r:?}"
        );
        let big = Client::new()
            .post(format!("http://{a}/"))
            .body(vec![0u8; 2 * 1024 * 1024 + 1])
            .send()
            .await;
        match big {
            Ok(res) => assert_eq!(res.status().as_u16(), 413, "{id}: body 2 MiB + 1"),
            Err(e) => panic!("{id}: body 2 MiB + 1 gave an error, not 413: {e}"),
        }
        let small = Client::new()
            .post(format!("http://{a}/"))
            .body(vec![0u8; 2 * 1024 * 1024])
            .send()
            .await
            .unwrap();
        assert_eq!(small.status().as_u16(), 200, "{id}: body of exactly 2 MiB");
        let _ = server.shutdown().await;
    }
}

/// "nobody is trusted by default" and "only from peers you list".
#[tokio::test]
async fn a_forwarded_for_header_is_ignored_unless_the_peer_is_listed() {
    let plain = Server::new()
        .get("/", origin)
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let said = Client::new()
        .get(format!("http://{}/", plain.addr()))
        .header("x-forwarded-for", "203.0.113.9")
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(said, "127.0.0.1|false", "default: nobody is trusted");
    let _ = plain.shutdown().await;
    let proxies = TrustedProxies::none().address("127.0.0.1".parse().unwrap());
    let behind = Server::new()
        .trusted_proxies(proxies)
        .get("/", origin)
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let said = Client::new()
        .get(format!("http://{}/", behind.addr()))
        .header("x-forwarded-for", "203.0.113.9")
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(said, "203.0.113.9|true", "listed peer: believed");
    let _ = behind.shutdown().await;
}

/// "The client follows no redirects unless you ask".
#[tokio::test]
async fn the_client_follows_no_redirect_unless_asked() {
    let server = Server::new()
        .get("/a", || async {
            let mut r = StatusCode::FOUND.into_response();
            r.headers_mut().insert("location", "/b".parse().unwrap());
            r
        })
        .get("/b", || async { "end" })
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let url = format!("http://{}/a", server.addr());
    assert_eq!(
        Client::new()
            .get(&url)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16(),
        302
    );
    let followed = Client::builder()
        .follow_redirects(3)
        .build()
        .unwrap()
        .get(&url)
        .send()
        .await
        .unwrap();
    assert_eq!(followed.status().as_u16(), 200);
    assert_eq!(followed.text().await.unwrap(), "end");
    let _ = server.shutdown().await;
}

/// "`.bearer(token)` keeps the token out of `Debug` and out of every error, and the same holds for a URL's query string."
#[tokio::test]
async fn the_bearer_token_and_the_query_never_appear_in_debug_or_errors() {
    let dead = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap()
    };
    let req = Client::new()
        .get(format!("http://{dead}/p?apikey=QUERYSECRET"))
        .bearer("TOKENSECRET");
    let shown = format!("{req:?}");
    assert!(
        !shown.contains("TOKENSECRET"),
        "Debug shows the token: {shown}"
    );
    assert!(
        !shown.contains("QUERYSECRET"),
        "Debug shows the query: {shown}"
    );
    let err = req.send().await.expect_err("nothing listens there");
    let text = format!("{err} / {err:?}");
    assert!(
        !text.contains("TOKENSECRET") && !text.contains("QUERYSECRET"),
        "an error shows a secret: {text}"
    );
    let bad = Client::new()
        .get("http://[::bad/p?apikey=QUERYSECRET")
        .bearer("TOKENSECRET")
        .send()
        .await
        .expect_err("not a URL");
    let text = format!("{bad} / {bad:?}");
    assert!(
        !text.contains("TOKENSECRET") && !text.contains("QUERYSECRET"),
        "an invalid-URL error shows a secret: {text}"
    );
}

/// "`refuse_private_addresses(true)` refuses loopback"; "the guard then judges the proxy, which `build` makes you acknowledge".
#[tokio::test]
async fn the_private_address_guard_and_the_proxy_acknowledgement_behave_as_written() {
    let server = Server::new()
        .get("/", || async { "ok" })
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let guarded = Client::builder()
        .refuse_private_addresses(true)
        .build()
        .unwrap();
    let err = guarded
        .get(format!("http://{}/", server.addr()))
        .send()
        .await
        .expect_err("loopback must be refused");
    assert!(
        matches!(err, Error::PrivateAddress { .. }),
        "unexpected: {err}"
    );
    assert!(
        Client::builder()
            .proxy("http://127.0.0.1:3128")
            .refuse_private_addresses(true)
            .build()
            .is_err(),
        "proxy + guard built without the acknowledgement"
    );
    assert!(
        Client::builder()
            .proxy("http://127.0.0.1:3128")
            .refuse_private_addresses(true)
            .guard_judges_proxy(true)
            .build()
            .is_ok(),
        "proxy + guard + acknowledgement did not build"
    );
    let _ = server.shutdown().await;
}

/// "Two different mistakes get two different messages": the unknown-id message, verbatim from the README.
#[test]
fn the_unknown_adapter_message_is_the_readme_one() {
    let e = Server::with_adapter("nonexistent")
        .err()
        .expect("no such adapter");
    let text = e.to_string();
    assert!(
        text.starts_with("unknown adapter `nonexistent`: use one of ["),
        "{text}"
    );
    // "it lists the ids this build has": this crate builds every adapter, so every id is in the list.
    for id in IDS {
        assert!(
            text.contains(&format!("\"{id}\"")),
            "{id} missing from: {text}"
        );
    }
}

/// "`shutdown()` waits 30 s for requests in flight, then ends them": the default, waited out for real. A handler that never finishes holds one
/// request; `shutdown()` must neither return early nor hold past the grace period, and the client must be answered `503`. All six adapters at
/// once, so the test costs one 30 s wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shutdown_waits_the_default_thirty_seconds_then_ends_a_stuck_request_on_every_adapter() {
    let mut runs = Vec::new();
    for id in IDS {
        runs.push(tokio::spawn(async move {
            let server = Server::with_adapter(id)
                .unwrap()
                .get("/stuck", || async {
                    std::future::pending::<&'static str>().await
                })
                .bind("127.0.0.1:0")
                .await
                .unwrap();
            let url = format!("http://{}/stuck", server.addr());
            let client = tokio::spawn(async move {
                Client::builder()
                    .timeout(Duration::from_secs(120))
                    .build()
                    .unwrap()
                    .get(url)
                    .send()
                    .await
                    .map(|r| r.status().as_u16())
                    .map_err(|e| e.to_string())
            });
            // Let the request reach the handler before shutdown starts the clock.
            tokio::time::sleep(Duration::from_secs(1)).await;
            let started = std::time::Instant::now();
            let _ = server.shutdown().await;
            (id, started.elapsed(), client.await.unwrap())
        }));
    }
    for run in runs {
        let (id, took, answer) = run.await.unwrap();
        assert!(
            took >= Duration::from_secs(29) && took < Duration::from_secs(40),
            "{id}: shutdown returned after {took:?}, expected about 30 s"
        );
        assert_eq!(
            answer,
            Ok(503),
            "{id}: the stuck request was answered {answer:?}"
        );
    }
}

/// A grace period longer than 30 s (actix-server's own default) is the one that counts: a request that finishes after 32 s of shutdown, under
/// a 40 s grace, is answered `200` on every adapter.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_grace_period_over_thirty_seconds_is_honoured_on_every_adapter() {
    let mut runs = Vec::new();
    for id in IDS {
        runs.push(tokio::spawn(async move {
            let server = Server::with_adapter(id)
                .unwrap()
                .shutdown_grace(Duration::from_secs(40))
                .get("/slow", || async {
                    tokio::time::sleep(Duration::from_secs(33)).await;
                    "done"
                })
                .bind("127.0.0.1:0")
                .await
                .unwrap();
            let url = format!("http://{}/slow", server.addr());
            let client = tokio::spawn(async move {
                Client::builder()
                    .timeout(Duration::from_secs(120))
                    .build()
                    .unwrap()
                    .get(url)
                    .send()
                    .await
                    .map(|r| r.status().as_u16())
                    .map_err(|e| e.to_string())
            });
            tokio::time::sleep(Duration::from_secs(1)).await;
            let _ = server.shutdown().await;
            (id, client.await.unwrap())
        }));
    }
    for run in runs {
        let (id, answer) = run.await.unwrap();
        assert_eq!(answer, Ok(200), "{id}: answered {answer:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_readme_axum_program_serves_hello_through_axum() {
    // README "Choose the web library": the same program with the id `"axum"` (the block is `no_run` in the doctests; this runs it).
    let app = Server::with_adapter("axum")
        .expect("axum is built into this crate")
        .get("/", || async { "hello" });
    assert_eq!(app.adapter_id(), "axum");
    let server = app.bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", server.addr());
    let text = Client::new()
        .get(url)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(text, "hello");
}

/// README: "The handler gives its own limit as well; the smaller of the two applies." Server limit 1024, handler limit 64: a 100-byte body is
/// refused (the handler's limit is the smaller), a 2000-byte body is refused (the server's limit is hit first on a larger handler limit), a
/// 50-byte body passes. Second server: handler limit 4096 against the same 1024 server limit, where 2000 bytes is refused and 900 passes.
#[tokio::test]
async fn the_smaller_of_the_server_limit_and_the_handler_limit_applies() {
    for (handler_limit, cases) in [
        (64usize, [(50usize, 200u16), (100, 413)]),
        (4096, [(900, 200), (2000, 413)]),
    ] {
        let mut limits = Limits::default();
        limits.max_body_bytes = Some(1024);
        let server = Server::new()
            .limits(limits)
            .post("/echo", move |req: Request| async move {
                req.into_body().text(handler_limit).await
            })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let client = Client::new();
        for (size, want) in cases {
            let res = client
                .post(format!("http://{}/echo", server.addr()))
                .body("x".repeat(size))
                .send()
                .await
                .unwrap();
            assert_eq!(
                res.status().as_u16(),
                want,
                "handler limit {handler_limit}, body {size}"
            );
        }
        let _ = server.shutdown().await;
    }
}

/// README "Change the limits with `Server::limits` and the 30 s with `Server::shutdown_grace`": a 3 MiB body is refused under the default 2 MiB limit and read in
/// full once the one limit is raised to 4 MiB (a second server, same handler).
#[tokio::test]
async fn one_call_raises_a_limit_and_the_new_value_takes_effect() {
    const THREE_MIB: usize = 3 * 1024 * 1024;
    for (raised, want) in [(false, 413u16), (true, 200)] {
        let mut server = Server::new();
        if raised {
            server = server.limits(Limits::default().max_body_bytes(4 * 1024 * 1024));
        }
        let server = server
            .post("/size", |req: Request| async move {
                req.into_body()
                    .bytes(8 * 1024 * 1024)
                    .await
                    .map(|b| b.len().to_string())
            })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let res = Client::new()
            .post(format!("http://{}/size", server.addr()))
            .body(vec![b'x'; THREE_MIB])
            .send()
            .await
            .unwrap();
        assert_eq!(res.status().as_u16(), want, "raised: {raised}");
        if raised {
            assert_eq!(res.text().await.unwrap(), THREE_MIB.to_string());
        }
        let _ = server.shutdown().await;
    }
}

/// README: the client address and scheme are believed from `X-Forwarded-For` / `X-Forwarded-Proto` only from peers you list. The
/// `X-Forwarded-Proto` half (the `-For` half is `a_forwarded_for_header_is_ignored_unless_the_peer_is_listed`).
#[tokio::test]
async fn a_forwarded_proto_header_is_ignored_unless_the_peer_is_listed() {
    async fn scheme(req: Request) -> String {
        match req.extensions().get::<Origin>() {
            Some(o) => format!("{:?}", o.scheme),
            None => "none".to_owned(),
        }
    }
    for (listed, want) in [(false, "Http"), (true, "Https")] {
        let mut server = Server::new();
        if listed {
            server = server
                .trusted_proxies(TrustedProxies::none().address("127.0.0.1".parse().unwrap()));
        }
        let server = server.get("/", scheme).bind("127.0.0.1:0").await.unwrap();
        let said = Client::new()
            .get(format!("http://{}/", server.addr()))
            .header("x-forwarded-proto", "https")
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert_eq!(said, want, "peer listed: {listed}");
        let _ = server.shutdown().await;
    }
}

/// The versions of every `h2` entry in a `Cargo.lock` text.
fn h2_versions(lock: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "name = \"h2\""
            && let Some(v) = lines
                .next()
                .and_then(|l| l.trim().strip_prefix("version = \""))
        {
            found.push(v.trim_end_matches('"').to_owned());
        }
    }
    found
}

/// README: "no `h2` 0.3 is in this repository's `Cargo.lock`" (actix-web's HTTP/2 is left off). Control: the reader finds an `h2` 0.3 in a
/// lock text that has one.
#[test]
fn no_h2_0_3_is_in_the_lockfile() {
    let control = "[[package]]\nname = \"h2\"\nversion = \"0.3.27\"\n\n[[package]]\nname = \"h2\"\nversion = \"0.4.21\"\n";
    assert_eq!(h2_versions(control), ["0.3.27", "0.4.21"]);
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock"))
        .expect("Cargo.lock");
    let found = h2_versions(&lock);
    assert!(!found.is_empty(), "no h2 in the lock: the reader is broken");
    assert!(
        found.iter().all(|v| v.starts_with("0.4.")),
        "an h2 other than 0.4 is locked: {found:?}"
    );
}

/// README "Status": "Minimum supported Rust version: X" names the same number as `rust-version` in the workspace `Cargo.toml`, so a raise
/// that forgets the README (or the reverse) fails here.
#[test]
fn the_readme_minimum_rust_version_is_the_cargo_one() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let cargo = std::fs::read_to_string(format!("{root}/Cargo.toml")).expect("Cargo.toml");
    let readme = std::fs::read_to_string(format!("{root}/README.md")).expect("README.md");
    let declared = cargo
        .lines()
        .find_map(|l| l.strip_prefix("rust-version = \""))
        .and_then(|r| r.split('"').next())
        .expect("workspace rust-version");
    let said = readme
        .split("Minimum supported Rust version: ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .expect("the README names the minimum");
    assert_eq!(
        said, declared,
        "README Status says {said}, Cargo.toml says {declared}"
    );
}

/// README "`connect_timeout`, 10 s ... `timeout`, 30 s ... `read_timeout`, 30 s": the defaults the client starts with.
#[test]
fn the_client_timeout_defaults_are_the_ones_the_readme_gives() {
    assert_eq!(
        httpant_client::DEFAULT_CONNECT_TIMEOUT,
        Duration::from_secs(10)
    );
    assert_eq!(httpant_client::DEFAULT_TIMEOUT, Duration::from_secs(30));
    assert_eq!(
        httpant_client::DEFAULT_READ_TIMEOUT,
        Duration::from_secs(30)
    );
}

/// README "`bind` starts the server and returns at once; dropping what it returns stops the listener": a request is served before the drop (the
/// control: the server was up) and refused to connect 500 ms after it, on every adapter. Whether a request in flight is finished is not run here.
#[tokio::test]
async fn dropping_the_running_server_stops_the_listener_on_every_adapter() {
    for id in IDS {
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/", || async { "hi" })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let addr = server.addr();
        let client = Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let before = client.get(format!("http://{addr}/")).send().await;
        assert_eq!(
            before.map(|r| r.status()).ok(),
            Some(StatusCode::OK),
            "{id} before the drop"
        );
        drop(server);
        tokio::time::sleep(Duration::from_millis(500)).await;
        let after = client.get(format!("http://{addr}/")).send().await;
        assert!(after.is_err(), "{id} still served after the drop");
    }
}

/// README "a request already in flight is still answered": a 1.5 s handler, the server dropped 300 ms into it, and the reply arrives whole, on
/// every adapter. The control is the same request with the server kept (it is answered too), so the test says only that a drop does not cut it.
#[tokio::test]
async fn a_request_in_flight_when_the_server_is_dropped_is_still_answered_on_every_adapter() {
    for id in IDS {
        for dropped in [false, true] {
            let server = Server::with_adapter(id)
                .unwrap()
                .get("/slow", || async {
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    "done"
                })
                .bind("127.0.0.1:0")
                .await
                .unwrap();
            let url = format!("http://{}/slow", server.addr());
            let request = tokio::spawn(async move {
                let client = Client::builder()
                    .timeout(Duration::from_secs(10))
                    .build()
                    .unwrap();
                let reply = client.get(url).send().await.unwrap();
                (reply.status(), reply.text().await.unwrap())
            });
            tokio::time::sleep(Duration::from_millis(300)).await;
            if dropped {
                drop(server);
            } else {
                std::mem::forget(server);
            }
            let (status, body) = request.await.unwrap();
            assert_eq!(
                (status, body.as_str()),
                (StatusCode::OK, "done"),
                "{id}, dropped={dropped}"
            );
        }
    }
}

/// README "the request timeout (`timeout`, 30 s, until the response head arrives)", set on the builder: a peer that accepts the connection and
/// never answers ends in `Error::Timeout` after the builder's 300 ms, not after the 30 s default. A local silent listener, no network.
#[tokio::test]
async fn the_builders_request_timeout_ends_a_request_the_peer_never_answers() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _silent = tokio::spawn(async move {
        let (_conn, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_secs(30)).await;
    });
    let client = Client::builder()
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    let started = std::time::Instant::now();
    let err = client
        .get(format!("http://{addr}/"))
        .send()
        .await
        .unwrap_err();
    assert!(
        matches!(err, Error::Timeout(d) if d == Duration::from_millis(300)),
        "{err}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}

/// README "`read_timeout`, 30 s, between body chunks", set on the builder: a peer that sends the head and three body bytes of ten and then goes quiet
/// ends the read in `Error::ReadTimeout` at the builder's 300 ms, not at the 30 s default. A local listener, no network.
#[tokio::test]
async fn the_builders_read_timeout_ends_a_body_that_goes_quiet() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _quiet = tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (mut conn, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 4096];
        let _ = conn.read(&mut buf).await;
        let _ = conn
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc")
            .await;
        tokio::time::sleep(Duration::from_secs(60)).await;
    });
    let client = Client::builder()
        .read_timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    let res = client.get(format!("http://{addr}/")).send().await.unwrap();
    let started = std::time::Instant::now();
    let err = res.text().await.unwrap_err();
    assert!(
        matches!(err, Error::ReadTimeout(d) if d == Duration::from_millis(300)),
        "{err}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}
