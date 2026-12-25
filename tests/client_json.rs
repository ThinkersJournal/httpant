// SPDX-License-Identifier: MIT OR Apache-2.0
//! The client's `.json(&value)` and `.json::<T>()` against HTTPAnt's own server, which is what a stranger will do first: a request body written
//! as JSON is read by the server's `Json<T>`, and its `Json(value)` answer is read back into a type; and what the client says when the server
//! answers something that is not JSON.

use httpant::http::StatusCode;
use httpant::{Client, Error, Json, Server};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Names {
    names: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Count {
    count: usize,
}

#[tokio::test]
async fn a_json_request_is_read_by_the_server_and_its_json_answer_by_the_client() {
    let server = Server::new()
        .post("/count", |Json(n): Json<Names>| async move {
            (
                StatusCode::CREATED,
                Json(Count {
                    count: n.names.len(),
                }),
            )
        })
        .get("/plain", || async { "not json" })
        .get("/broken", || async {
            let mut headers = httpant::http::HeaderMap::new();
            headers.insert(
                httpant::http::header::CONTENT_TYPE,
                httpant::http::HeaderValue::from_static("application/json"),
            );
            (StatusCode::OK, headers, "{\"count\":")
        })
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    let base = format!("http://{}", server.addr());
    let client = Client::new();

    let reply = client
        .post(format!("{base}/count"))
        .json(&Names {
            names: vec!["x".into(), "y".into(), "z".into()],
        })
        .send()
        .await
        .unwrap();
    assert_eq!(reply.status(), StatusCode::CREATED);
    assert_eq!(reply.json::<Count>().await.unwrap(), Count { count: 3 });

    let reply = client.get(format!("{base}/plain")).send().await.unwrap();
    let err = reply.json::<Count>().await.unwrap_err();
    assert!(
        matches!(&err, Error::NotJson { content_type } if content_type == "text/plain"),
        "{err}"
    );

    let reply = client.get(format!("{base}/broken")).send().await.unwrap();
    let err = reply.json::<Count>().await.unwrap_err();
    assert!(matches!(err, Error::InvalidJson { .. }), "{err}");

    server.shutdown().await.unwrap();
}
