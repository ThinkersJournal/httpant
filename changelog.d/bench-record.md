kind: benchmarks: where the actix-web ratio went at 0.10.3, recorded with its noise (docs only)
---
`docs/BENCHMARKS.md` records the four A/B series that followed the 0.10.1 re-run (medians, ranges, pass counts, box load) and states what they show (the drain from #71 about 0.06, `idle::wrap` about 0.025, the rest inside the spread) and what they do not. It also retracts the 0.10.1 section's "drift, not a single step". No code change.
