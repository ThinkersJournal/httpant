// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the salvo adapter does that `cargo-mutants` found nothing else holding (`docs/MUTATION.md`): it counts the requests it has started,
//! so `shutdown` waits for them and returns as soon as they are done; a header timeout of zero means none; and the framing headers a handler
//! sets are never copied. Raw HTTP/1.1 over a socket, salvo only.
#![cfg(feature = "salvo")]

use std::time::{Duration, Instant};

use httpant_core::http::{HeaderMap, HeaderValue, StatusCode};
use httpant_server::{Limits, RunningServer, Server};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn serve(limits: Limits) -> RunningServer {
    Server::with_adapter("salvo")
        .unwrap()
        .limits(limits)
        .get("/slow", || async {
            tokio::time::sleep(Duration::from_millis(700)).await;
            "done"
        })
        .get("/ok", || async { "ok" })
        .get("/framed", || async {
            let mut headers = HeaderMap::new();
            headers.insert("transfer-encoding", HeaderValue::from_static("chunked"));
            headers.insert("content-length", HeaderValue::from_static("999"));
            (StatusCode::OK, headers, "hello")
        })
        .bind("127.0.0.1:0")
        .await
        .unwrap()
}

async fn read_to_end(stream: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut buf))
        .await
        .expect("the server did not finish the reply in 10 s")
        .ok();
    String::from_utf8_lossy(&buf).into_owned()
}

fn request(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shutdown_waits_for_the_request_in_flight_and_then_returns_promptly() {
    let srv = serve(Limits::default()).await;
    let mut conn = TcpStream::connect(srv.addr()).await.unwrap();
    conn.write_all(request("/slow").as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let began = Instant::now();
    srv.shutdown().await.unwrap();
    let took = began.elapsed();
    let reply = read_to_end(&mut conn).await;
    assert!(
        reply.starts_with("HTTP/1.1 200") && reply.ends_with("done"),
        "the request in flight must complete: {reply:?}"
    );
    assert!(
        took >= Duration::from_millis(300),
        "shutdown returned after {took:?}, before the request was done"
    );
    assert!(
        took < Duration::from_secs(5),
        "shutdown took {took:?}: the finished request was not counted out"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_header_timeout_of_zero_means_none() {
    let limits = Limits::default().header_read_timeout(Duration::ZERO);
    let srv = serve(limits).await;
    let mut conn = TcpStream::connect(srv.addr()).await.unwrap();
    for piece in [
        "GET /ok HTTP/1.1\r\n",
        "Host: localhost\r\n",
        "Connection: close\r\n",
        "\r\n",
    ] {
        conn.write_all(piece.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let reply = read_to_end(&mut conn).await;
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply:?}");
    srv.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_framing_headers_a_handler_sets_are_not_copied() {
    let srv = serve(Limits::default()).await;
    let mut conn = TcpStream::connect(srv.addr()).await.unwrap();
    conn.write_all(request("/framed").as_bytes()).await.unwrap();
    let reply = read_to_end(&mut conn).await.to_ascii_lowercase();
    let head = reply.split("\r\n\r\n").next().unwrap();
    assert!(head.starts_with("http/1.1 200"), "{reply:?}");
    assert!(!head.contains("transfer-encoding"), "{head:?}");
    assert!(head.contains("content-length: 5"), "{head:?}");
    assert!(!head.contains("999"), "{head:?}");
    srv.shutdown().await.unwrap();
}
