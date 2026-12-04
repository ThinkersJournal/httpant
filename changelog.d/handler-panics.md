kind: a handler that panics is answered 500
---
When a handler panicked, each adapter (hyper, axum, actix-web, poem, salvo, warp) closed the connection without a response; it now answers `500`
with an empty body (a `.layer()` that panics is covered too). On salvo a panic also left `shutdown()` waiting out the whole grace period, because
salvo never counts that connection as closed (`salvo_core` 1.0.1). The panic message is printed as before. Not covered: a panic while a response
body is streaming, and a build with `panic = "abort"`. Conformance case 26 on every adapter, with the mutant `pass-handler-panics`.
