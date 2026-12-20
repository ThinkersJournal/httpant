kind: tests and docs only
---
httpant-client: tests for the `proxy.rs` misses found by cargo-mutants (error text and cause, `Debug` without credentials, readiness of the routed connector, plain `http://` refused when a proxy is set, percent-decoding); `docs/MUTATION.md` gains the `proxy.rs` counts. No library code changes.
