kind: TLS HTTP/2 flood probes (tests and docs only)
---
The hardening probes now run the HTTP/2 flood shapes through the TLS listeners (hyper, axum, poem, salvo; actix-web serves HTTP/1.1 only over TLS); results are in `docs/HARDENING-PROBES.md`. No library behaviour changed.
