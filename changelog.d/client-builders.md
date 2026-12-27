kind: README wording and a read_timeout test (tests and docs only)
---
The `http2` table row now says actix-web is served without HTTP/2 and that cleartext HTTP/2 is `Server::h2c(true)`; the h2c sentence and a stray capital are fixed; the README tagline and the EasyAnts card name the six libraries. New `readme_claims` test: `read_timeout` set on the builder ends a body that goes quiet at that value (red by name with the value ignored). No library code changes.
A code comment in `httpant-server` 0.10.10 and the capability matrix said actix-web has no HTTP/2; that was incorrect, actix-web 4.25 serves HTTP/2 by default and httpant leaves it off on purpose. The comment, the capability matrix and the H2C policy now say so. No behaviour changed.
