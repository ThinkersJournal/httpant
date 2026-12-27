// SPDX-License-Identifier: MIT OR Apache-2.0
//! Without the `http2` feature of `httpant-server` no adapter but warp serves cleartext HTTP/2, and asking for it is the named error, not a quiet HTTP/1.1
//! server (`docs/CAPABILITY-MATRIX.md`, "Without the `http2` feature no adapter serves h2c"). `tests/h2c.rs` holds the feature-on side.
#![cfg(not(feature = "http2"))]

use std::time::Duration;

use httpant_server::Server;
use httpant_server::core::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Every adapter this build has.
const ADAPTERS: &[&str] = &[
    "hyper",
    #[cfg(feature = "axum")]
    "axum",
    #[cfg(feature = "actix-web")]
    "actix-web",
    #[cfg(feature = "poem")]
    "poem",
    #[cfg(feature = "salvo")]
    "salvo",
    #[cfg(feature = "warp")]
    "warp",
];

#[tokio::test]
async fn asking_for_h2c_is_the_named_error_on_every_adapter() {
    // warp is the exception: it serves h2c whatever the build and declares it, so asking is not an error (the test after the next one).
    for id in ADAPTERS.iter().filter(|id| **id != "warp") {
        let err = Server::with_adapter(id)
            .unwrap()
            .h2c(true)
            .get("/", || async { "ok" })
            .bind("127.0.0.1:0")
            .await
            .map(|_| ())
            .unwrap_err();
        assert!(
            matches!(&err, Error::H2cNotSupported { adapter } if adapter == id),
            "{id}: {err}"
        );
    }
}

/// What `id` answers the HTTP/2 preface plus an empty SETTINGS frame with, with no `h2c` asked for.
async fn answer_to_preface(id: &str) -> Vec<u8> {
    let server = Server::with_adapter(id)
        .unwrap()
        .get("/", || async { "ok" })
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let mut tcp = TcpStream::connect(server.addr()).await.unwrap();
    tcp.write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")
        .await
        .unwrap();
    tcp.write_all(&[0, 0, 0, 4, 0, 0, 0, 0, 0]).await.unwrap();
    let mut got = [0u8; 16];
    let n = tokio::time::timeout(Duration::from_secs(5), tcp.read(&mut got))
        .await
        .unwrap_or(Ok(0))
        .unwrap_or(0);
    server.shutdown().await.unwrap();
    got[..n].to_vec()
}

fn is_http2_settings(answer: &[u8]) -> bool {
    answer.len() >= 4 && answer[3] == 4 && !answer.starts_with(b"HTTP/")
}

/// Every adapter but warp: HTTP/1.1 or nothing, never HTTP/2.
#[tokio::test]
async fn the_preface_is_not_answered_with_http2_without_the_feature_except_by_warp() {
    for id in ADAPTERS.iter().filter(|id| **id != "warp") {
        let answer = answer_to_preface(id).await;
        assert!(
            !is_http2_settings(&answer),
            "{id}: answered HTTP/2 without the feature: {answer:?}"
        );
    }
}

/// warp's accept path is private, so HTTPAnt cannot refuse the preface for it with or without the feature (`docs/H2C-POLICY.md`); it is `yes`
/// whatever the build. This pins that, so the day a warp release changes it the test says so.
#[cfg(feature = "warp")]
#[tokio::test]
async fn warp_answers_the_preface_with_http2_even_without_the_feature() {
    let answer = answer_to_preface("warp").await;
    assert!(is_http2_settings(&answer), "warp: {answer:?}");
}

/// What warp declares is what it serves: asking for h2c is not an error without the feature, because warp serves it whatever the build, and the
/// connection that asked gets HTTP/2.
#[cfg(feature = "warp")]
#[tokio::test]
async fn warp_declares_cleartext_http2_in_every_build_and_serves_it_when_asked() {
    let server = Server::with_adapter("warp")
        .unwrap()
        .h2c(true)
        .get("/", || async { "ok" })
        .bind("127.0.0.1:0")
        .await
        .expect("warp declares h2c, so asking for it is not an error");
    let mut tcp = TcpStream::connect(server.addr()).await.unwrap();
    tcp.write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")
        .await
        .unwrap();
    tcp.write_all(&[0, 0, 0, 4, 0, 0, 0, 0, 0]).await.unwrap();
    let mut got = [0u8; 16];
    let n = tokio::time::timeout(Duration::from_secs(5), tcp.read(&mut got))
        .await
        .unwrap_or(Ok(0))
        .unwrap_or(0);
    server.shutdown().await.unwrap();
    assert!(is_http2_settings(&got[..n]), "warp: {:?}", &got[..n]);
}
