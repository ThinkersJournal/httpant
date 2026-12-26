kind: CI
---
The minimum-Rust CI job also checks `httpant-server` with every adapter feature on 1.95.0, so the README sentence "No feature needs a newer compiler" has a check behind it; run once by hand (rc 0) before this was added. `docs/MUTATION.md` records the `response.rs` and `error.rs` mutation runs (12 + 1 caught, 1 missed as reasoned equivalent).
