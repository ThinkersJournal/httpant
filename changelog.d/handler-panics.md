kind: a handler that panics is answered 500; warp no longer completes a cut body; salvo_core 1.2.2; Server::on_event
---
When a handler panicked, each adapter (hyper, axum, actix-web, poem, salvo, warp) closed the connection without a response; it now answers `500`
with an empty body (a `.layer()` that panics is covered too). The panic message is printed as before. Not covered: a build with `panic = "abort"`.

When a response body stream panicked, the warp adapter ended the stream normally, so the client saw a complete-looking truncated body; it now
drops the connection like the other adapters.

The `salvo` feature now needs `salvo_core` 1.2.2 or newer (Rust 1.95, as before). With `salvo_core` 1.0.1, a handler panic also left `shutdown()`
waiting out the whole grace period, because that connection was never counted as closed. Conformance case 26 on every adapter, with the mutant
`pass-handler-panics`.

`salvo_core` 1.2.2 serves HTTP/2 on a stream it did not terminate itself only with its `http2-cleartext` feature, which `http2` now turns on
(plain-text HTTP/2 is still refused unless `h2c(true)`). Published HTTPAnt versions that resolve `salvo_core` 1.2.2 lose HTTP/2 on salvo.

New: `Server::on_event` (and `ServeOptions::on_event`) reports a `ServerEvent` for a failed accept and for a handler panic. Failed accepts now
wait 5 ms, doubling to 1 s, on hyper, axum, poem, salvo and actix-web with TLS (hyper used to retry at once). actix-web without TLS and warp
accept inside their library and report no accept failure. Errors on open connections are not reported.
