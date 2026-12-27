kind: README wording and a read_timeout test (tests and docs only)
---
The `http2` table row now says actix-web has no HTTP/2 and that cleartext HTTP/2 is `Server::h2c(true)`; the h2c sentence and a stray capital are fixed; the README tagline and the EasyAnts card name the six libraries. New `readme_claims` test: `read_timeout` set on the builder ends a body that goes quiet at that value (red by name with the value ignored). No library code changes.
The earlier wording ("actix-web has no HTTP/2") in the h2c test comment of `httpant-server` 0.10.10, and in the capability matrix and H2C policy documents, was incorrect; it now says httpant serves actix-web without HTTP/2. The comment in the actix adapter now reads "served without HTTP/2". No behaviour changed.
