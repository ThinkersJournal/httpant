kind: tests and docs only
---
New `httpant-server` test `tests/h2c_without_http2.rs`: with the `http2` feature off, `h2c(true)` is `Error::H2cNotSupported` on every adapter. The capability matrix text for warp now matches what warp serves. No library code changes.
