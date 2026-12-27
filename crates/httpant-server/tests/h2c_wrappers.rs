// SPDX-License-Identifier: MIT OR Apache-2.0
//! What `docs/H2C-POLICY.md` lists as not claimed: the body limit, the ACME challenge prefix, the HTTPS redirect and the trusted-proxy `Origin`
//! over cleartext HTTP/2 (`h2c(true)`), on the adapters that serve it. `tests/h2c.rs` holds the switch itself; `tests/http2.rs` holds the
//! limit over HTTP/2 on TLS.
#![cfg(feature = "http2")]

use std::time::Duration;

use http_body_util::{BodyExt, Empty, Full};
use httpant_core::{BoxFuture, Bytes};
use httpant_server::{ChallengeResponder, HttpsRedirect, RunningServer, Server, TrustedProxies};
use hyper::client::conn::http2;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::TcpStream;

const SWITCHABLE: &[&str] = &[
    "hyper",
    #[cfg(feature = "axum")]
    "axum",
    #[cfg(feature = "poem")]
    "poem",
    #[cfg(feature = "salvo")]
    "salvo",
    // warp serves h2c whether or not it is asked (`tests/h2c.rs`), so with `h2c(true)` it is in the same position as the others.
    #[cfg(feature = "warp")]
    "warp",
];

#[derive(Debug)]
struct Pending;

impl ChallengeResponder for Pending {
    fn key_authorization<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { (token == "tok1").then(|| "tok1.thumbprint".to_owned()) })
    }
}

async fn start(id: &str, proxies: bool, redirect: bool) -> RunningServer {
    let s = Server::with_adapter(id)
        .unwrap()
        .h2c(true)
        .get("/app", || async { "the app" })
        .post("/echo", || async { "posted" })
        .get("/origin", |req: httpant_core::Request| async move {
            match req.extensions().get::<httpant_server::Origin>() {
                Some(o) => format!("{:?}|{}|{}", o.scheme, o.client, o.via_trusted_proxy),
                None => "none".to_owned(),
            }
        })
        .acme_challenge(Pending);
    let s = if redirect {
        s.redirect_to_https(HttpsRedirect::new(["example.com"]))
    } else {
        s
    };
    let s = if proxies {
        s.trusted_proxies(TrustedProxies::none().parse("127.0.0.1").unwrap())
    } else {
        s
    };
    s.bind("127.0.0.1:0").await.unwrap()
}

/// One request over a prior-knowledge HTTP/2 connection: status, `Location` and body text.
async fn h2c<B>(
    server: &RunningServer,
    req: hyper::Request<B>,
) -> (u16, Option<String>, String, hyper::Version)
where
    B: hyper::body::Body<Data = Bytes> + Send + Unpin + 'static,
    B::Error: std::error::Error + Send + Sync + 'static,
{
    let tcp = TcpStream::connect(server.addr()).await.unwrap();
    let (mut sender, conn) = http2::handshake(TokioExecutor::new(), TokioIo::new(tcp))
        .await
        .unwrap();
    tokio::spawn(conn);
    let res = tokio::time::timeout(Duration::from_secs(10), sender.send_request(req))
        .await
        .expect("no answer over h2c")
        .expect("h2c request failed");
    let status = res.status().as_u16();
    let version = res.version();
    let location = res
        .headers()
        .get("location")
        .map(|v| v.to_str().unwrap().to_owned());
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        location,
        String::from_utf8_lossy(&body).into_owned(),
        version,
    )
}

fn get(host: &str, path: &str) -> hyper::Request<Empty<Bytes>> {
    hyper::Request::get(format!("http://{host}{path}"))
        .body(Empty::new())
        .unwrap()
}

#[tokio::test]
async fn the_body_limit_applies_over_h2c() {
    for id in SWITCHABLE {
        let server = start(id, false, false).await;
        // 3 MiB against the 2 MiB default: refused on its declared length, before any handler.
        let req = hyper::Request::post(format!("http://{}/echo", server.addr()))
            .header("content-length", 3 * 1024 * 1024)
            .body(Full::new(Bytes::from(vec![0u8; 3 * 1024 * 1024])))
            .unwrap();
        let (status, _, _, version) = h2c(&server, req).await;
        assert_eq!(version, hyper::Version::HTTP_2, "{id}");
        assert_eq!(status, 413, "{id}");
        server.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn the_challenge_is_answered_and_the_redirect_applies_over_h2c() {
    for id in SWITCHABLE {
        let server = start(id, false, true).await;
        // The challenge, even for a host the redirect lists: answered, never redirected.
        let (status, location, body, version) = h2c(
            &server,
            get("example.com", "/.well-known/acme-challenge/tok1"),
        )
        .await;
        assert_eq!(version, hyper::Version::HTTP_2, "{id}");
        assert_eq!(
            (status, location, body.as_str()),
            (200, None, "tok1.thumbprint"),
            "{id}"
        );
        // The redirect legs below are not asserted for warp (not settled yet; see docs/CLAIMS-CENSUS.md).
        if *id != "warp" {
            // A listed host on another path: redirected, method and target kept.
            let (status, location, _, _) = h2c(&server, get("example.com", "/app?x=1")).await;
            assert_eq!(status, 308, "{id}");
            assert_eq!(
                location.as_deref(),
                Some("https://example.com/app?x=1"),
                "{id}"
            );
            // An unlisted host is never redirected to.
            let (status, location, _, _) = h2c(&server, get("evil.com", "/app")).await;
            assert_eq!(status, 421, "{id}");
            assert_eq!(location, None, "{id}");
        }
        server.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn forwarded_headers_count_over_h2c_only_from_a_trusted_proxy() {
    for id in SWITCHABLE {
        // Peer 127.0.0.1 trusted: what it forwards is believed.
        let server = start(id, true, true).await;
        let req = hyper::Request::get(format!("http://{}/origin", server.addr()))
            .header("x-forwarded-for", "203.0.113.9")
            .header("x-forwarded-proto", "https")
            .body(Empty::<Bytes>::new())
            .unwrap();
        let (status, _, body, _) = h2c(&server, req).await;
        // Forwarded as https, so the redirect passes it through to the handler.
        assert_eq!(status, 200, "{id}: {body}");
        assert_eq!(body, "Https|203.0.113.9|true", "{id}");
        server.shutdown().await.unwrap();

        // Nobody trusted: the same headers are ignored (the peer is the client, the scheme is http).
        let server = start(id, false, false).await;
        let req = hyper::Request::get(format!("http://{}/origin", server.addr()))
            .header("x-forwarded-for", "203.0.113.9")
            .header("x-forwarded-proto", "https")
            .body(Empty::<Bytes>::new())
            .unwrap();
        let (status, _, body, _) = h2c(&server, req).await;
        assert_eq!(status, 200, "{id}: {body}");
        assert_eq!(body, "Http|127.0.0.1|false", "{id}");
        server.shutdown().await.unwrap();
    }
}
