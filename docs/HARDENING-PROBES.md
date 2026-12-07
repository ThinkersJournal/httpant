# Hardening probes (ROADMAP rows 40 and 41)

Measured 2026-12-06 at `7eadf7a` plus the duplicate-`Host` wrapper, Windows, loopback, by `crates/httpant-conformance/tests/hardening_probes.rs`
(`cargo test -p httpant-conformance --test hardening_probes -- --nocapture --test-threads=1`; one `PROBE` line per adapter and case). Every probe has a
control: a well-formed request answered `200` on the same kind of connection (HTTP/1.1), or a valid HTTP/2 request answered on stream 1. **Run** means
the probe sent the traffic and read the result; **read** means only the source or a README was read.

HTTPAnt sets none of the limits below. They are each web library's own defaults, as measured here; keep the library up to date.

## HTTP/1.1 framing (row 40), run

Thirteen shapes on all six adapters, each followed on the same connection by `GET /smuggled`; the handler reads the whole body. Measured on the
adapters' default behaviour, the differing or malformed framings below were refused (a `400` or a closed connection): two `Content-Length` values that
differ, a `Content-Length` list that differs, a signed `Content-Length`, a space before the colon in `Transfer-Encoding`, an unknown or stacked transfer
coding, obsolete line folding, a NUL in a header value, a signed or overflowing chunk size.

- `Content-Length` together with `Transfer-Encoding: chunked`: answered once on five adapters, with no second request executed; refused on actix-web.
- Bare LF line endings: taken as line ends by all six, the same way.
- Two `Host` header lines: RFC 9112 section 3.2 says a server MUST answer `400`. HTTPAnt now does so itself, on every adapter, before routing
  (`crates/httpant-server/src/hosts.rs`). The probe was checked to fail with that wrapper removed and pass with it.

## HTTP/2 (row 41), run, cleartext

actix-web cannot serve h2c, so it is not probed here. On the five adapters that take h2c, a rapid-reset flood
(HEADERS then RST_STREAM) was cut off with GOAWAY `ENHANCE_YOUR_CALM` after a few hundred streams, and a CONTINUATION flood (a header block that never
ends) was cut off with GOAWAY `PROTOCOL_ERROR` after 7 to 15 frames of 16 KiB. After the floods every adapter still served a new connection.
SETTINGS and PING floods are run by the same test as well; flood handling is the library's own (see above).

### HTTP/2 over TLS (row 41), run

Measured 2026-12-07 at `850d72e` plus this change, Windows loopback, debug build, one run: the same four shapes through HTTPAnt's own TLS acceptor
with `h2` negotiated by ALPN (`tls_h2` in the same test file; control: a valid request answered on stream 1 before and after the floods).
actix-web is not probed: over TLS it serves HTTP/1.1 only (`docs/TLS-ADAPTER-PROBES.md`), so `h2` is not negotiated and the probe reports "not applicable".

- Rapid reset: hyper, axum, poem and salvo cut the connection after 105 to 1180 streams; GOAWAY `ENHANCE_YOUR_CALM` seen on all four.
- CONTINUATION flood: cut off after 7 to 18 frames of 16 KiB on all four (GOAWAY `PROTOCOL_ERROR` on hyper, axum and poem; salvo closed without one that the client saw).
- SETTINGS flood (100,000 empty frames): accepted by all four with no GOAWAY. The PING sent afterwards had not been acknowledged within 4 s on any of them (its
  acknowledgement queues behind the 100,000 owed); a new connection was served afterwards.
- PING flood (100,000 frames): accepted by all four, connection still answers.
- After all four, every adapter served a new TLS HTTP/2 connection.
