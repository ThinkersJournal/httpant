kind: tests and docs only
---
The capability matrix said no adapter serves cleartext HTTP/2 without the `http2` feature; warp does, in 0.10.10 as well, and the matrix now says so. A comment in `warp_adapter.rs` says the same. No behaviour changed.
