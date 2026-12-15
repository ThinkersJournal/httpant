kind: docs: benchmarks re-run at 0.10.1, ROADMAP row 12 fourth capture
---
`docs/BENCHMARKS.md` gains the 0.10.1 re-run: every adapter's HTTPAnt-to-bare ratio is lower than in November, and actix-web's drop (about 0.77 to 0.61) is outside the measured noise; a bisect did not isolate a cause and none is claimed. ROADMAP row 12 records 10 more clean runs under 4-core load. One test (`h2_tls_parity`) now waits for the handler up to 5 s instead of a fixed 500 ms (a slow CI runner lost that race once). No library code changed.
