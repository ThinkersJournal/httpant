kind: Tests and docs only: mutation testing record (docs/MUTATION.md), tests for the misses it found in the server's limits, drain, TLS, preface guard and connection gate, and fresh-eyes README trial 6
---
`cargo mutants` was run on five `httpant-server` files; the 28 misses that can run on this box now each have a test, and `docs/MUTATION.md` lists what is still not shown caught. `docs/FRESH-EYES-TRIAL.md` has run 6, the README against the published 0.10.8 crates. No library code changed.
