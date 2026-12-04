kind: docs.rs builds every feature; missing_docs lint on the published crates
---
docs.rs now builds the published crates with all features, so the `tls`, `https`, `http2` and adapter items are documented there. The
`missing_docs` lint is on; no item lacked documentation. Checked with a nightly `cargo doc` as docs.rs runs it, warnings denied.

A production guide (`httpant::guide`) whose examples CI compiles and runs. The `Server::layer` documentation now says what it does:
a layer wraps every route, including those added after the call.
`SECURITY.md` now says what is defended by default, per adapter, and what is the caller's job.
An upgrade guide (`httpant::upgrading`): from `web-server-abstraction`, and what to check between published releases.
