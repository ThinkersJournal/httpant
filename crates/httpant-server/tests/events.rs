// SPDX-License-Identifier: MIT OR Apache-2.0
//! `Server::on_event` (ROADMAP row 28): a handler panic is reported on every adapter built in.

use std::sync::{Arc, Mutex};

use httpant_server::{ADAPTER_IDS, Server, ServerEvent};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn boom() -> &'static str {
    panic!("secret detail")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_handler_panic_is_reported_without_its_message_or_query() {
    for id in ADAPTER_IDS {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let server = Server::with_adapter(id)
            .expect("adapter")
            .on_event(move |e: &ServerEvent| sink.lock().unwrap().push(e.clone()))
            .get("/boom", boom)
            .bind("127.0.0.1:0")
            .await
            .expect("bind");
        let mut stream = tokio::net::TcpStream::connect(server.addr())
            .await
            .expect("connect");
        stream
            .write_all(b"GET /boom?token=abc HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n")
            .await
            .expect("write");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.expect("read");
        assert!(answer.starts_with(b"HTTP/1.1 500"), "{id}");
        assert_eq!(
            *seen.lock().unwrap(),
            [ServerEvent::HandlerPanicked {
                method: "GET".to_owned(),
                path: "/boom".to_owned(),
            }],
            "{id}"
        );
        server.shutdown().await.expect("shutdown");
    }
}
