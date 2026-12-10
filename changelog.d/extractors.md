kind: header, state, body, JSON and form extractors
---
A handler can now take, besides `Path`, `Query` and `PathParams`: `Headers<T>` (named headers as a struct), `HeaderMap`, `State<T>` (a value given once with
`Server::state` / `Router::state`), and, as its last argument, one extractor that reads the body (the new `FromBody` trait): `Json<T>`, `Form<T>`
(`Form<Vec<(String, String)>>` for field names not known in advance), `BodyText`, `BodyBytes` or `Body`. Body extractors stop at 2 MiB unless the type says
otherwise (`Json<T, 65536>`); the server's own body limit applies too. `Json` answers `415` without a JSON `Content-Type`, `413` over the limit, `400` for a
body that is not JSON and `422` for JSON that does not fit; `Form` the same for forms; `Headers` answers `400`; `State` nobody gave answers `500`. No
refusal repeats what the client sent. Local (`!Send`) handlers take them too; one that reads the body must be `Clone`. `httpant-core` now depends on
`serde_json`. The lock file moves `serde` to 1.0.230 (1.0.229 was yanked).
