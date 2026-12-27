// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a handler sees as the request's URI for an HTTP/1.1 request: the target as it was sent (path and query), with no authority, whatever the
//! `Host` header says. warp has its own `Host` filter that gives HTTPAnt an authority for every request; the adapter uses it only for a request
//! with no `Host` header (HTTP/2), and this holds the other case, so an HTTP/1.1 request is not turned into an absolute-form one.
use httpant_client::Client;
use httpant_server::Server;
use httpant_server::core::Request;

/// hyper is the control: it never builds an authority for an HTTP/1.1 request.
const ADAPTERS: &[&str] = &[
    "hyper",
    #[cfg(feature = "warp")]
    "warp",
];

#[tokio::test]
async fn an_http1_request_reaches_the_handler_with_its_target_and_no_authority() {
    for id in ADAPTERS {
        let server = Server::with_adapter(id)
            .unwrap()
            .get("/a/b", |req: Request| async move {
                format!("{}|{:?}", req.uri(), req.uri().authority())
            })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let url = format!("http://{}/a/b?x=1", server.addr());
        let body = Client::new()
            .get(url)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert_eq!(body, "/a/b?x=1|None", "{id}");
        server.shutdown().await.unwrap();
    }
}
