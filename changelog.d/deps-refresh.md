kind: fixes and dependencies
---
Dependencies taken to their newest releases (`Cargo.lock` refresh, including hyper 1.13, actix-web 4.23, salvo_core 1.3 and rustls 0.23.49; `rlimit` requirement 0.11 to 0.12). No API change. Fixed: on the `actix-web` adapter (cleartext), a shutdown grace period over 30 s was cut to actix's own 30 s, and with `actix-server` 2.10.1 a request still running at the default 30 s got a closed connection instead of `503` (seen on Linux). One internal record moved out of the public tree.
