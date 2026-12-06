kind: A request with two `Host` headers is answered `400`
---
HTTPAnt now answers `400` to a request with more than one `Host` header line, on every adapter, before routing (RFC 9112 section 3.2). New `crates/httpant-conformance/tests/hardening_probes.rs` runs HTTP/1.1 framing shapes and HTTP/2 flood shapes on the adapters' default behaviour, each with a control; results in `docs/HARDENING-PROBES.md`. Verified: the duplicate-`Host` probe fails with the wrapper removed and passes with it.
