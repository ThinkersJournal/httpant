kind: README wording, tests and a warp fix
---
The `http2` table row now says actix-web is served without HTTP/2 and that cleartext HTTP/2 is `Server::h2c(true)`; the h2c sentence and a stray capital are fixed; the README tagline and the EasyAnts card name the six libraries. New tests: `read_timeout` set on the builder ends a body that goes quiet at that value; the body limit, the ACME challenge, the HTTPS redirect and the trusted-proxy `Origin` over cleartext HTTP/2; and `h2c(true)` with the `http2` feature off (CI runs the last one in the `httpant-server alone` step).

A code comment in `httpant-server` 0.10.10 and the capability matrix said actix-web has no HTTP/2; that was incorrect, actix-web 4.25 serves HTTP/2 by default and httpant leaves it off on purpose. The comment, the capability matrix and the H2C policy now say so. No actix-web behaviour changed.

The capability matrix said no adapter serves cleartext HTTP/2 without the `http2` feature; warp does, in 0.10.10 as well, and the matrix now says so.

warp's h2c declaration now matches what it serves.

With the `http2` feature off, `Server::h2c(true)` on a warp server is now accepted instead of returning `Error::H2cNotSupported`, because warp serves cleartext HTTP/2 in every build. This is not a breaking change: a call that returned that error now succeeds.

The HTTPS redirect now works for a warp server serving cleartext HTTP/2.
