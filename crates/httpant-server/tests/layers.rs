// SPDX-License-Identifier: MIT OR Apache-2.0
//! The `tower-http` layers the design offers through `.layer()` (ROADMAP row 33): a request time limit, tracing, CORS and compression, applied
//! to a real server on every adapter this build has.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use httpant_client::Client;
use httpant_core::Request;
use httpant_core::http::StatusCode;
use httpant_server::{ADAPTER_IDS, Server};
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

#[tokio::test]
async fn a_timeout_layer_bounds_a_handler_on_every_adapter() {
    for id in ADAPTER_IDS {
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/stuck", || async {
                std::future::pending::<&'static str>().await
            })
            .get("/quick", || async { "quick" })
            .layer(TimeoutLayer::with_status_code(
                StatusCode::SERVICE_UNAVAILABLE,
                Duration::from_millis(300),
            ))
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let base = format!("http://{}", server.addr());
        let client = Client::new();
        let stuck = client.get(format!("{base}/stuck")).send().await.unwrap();
        assert_eq!(stuck.status(), 503, "{id}");
        let quick = client.get(format!("{base}/quick")).send().await.unwrap();
        assert_eq!(quick.text().await.unwrap(), "quick", "{id}");
        server.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn trace_cors_and_compression_layers_work_on_every_adapter() {
    let body = "compress me ".repeat(100);
    for id in ADAPTER_IDS {
        let traced = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&traced);
        let sent = body.clone();
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/", move || {
                let sent = sent.clone();
                async move { sent }
            })
            .layer(CompressionLayer::new())
            .layer(CorsLayer::permissive())
            .layer(
                TraceLayer::new_for_http().on_request(move |_: &Request, _: &tracing::Span| {
                    count.fetch_add(1, Ordering::SeqCst);
                }),
            )
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let url = format!("http://{}/", server.addr());
        let client = Client::new();

        let plain = client.get(&url).send().await.unwrap();
        assert!(plain.headers().get("content-encoding").is_none(), "{id}");
        assert_eq!(plain.headers()["access-control-allow-origin"], "*", "{id}");
        assert_eq!(plain.text().await.unwrap(), body, "{id}");

        let zipped = client
            .get(&url)
            .header("accept-encoding", "gzip")
            .send()
            .await
            .unwrap();
        assert_eq!(zipped.headers()["content-encoding"], "gzip", "{id}");
        let bytes = zipped.bytes().await.unwrap();
        assert!(bytes.starts_with(&[0x1f, 0x8b]), "{id}: not a gzip stream");
        assert!(bytes.len() < body.len() / 2, "{id}: {} bytes", bytes.len());

        assert_eq!(traced.load(Ordering::SeqCst), 2, "{id}");
        server.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn put_patch_and_delete_helpers_route_their_own_method() {
    let server = Server::new()
        .put("/x", || async { "put" })
        .patch("/x", || async { "patch" })
        .delete("/x", || async { "delete" })
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let url = format!("http://{}/x", server.addr());
    let client = Client::new();
    for (request, said) in [
        (client.put(&url), "put"),
        (client.patch(&url), "patch"),
        (client.delete(&url), "delete"),
    ] {
        let reply = request.send().await.unwrap();
        assert_eq!(reply.text().await.unwrap(), said);
    }
    assert_eq!(client.get(&url).send().await.unwrap().status(), 405);
    server.shutdown().await.unwrap();
}
