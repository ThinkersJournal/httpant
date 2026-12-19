kind: The `salvo` feature now needs `salvo_core` 1.3.0 or newer (the workspace floor was 1.2.2; Rust 1.95, as before); also tests and docs only: a mutation testing record (docs/MUTATION.md) with tests for the misses it found in the server, and README trial 6
---
The lockfile already resolved 1.3.0, so CI has built and tested it; the declared minimum now matches what is tested. The 1.3.0 release notes (read at github.com/salvo-rs/salvo/releases/tag/v1.3.0) include changes in places the adapter touches: H2/H3 timeout responses omit `Connection`, idle server tasks are reaped, HEAD falls back to GET, and a dot-segment guard. Conformance runs on salvo are in CI at this version.

No library code changed besides that floor: `cargo mutants` was run on five `httpant-server` files, and the 28 misses that can run on Windows now have a test each.
