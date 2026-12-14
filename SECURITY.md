# Security policy

## Supported versions

The latest release line receives security fixes. An older line receives a backport when the backport is small. When it is not, we do not attempt it: the advisory says that line is not fixed and recommends upgrading. No support period is promised.

## Reporting a vulnerability

Report privately through GitHub security advisories on this repository (Security tab, "Report a vulnerability"). Please do not open a public issue for a suspected vulnerability.

## What HTTPAnt defends, and what is yours

This describes a server and a client left at their defaults.

### Server: defended by default

| risk | what happens | adapters |
|---|---|---|
| oversized target, headers or body | refused with `414`, `431` or `413` (8 KiB, 64 fields, 16 KiB, 2 MiB) | all |
| a request body that stalls | the read fails with `408` after 60 s without data (idle time, not total time) | all |
| too many open connections | accepting pauses at 10,000 | all but **warp** (no limit) |
| a request head sent slowly | the connection is closed after 30 s (tested over HTTP/1.1 only) | hyper, actix-web, salvo; **not axum, poem, warp** |
| forged `X-Forwarded-For` / `-Proto` | ignored unless the peer is a proxy you listed | all |
| forged `Host` on the HTTPS redirect | `421` for a host you did not list | all |
| unsafe path captures (encoded `/`, `\`, NUL, `.`, `..`) | `400` before the handler; this covers captured values, not the rest of the path | all |
| error detail reaching the client | `httpant::Error` and extractor refusals answer in fixed words | all |
| a handler panic | `500` (not with `panic = "abort"`, which ends the process) | all |
| shutdown held by a stuck request | ended with `503` after 30 s | all |
| traffic recorded now and decrypted later by a quantum computer | the key exchange prefers `X25519MLKEM768` (aws-lc-rs); a peer without it gets a classical one, and a provider you install replaces the list | `tls` and `https` |
| old TLS, or a silent handshake | TLS 1.2 and 1.3 only; 10 s handshake limit; no certificate means a refused handshake; TLS asked of an adapter that cannot do it is an error at start | all that terminate TLS (**not warp**) |

The connection and head limits are detailed, with how they were measured, in [docs/LIMITS-BY-ADAPTER.md](docs/LIMITS-BY-ADAPTER.md).
On axum and poem, idle clients can fill the connection slots: put a proxy with its own head and idle timeouts in front of axum, poem or warp.

### Server: your job

- **Time limit for a handler:** none by default. `tower-http`'s `TimeoutLayer` through `.layer()` bounds the time until the response head; a body still streaming is not bounded by it.
- **A cut response to an HTTP/1.0 client:** if a response body of unknown length fails part way, five adapters can only close the connection, which in HTTP/1.0 is also how a complete body ends, so the client cannot tell. `actix-web` answers an HTTP/1.0 request with chunked framing instead. A proxy may speak HTTP/1.0 to you (nginx has done so unless `proxy_http_version 1.1` is set). Set the proxy to HTTP/1.1, or send a `Content-Length` when a short body would matter.
- **Slow readers and HTTP/2 floods:** HTTPAnt sets no write timeout by default and no HTTP/2 frame-rate limit. `Limits::write_idle_timeout` is an opt-in (not on warp, over TLS only on actix-web; it does not see HTTP/2 flow control). For untrusted clients set it, or put a proxy or limits in front.
- **Rate limits, per-client limits, authentication, authorisation, CSRF, CORS, security headers:** not provided (Tower layers apply through `.layer()`).
- **Certificates:** issuing, storing, renewing and revoking them is your `CertSource`'s job. The server asks for no client certificate.
- **Trusted proxies:** list only proxies that overwrite or append the forwarded headers.
- **Cleartext HTTP/2:** off by default, except on **warp** with the `http2` feature, which accepts it and cannot be told not to. Behind a proxy that inspects only HTTP/1.1, that matters.
- **The web library underneath:** request parsing, framing (including request smuggling) and HTTP/2's own flood limits are the library's defaults. HTTPAnt sets none of them: these are each library's defaults, measured in `docs/HARDENING-PROBES.md`; a request with two `Host` lines is answered `400` by HTTPAnt itself. Keep the library up to date.
- **Logging:** request paths, headers and bodies are client text; escape them.

### Client

Defended by default: certificate and host name are verified (feature `https`) with no switch to turn that off; connect, response-head and
body-idle timeouts are finite; `bytes()` and `text()` stop at 2 MiB; redirects are not followed; no proxy is read from the environment.

Yours: **certificate revocation is not checked**; there is no total time limit for a response that keeps trickling; a URL someone else chose
needs `refuse_private_addresses(true)` (off by default); with a proxy, the proxy must enforce its own destination rules.
