kind: tests and docs only
---
Tests for the cargo-mutants misses in `httpant-server` (the salvo adapter's request counting, zero header timeout and framing headers; `Server` builder and `with_adapter`) and `httpant-core` (`Router` methods, rest captures, the `Allow` list, a bounded decode test); `docs/MUTATION.md` gains the `edge.rs`, `lib.rs`, `salvo_adapter.rs` and `router.rs` sections and the rerun counts by name; README says how the client sends a JSON body; fresh-eyes trial 7. No library code changes.
