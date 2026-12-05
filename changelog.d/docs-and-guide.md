kind: docs.rs builds every feature; missing_docs lint on the published crates
---
docs.rs now builds the published crates with all features, so the `tls`, `https`, `http2` and adapter items are documented there. The
`missing_docs` lint is on; no item lacked documentation. Checked with a nightly `cargo doc` as docs.rs runs it, warnings denied.

A production guide (`httpant::guide`) whose examples CI compiles and runs. The `Server::layer` documentation now says what it does:
a layer wraps every route, including those added after the call.
`SECURITY.md` now says what is defended by default, per adapter, and what is the caller's job.
An upgrade guide (`httpant::upgrading`): from `web-server-abstraction`, and what to check between published releases.
`.layer()` now accepts layers that answer with another body type, so `tower-http`'s trace and compression layers apply (they did not
compile before); any `http::Response` with a body of bytes is now `IntoResponse`. A test applies timeout, trace, CORS and compression on
every adapter. `Server` gains `put`, `patch` and `delete`, and `Router` gains `patch`. `CONTRIBUTING.md` described the old crate and is
rewritten. CI compares the public API with the published one (`cargo semver-checks`).
The entries for 0.5.19, 0.5.21, 0.5.22, 0.7.1, 0.7.5, 0.7.10, 0.9.0 and 0.9.2 now note the warp truncation fixed in 0.9.4.
