# Claims census: `CAPABILITY-MATRIX.md` and `H2C-POLICY.md`

Read at `155851e` (2026-12-27). Method: every sentence of the two documents that says what the code does was mapped to a named test or run by **reading**
the test's name and body; nothing below was re-run for this census, so "held by" means "a test exists whose body asserts it", not "it passed today".
A row marked **UNTESTED** or **PARTLY** is a ROADMAP candidate. Case numbers are the `number:` of `crates/httpant-conformance/src/lib.rs`.

## `CAPABILITY-MATRIX.md`

| claim | held by | status |
|---|---|---|
| the server table equals the measurement; a stale table fails | `the_capability_matrix_document_is_current` (`conformance/src/lib.rs`), `HTTPANT_BLESS=1` rewrites (line 673) | held |
| a declared `yes` the suite cannot reproduce fails | `declared_capabilities_match_the_measured_ones` | held |
| client table equals the measurement | `declared_client_capabilities_match_the_measured_ones`, matrix-current test | held |
| streaming request / response bodies (case 8) | case 8 `streaming`, mutants `BufferResponseBody`, `BufferRequestBody` | held |
| graceful shutdown: in-flight completes, idle keep-alive closed, new connections refused, `shutdown()` returns after (case 9) | case 9, mutant `AbortOnShutdown` | held |
| "the default grace is 30 s" | `DEFAULT_SHUTDOWN_GRACE` compared to the constant in `readme_claims.rs:143`; wired at `adapter.rs:58` | **PARTLY**: the constant's value is asserted, a server built with no `shutdown_grace` call using it is only read (case 15 sets its own grace) |
| a request still running when the grace ends is ended | case 15 `shutdown-grace`, mutant `NoShutdownGrace` | held |
| `tls: yes` serves TLS 1.3 and 1.2, presents the given certificate, reports `https`, a cleartext client gets no HTTP answer (case 17) | `tls_case.rs` (TLS13 and TLS12 loops, `status != 200` check), mutant `ServeTlsInClear` | held |
| `tls: no` refuses to start with a TLS acceptor, by name | `tls_case.rs:129` path, `warp_refuses_a_tls_acceptor_by_name_and_never_serves_in_clear` (`tests/tls.rs`) | held |
| warp's `Accept` is private (`E0603`, "run: it does not compile") | `docs/TLS-ADAPTER-PROBES.md` only | **UNTESTED** (a recorded one-off run; re-check is the weekly warp watch) |
| actix-web TLS handshake 2035 ms behind six slow ones against 7 ms on hyper and axum | the numbers are a past measurement; the property they stand for is held by `a_slow_certificate_source_does_not_hold_up_another_clients_handshake` (`tests/tls_isolation.rs`) | held as a property, the two numbers are history |
| HTTP/2 over TLS (case 18): `yes` is given `h2` and answered over HTTP/2 reported `https`; `no` with TLS `yes` is given `http/1.1` | case 18 `http2-alpn`, mutant `OffersH2WithoutServingIt` | held |
| actix-web's HTTP/2 is the `h2` 0.3 line, which `cargo deny` fails on (RUSTSEC-2026-0258) | `no_h2_0_3_is_in_the_lockfile` (`readme_claims.rs`) holds the lockfile side; the advisory text is read from the advisory | held (lockfile), advisory not re-read |
| h2c off unless `Server::h2c(true)`; probe = preface + empty SETTINGS; `yes` = SETTINGS frame (case 19) | case 19 `h2c-switch`, mutants `H2cOnByDefault`, `IgnoresH2cRequest`; `tests/h2c.rs` | held |
| hyper, axum, poem, salvo: `no` by default, `yes` when asked | case 19; `h2c_is_off_by_default_and_http1_is_unaffected`, `a_real_http2_client_is_served_when_h2c_is_asked_for` | held |
| axum, poem, salvo have no library setting for it; HTTPAnt ends a connection that begins with the preface | `preface_guard.rs` unit tests (whole preface refused and none passed on; one byte at a time refused before complete; non-preface passes through; a connection ending inside the start is no error); "no library setting" is a read | guard held; "no setting" read |
| actix-web: `no`, asking is an error naming h2c | `actix_web_refuses_h2c_and_cannot_be_asked_for_it`, `h2c_from_settings_on_an_adapter_that_cannot_serve_it_is_a_named_error` | held |
| warp: `yes` by default and cannot be turned off (`h2c_refusable: No`) | `warp_serves_h2c_whether_or_not_it_was_asked_for`, case 19 (inverse check at `lib.rs:588`) | held |
| **without the `http2` feature no adapter serves h2c and `h2c(true)` is the named error everywhere** | `require_h2c` unit test with a fake adapter (`server/src/lib.rs:506`); every real adapter but warp sets `c.h2c = if cfg!(feature = "http2")` (warp declares `Yes` in every build, `warp_declares_cleartext_http2_in_every_build_and_serves_it_when_asked`); but `tests/h2c.rs` is `#![cfg(feature = "http2")]`, conformance builds with `http2` on, and CI's `--lib` and doctest steps do not call `bind` | **UNTESTED** on a real adapter (row below) |
| non-`Send` handlers (case 24): `yes` runs on the owning worker inside every wrapper; `no` refuses with `LocalHandlersNotSupported` | case 24 `local-handlers`, five mutants | held |
| cases 10, 11, 12 are required of every adapter | the case list (`number: 10..12`), run on every adapter by the case tests | held |
| the three parts of case 10 can fail; each mutant fails with the message naming its own defect | mutants `ForceConnectionClose`, `IgnoreConnectionClose`, `SkipExpectContinue`; test at `lib.rs:390` | held |
| client case 7: two requests to one host, one connection | `connection_reuse` (`client_suite.rs:804`) | held |
| client case 8: trusted cert fetched; untrusted, other host name, self-signed with no extra root refused before anything is sent | `client_suite.rs:907-976` (wrong name and untrusted each `Error::TlsHandshake`) | held |
| client case 9: IPv4, IPv6 and IPv4-in-IPv6 loopback literals and a name resolving to loopback are refused with no connection; the same peer answers a client not told to refuse | `client_private_guard` (`client_suite.rs:996`) | held for the literals read at lines 1018-1043; the IPv4-in-IPv6 and name cases not individually re-read here |
| the client "follows redirects" column is a probe, half-following is an error | `follows_redirect` (`client_suite.rs:1067`) | held |

## `H2C-POLICY.md`

| claim | held by | status |
|---|---|---|
| the guard passes every byte through and ends the connection when the first 14 bytes spell `PRI * HTTP/2.0` | `preface_guard.rs` tests (`PREFACE_START` is 14 bytes) | held |
| ... so it adds no delay for a slow client | the one-byte-at-a-time test shows refusal arrives before the preface is complete; no test measures a delay on a non-preface request | **PARTLY** (bytes pass unchanged is asserted, timing is not) |
| hyper: `http1_only()` on a cleartext connection unless asked | `hyper_adapter.rs:191`; case 19 observes the result | held (by behaviour) |
| table "Measured today": axum, poem, salvo, warp yes; hyper, actix-web no | the 0.5.x measurement; today's behaviour is case 19 with the switch, so the "yes by default" cells are history (the default is now off except warp) | history, superseded by the matrix |
| "no case exercises h2c" for body limits, header limits, redirect, ACME prefix, trusted-proxy `Origin` | `hardening_probes.rs` runs HTTP/1 and HTTP/2 probes with `start(id, h2c)`; `tests/h2c.rs` serves a real HTTP/2 client; none asserts limits, redirect, ACME or `Origin` over h2c by name | the document's "not claimed" still stands, and is **UNTESTED** (row below) |
| warp needs no wrapper; others' `Acceptor` wrapping | the "Step 1" table is a read of library sources at named versions (axum 0.8.9, poem 3.1.12, salvo_core 1.0.1, warp 0.4.3, hyper-util 0.1.21), "nothing was compiled or run" | read, by its own statement |
| "every cleartext connection pays a read of up to 24 bytes" (cost to measure) | the shipped guard reads 14 bytes (`PREFACE_START`); the 24-byte figure is from the plan, not the build | **stale text**, fix the number or say plan |
| a slow client sending fewer bytes than the preface must not be held longer than the library would | not tested | **UNTESTED** |
| "case 19 ... as case 18 does" and the 2026-11-01 PM ruling | decision records | not testable |

## Status of the rows below (2026-12-27)

- Row 1 (h2c without `http2`): test on branch `lane/h2c-no-http2`.
- Row 2 (limits, redirect, ACME prefix, `Origin` over h2c): test on branch `lane/h2c-wrappers`, on hyper, axum, poem, salvo and warp, all four claims including the HTTPS redirect (308 and `Location` for a listed host, 421 for an unlisted one). actix-web: not testable (no HTTP/2 is served; asking for h2c is refused by name, held by `tests/h2c.rs`).
- The h2c tests are `#[cfg(feature = "http2")]` and CI's `httpant-server` steps run `--lib` and doctests only, so they have run on the lane's machine only until a CI step runs them.

## New rows from this census

1. **h2c without the `http2` feature, on a real adapter**: `#![cfg(not(feature = "http2"))]` test in `httpant-server`: `Server::new().adapter("hyper").h2c(true).bind(..)` is `Error::H2cNotSupported`, and a cleartext listener answers the preface with HTTP/1.1 or closes. Needs a CI step that builds `httpant-server` without `http2` and runs integration tests (today's steps do not).
2. **Limits, redirect, ACME prefix and trusted-proxy `Origin` over h2c** on the four adapters that accept it (the document's own "not claimed" list).
3. **Default 30 s grace applied by a server that never called `shutdown_grace`**: needs a short-lived test of the wiring (a unit test of `ServeOptions::default().grace`, not a 30 s run).
4. **Slow non-preface client is not delayed by the guard** (bytes arrive at the library as sent).
5. **`H2C-POLICY.md` text**: the 24-byte figure and the "Measured today" table are plan-time; mark them as history.
6. **`docs/TLS-ADAPTER-PROBES.md` `E0603`** is a recorded run; keep it in the weekly warp watch.
