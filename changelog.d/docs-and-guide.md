kind: docs.rs builds every feature; missing_docs lint on the published crates
---
docs.rs now builds the published crates with all features, so the `tls`, `https`, `http2` and adapter items are documented there. The
`missing_docs` lint is on; no item lacked documentation. Checked with a nightly `cargo doc` as docs.rs runs it, warnings denied.
