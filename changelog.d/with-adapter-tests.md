kind: breaking (minimum Rust 1.95), dependencies, tests and docs
---
**Breaking (pre-1.0 rule, second number):** the minimum supported Rust version is now **1.95** (was 1.89): `rust-version` in `Cargo.toml` and the `msrv` CI job. Reason: take the newest dependencies at all times, starting with `mime-infer` 4.1.0, which needs 1.95. `Cargo.lock` is refreshed (21 entries, including `tokio` 1.55.0, `actix-web` 4.24.2, `actix-http` 3.23.3). No API changes.

Also: `httpant-server` has a test that `Server::with_adapter_impl` keeps the adapter it is given (a cargo-mutants miss, now killed); `docs/MUTATION.md` records the `with_adapter` reruns by name.
