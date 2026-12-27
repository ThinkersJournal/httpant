kind: tests and docs only
---
New `httpant-server` test `tests/h2c_without_http2.rs`: with the `http2` feature off, `h2c(true)` is `Error::H2cNotSupported` on every adapter and no adapter but warp answers the HTTP/2 preface with HTTP/2. The capability matrix said no adapter did; warp does, whatever the build, so that sentence now says so. No library code changes.
