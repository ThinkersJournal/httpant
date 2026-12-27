kind: README wording and a read_timeout test (tests and docs only)
---
The `http2` table row now says actix-web has no HTTP/2 and that cleartext HTTP/2 is `Server::h2c(true)`; the h2c sentence and a stray capital are fixed; the README tagline and the EasyAnts card name the six libraries. New `readme_claims` test: `read_timeout` set on the builder ends a body that goes quiet at that value (red by name with the value ignored). No library code changes.
