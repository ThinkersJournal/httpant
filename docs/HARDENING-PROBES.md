# Hardening probes (ROADMAP rows 39 to 41)

Measured 2026-12-06 at `7eadf7a` plus the duplicate-`Host` wrapper, Windows, loopback, all six adapters, by `crates/httpant-conformance/tests/hardening_probes.rs`
(`cargo test -p httpant-conformance --test hardening_probes -- --nocapture --test-threads=1`; one `PROBE` line per adapter and case). Every probe has a
control: a well-formed request answered `200` on the same kind of connection (HTTP/1.1), a valid HTTP/2 request answered on stream 1, and a second client
served while the first one stalls. **Run** means the probe sent the traffic and read the result; **read** means only the source or a README was read.

## HTTP/1.1 framing (row 40)

13 shapes, each followed on the same connection by `GET /smuggled`; the handler reads the whole body, so the framing is consumed before the answer.
"Refused" is a `400` or a closed connection. **Run.**

| Shape | hyper, axum, poem, salvo, warp | actix-web |
|---|---|---|
| two `Content-Length` that differ; list `0, 36`; `+36` | refused | refused |
| space before the colon in `Transfer-Encoding` | refused | refused |
| `Transfer-Encoding: xchunked`; `chunked, identity` | refused | refused |
| obsolete line folding | refused | refused |
| NUL in a header value | refused | refused |
| chunk size `+5`; chunk size over 64 bits | refused | closed with no answer |
| `Content-Length` with `Transfer-Encoding: chunked` | answered `200` once, `/smuggled` did **not** run (one answer on the connection) | refused |
| bare LF line endings | accepted, parsed the same way (`/smuggled` ran as its own request) | same |
| two `Host` headers | **was accepted** (RFC 9112 section 3.2: MUST be `400`); now `400` everywhere (`hosts.rs`) | refused |

Not defects by themselves: bare LF (RFC 9112 allows a recipient to take it) and `Content-Length` with `chunked` (answered once, no second request
executed). Both matter only behind a proxy that frames differently; keep the proxy strict. The duplicate-`Host` probe was checked to fail with the
wrapper removed (five adapters) and pass with it.

## HTTP/2 floods (row 41), cleartext only

actix-web cannot serve h2c, so it is **not probed**; the TLS listeners are **not probed**. **Run**, 100,000 frames or 64 MiB per flood:

| Flood | hyper, axum, poem, salvo, warp |
|---|---|
| rapid reset (HEADERS then RST_STREAM) | connection closed with GOAWAY `ENHANCE_YOUR_CALM` (11) after 65 to 347 streams |
| CONTINUATION without END_HEADERS, 16 KiB frames | connection closed with GOAWAY `PROTOCOL_ERROR` (1) after 7 to 15 frames (96 to 224 KiB) |
| SETTINGS, 100,000 empty frames | **not limited**: all accepted, connection still answers a PING |
| PING, 100,000 frames | **not limited**: all accepted, connection still answers a PING |

After all four, every adapter still served a new connection. The SETTINGS and PING floods were run with the client reading the answers; a client that
sends them and never reads (server memory held for the queued ACKs) is **not measured**.

## Slow reader, no write timeout (row 39)

A client pipelines twelve requests for a 96 MiB body and stops reading. **Run:** after 12 s hyper, axum, poem, salvo and warp still held the connection
and it still delivered data; actix-web had closed it. A second client was served meanwhile on all six. **Not established:** the probe cannot tell a
server blocked on a full send buffer from one that had simply finished, and not why actix-web closed. The rule stands as SECURITY.md says: HTTPAnt sets
no write timeout.
