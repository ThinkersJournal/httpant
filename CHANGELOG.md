# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.11.1] - 2026-12-27

The minimum-Rust CI job also checks `httpant-server` with every adapter feature on 1.95.0, so the README sentence "No feature needs a newer compiler" has a check behind it; run once by hand (rc 0) before this was added. `docs/MUTATION.md` records the `response.rs` and `error.rs` mutation runs (12 + 1 caught, 1 missed as reasoned equivalent).
The README gains runnable examples (a `CertSource`, `http2` without `tls`, `*name`, `State`/`Form`, trusted proxies and `Origin`, the `IntoResponse` types) and says what the client's timeouts, `bind` and dropping the server do; new tests in `readme_claims` and the core extractors check those claims, and `docs/FRESH-EYES-TRIAL.md` records the reader trial (stopped at 7 rounds, not converged; last edits not re-read). Three README sentences are reworded so they cannot be misread (the line beside the `tokio` install, the request-target and query-string sentence, and the `root_store(RootStore::Os)` or `RootStore::Both` options); what they describe is unchanged. No library code changes.

## [0.11.0] - 2026-12-25

**Breaking (pre-1.0 rule, second number):** the minimum supported Rust version is now **1.95** (was 1.89): `rust-version` in `Cargo.toml` and the `msrv` CI job. Reason: take the newest dependencies at all times, starting with `mime-infer` 4.1.0, which needs 1.95. `Cargo.lock` is refreshed (21 entries, including `tokio` 1.55.0, `actix-web` 4.24.2, `actix-http` 3.23.3). No API changes.

Also: `httpant-server` has a test that `Server::with_adapter_impl` keeps the adapter it is given (a cargo-mutants miss, now killed); `docs/MUTATION.md` records the `with_adapter` reruns by name.

**Additive:** `httpant-client`: `ClientBuilder::resolver(impl Resolve)` and the `Resolve` trait (a host name in, addresses out) for tests and custom DNS. The private-address guard still wraps it: what a resolver returns is filtered like the system's answer (private addresses dropped, an answer that is only private is the `PrivateAddress` error), and the address a connection reaches is still checked, so the hook cannot be used to get past `refuse_private_addresses`. A resolver is asked for names only, never for an IP address written in the URL. No new dependency.

**Message text, docs and tests:** No API change. Message text of two errors now ends with what to do next (`Error::Tls`, `Error::InvalidHeader`), so the README line "every `httpant::Error` prints as a sentence that ends with what to do next" holds; a test builds every variant through a match with no wildcard. README: an axum example under "Choose the web library" (a `no_run` doctest, run by a conformance test) and `Server::adapter_id()`; the first screen says how to start a project and what `127.0.0.1:0` is; the actix-web HTTP/2 sentence says what the lockfile holds (read 2026-12-24). New tests for README claims: braces are literal in a route, every listed handler return type, the smaller body limit applies, a cert source is asked once per handshake, the client speaks TLS 1.2 and 1.3, a settings adapter id selects that adapter, one call raises a limit, `X-Forwarded-Proto` only from listed peers, warp refuses a TLS acceptor, the unknown-id message lists every adapter built, no `h2` 0.3 in `Cargo.lock`. Fresh-eyes trials 10 and 11.

## [0.10.13] - 2026-12-24

`httpant-client`: `RequestBuilder::json(&value)` writes a JSON body (and `Content-Type: application/json` unless one is set), and `ClientResponse::json::<T>()` / `json_limited::<T>(limit)` read a reply into a type after checking that it is declared JSON (`application/json` or `+json`), within the body limit. New `Error` variants (`Error` is `#[non_exhaustive]`): `JsonEncode`, `NotJson`, `InvalidJson`; none echoes the body. `serde` and `serde_json` are now direct dependencies of `httpant-client` (both were already in its dependency tree through `httpant-core`; no feature gate). README gains the example.

## [0.10.12] - 2026-12-22

Tests for the cargo-mutants misses in `httpant-server` (the salvo adapter's request counting, zero header timeout and framing headers; `Server` builder and `with_adapter`) and `httpant-core` (`Router` methods, rest captures, the `Allow` list, a bounded decode test); `docs/MUTATION.md` gains the `edge.rs`, `lib.rs`, `salvo_adapter.rs` and `router.rs` sections and the rerun counts by name; README says how the client sends a JSON body; fresh-eyes trial 7. No library code changes.

## [0.10.11] - 2026-12-20

httpant-client: tests for the `proxy.rs` misses found by cargo-mutants (error text and cause, `Debug` without credentials, readiness of the routed connector, plain `http://` refused when a proxy is set, percent-decoding); `docs/MUTATION.md` gains the `proxy.rs` counts. No library code changes.

## [0.10.10] - 2026-12-19

No library code changed. `docs/MUTATION.md` records the `hyper_adapter.rs` counts (24 missed to 6, the six named) and marks the `lib.rs`, `guard.rs` and `proxy.rs` re-runs as queued with no counts.

## [0.10.9] - 2026-12-19

The lockfile already resolved 1.3.0, so CI has built and tested it; the declared minimum now matches what is tested. The 1.3.0 release notes (read at github.com/salvo-rs/salvo/releases/tag/v1.3.0) include changes in places the adapter touches: H2/H3 timeout responses omit `Connection`, idle server tasks are reaped, HEAD falls back to GET, and a dot-segment guard. Conformance runs on salvo are in CI at this version.

No library code changed besides that floor: `cargo mutants` was run on five `httpant-server` files, and the 28 misses that can run on Windows now have a test each.

## [0.10.8] - 2026-12-18

`reconnect` (added in #115) now prints each failed try, and `reconnect_still_fails_when_nothing_is_listening` binds and closes a port and asserts that all five tries fail and the probe panics. Test only, no library change.

## [0.10.7] - 2026-12-18

The "cut request body" row waited for the handler to report what it saw. An adapter that drops the handler when the client resets the stream (salvo, on a loaded runner) never reports, so the row read "never finished" and the parity matrix failed. The echo handler now records its own drop, and a dropped handler counts as the same answer as one handed the body error. A handler that neither ends nor is dropped is still "never finished". Test only, no library change. The probe also retries a later connection up to five times before calling it failed, since a loaded runner can fail one connect after the server has already negotiated h2.

## [0.10.6] - 2026-12-17

The `deny` job runs cargo-deny from the checksummed release binary of CodeRipper's composite action (cargo-deny 0.20.2, SHA-256 checked, no Docker Hub pull, which throttles) instead of the EmbarkStudios Docker image. The job name, the checks and `deny.toml` are unchanged.

— lane: coderipper

## [0.10.5] - 2026-12-16

From the fresh-eyes trial of 0.10.0 (`docs/FRESH-EYES-TRIAL.md`, run 5): the README now lists every feature in one table under Install, says near Install that `tls` and `https` need a C compiler, that examples using `serde_json` or `serde` need them added, and that an example goes in `src/main.rs` or `src/bin/<name>.rs`. No code change.

## [0.10.4] - 2026-12-16

`docs/BENCHMARKS.md` records the four A/B series that followed the 0.10.1 re-run (medians, ranges, pass counts, box load) and states what they show (the drain from #71 about 0.06, `idle::wrap` about 0.025, the rest inside the spread) and what they do not. It also retracts the 0.10.1 section's "drift, not a single step". No code change.

## [0.10.3] - 2026-12-16

Since 0.7.10 (#71) every request passed through `drain::wrap`, which cost actix-web about 0.10 of its HTTPAnt/bare ratio (A/B: eca11ae with
the wrap removed 0.79, eca11ae 0.695, bc8826c 0.795). The drain is now a service of its own: a request with no `Content-Length` (or 0) and no
`Transfer-Encoding` goes straight to the inner service, with no clone, no extra future and no shared body. Requests that can carry a body are
drained exactly as before (caps, timeout, `Connection: close` unchanged). This partly recovers the ratio (actix-web constant route, 8 passes:
bc8826c 0.78, main 0.645, this change 0.685); it does not close the gap, and no cause is claimed for the rest.

## [0.10.2] - 2026-12-15

`docs/BENCHMARKS.md` gains the 0.10.1 re-run: every adapter's HTTPAnt-to-bare ratio is lower than in November, and actix-web's drop (about 0.77 to 0.61) is outside the measured noise; a bisect did not isolate a cause and none is claimed. ROADMAP row 12 records 10 more clean runs under 4-core load. One test (`h2_tls_parity`) now waits for the handler up to 5 s instead of a fixed 500 ms (a slow CI runner lost that race once). No library code changed.

## [0.10.1] - 2026-12-15

A new h2-over-TLS parity test (`h2_tls_parity.rs`: cut and stalled request bodies, a failing response body, a panic, limits, a silent connection; all agree across the adapters that negotiate h2) and a Linux test (`crates/httpant-conformance/tests/accept_failure.rs`) makes a real `accept()` fail with `EMFILE` on hyper, axum, poem and salvo and checks that `ServerEvent::AcceptFailed` is reported and the waiting connection is served once descriptors return. Design section 9 no longer promises a `.native(..)` escape hatch that was never built, ROADMAP row 24 no longer says row 23 stays unbuilt, and `Cargo.lock` moves autocfg, httpdate, hyper-rustls, impl-more, pem and tracing to their newest releases. No library code changed.

## [0.10.0] - 2026-12-14

rustls deprecated its `ring` provider, which has no post-quantum algorithms. The `tls` and `https` features now use `aws-lc-rs`, and the key exchange prefers `X25519MLKEM768`. **What breaks:** building either feature now compiles AWS-LC, a C library, so it needs a C compiler (NASM is not needed on Windows). A rustls `CryptoProvider` that the application installs as the process default is used instead of aws-lc-rs, including one installed for another library. The default build is unchanged. Tested: the negotiated group on server and client, with and without an installed provider; CI builds Windows with the prebuilt NASM objects, Linux, static musl (new job) and the minimum Rust version.

## [0.9.14] - 2026-12-13

A handler can now return `Json(value)` for any `serde::Serialize` value: `200` with `application/json`, or `(status, Json(value))` for another status. A value that cannot be written as JSON answers `500`, and a status or headers given around it are not applied to that `500`. Additive. Tested in core and, for `201`, on every adapter. The README and guide, which said there was no JSON response type, use it.

## [0.9.13] - 2026-12-13

Dependencies taken to their newest releases (`Cargo.lock` refresh, including hyper 1.13, actix-web 4.23, salvo_core 1.3 and rustls 0.23.49; `rlimit` requirement 0.11 to 0.12). No API change. Fixed: on the `actix-web` adapter (cleartext), a shutdown grace period over 30 s was cut to actix's own 30 s, and with `actix-server` 2.10.1 a request still running at the default 30 s got a closed connection instead of `503` (seen on Linux). One internal record moved out of the public tree.

## [0.9.12] - 2026-12-10

A handler can now take, besides `Path`, `Query` and `PathParams`: `Headers<T>` (named headers as a struct), `HeaderMap`, `State<T>` (a value given once with
`Server::state` / `Router::state`), and, as its last argument, one extractor that reads the body (the new `FromBody` trait): `Json<T>`, `Form<T>`
(`Form<Vec<(String, String)>>` for field names not known in advance), `BodyText`, `BodyBytes` or `Body`. Body extractors stop at 2 MiB unless the type says
otherwise (`Json<T, 65536>`); the server's own body limit applies too. `Json` answers `415` without a JSON `Content-Type`, `413` over the limit, `400` for a
body that is not JSON and `422` for JSON that does not fit; `Form` the same for forms; `Headers` answers `400`; `State` nobody gave answers `500`. No
refusal repeats what the client sent. Local (`!Send`) handlers take them too; one that reads the body must be `Clone`. `httpant-core` now depends on
`serde_json`. The lock file moves `serde` to 1.0.230 (1.0.229 was yanked).

## [0.9.11] - 2026-12-07

`Limits::write_idle_timeout` closes a connection whose writes make no progress for the given time. It is off by default. It is enforced on hyper, axum, poem and salvo, on actix-web over TLS only, and not on warp (`Capabilities::write_idle_timeout`); it does not see HTTP/2 flow control. Without it, as measured on all six adapters (0.9.10, Windows loopback, debug build, one run), a client that asked for a streamed body and never read it was still connected after 32 s, with the server holding the body after pulling about 1 MiB or less. The `warp` adapter now declares `connection_limit` and `header_read_timeout` as `No` without the `http2` feature too (they read `Unknown` there). The hardening probes also run the HTTP/2 flood shapes through the TLS listeners (`docs/HARDENING-PROBES.md`).

## [0.9.10] - 2026-12-06

`SECURITY.md` now states that HTTPAnt sets no write timeout and no HTTP/2 frame-rate limit, and advises a proxy or limits in front of untrusted clients. Documentation only; no code changed. Verified by reading the rendered line against the `Slow readers` entry it replaces.

## [0.9.9] - 2026-12-06

HTTPAnt now answers `400` to a request with more than one `Host` header line, on every adapter, before routing (RFC 9112 section 3.2). New `crates/httpant-conformance/tests/hardening_probes.rs` runs HTTP/1.1 framing shapes and HTTP/2 flood shapes on the adapters' default behaviour, each with a control; results in `docs/HARDENING-PROBES.md`. Verified: the duplicate-`Host` probe fails with the wrapper removed and passes with it.

## [0.9.8] - 2026-12-06

- New: a handler may return `(StatusCode, HeaderMap, T)` or `(StatusCode, [(HeaderName, HeaderValue); N], T)`. A header given there replaces the one of the same name that `T` sets; a repeated name is sent each time.
- New: `Body: From<String>`, `From<&'static str>`, `From<Vec<u8>>`, `From<Bytes>`.
- A type that is not a handler is now reported with what a handler must look like, the return type included.

## [0.9.7] - 2026-12-05

- New: `Server::adapter_id` says which web library a server runs on.
- `SECURITY.md`: an HTTP/1.0 client cannot tell a cut response of unknown length from a complete one (five adapters), and what to do.
- Guide: a JSON handler, and how the client sends headers and reads the status. README: how a server stays up; status, headers, JSON and shared state, with an example.

## [0.9.6] - 2026-12-04

- Fix: in every `httpant-server` release from 0.5.19 up to this one (published: 0.5.19, 0.5.21, 0.5.22, 0.7.1, 0.7.5, 0.7.10, 0.9.0, 0.9.2, 0.9.3, 0.9.4, 0.9.5) with the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a
  complete-looking truncated response; it now drops the connection. Cause: poem 3.1.12
  awaits a failed connection once more, and the last chunk is written then. Conformance case 26 now has a body source that reports an error;
  it failed on poem only before the fix. Upstream: https://github.com/poem-web/poem/issues/1260. With `panic = "abort"` the body is left unfinished instead.
- The CHANGELOG entries of those eleven releases now carry a sentence saying so.
- README: a compiled example of a path parameter, a request body and a body limit.
- `HANDOFF.md`, a working note, is no longer tracked.

## [0.9.5] - 2026-12-04

docs.rs now builds the published crates with all features, so the `tls`, `https`, `http2` and adapter items are documented there. The
`missing_docs` lint is on; no item lacked documentation. Checked with a nightly `cargo doc` as docs.rs runs it, warnings denied.

A production guide (`httpant::guide`) whose examples CI compiles and runs. The `Server::layer` documentation now says what it does:
a layer wraps every route, including those added after the call.
`SECURITY.md` now says what is defended by default, per adapter, and what is the caller's job.
An upgrade guide (`httpant::upgrading`): from `web-server-abstraction`, and what to check between published releases.
`.layer()` now accepts layers that answer with another body type, so `tower-http`'s trace and compression layers apply (they did not
compile before); any `http::Response` with a body of bytes is now `IntoResponse`. A test applies timeout, trace, CORS and compression on
every adapter. `Server` gains `put`, `patch` and `delete`, and `Router` gains `patch`. `CONTRIBUTING.md` described the old crate and is
rewritten. CI compares the public API with the published one (`cargo semver-checks`).
The entries for 0.5.19, 0.5.21, 0.5.22, 0.7.1, 0.7.5, 0.7.10, 0.9.0 and 0.9.2 now note the warp truncation fixed in 0.9.4.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.9.4] - 2026-12-04

When a handler panicked, each adapter (hyper, axum, actix-web, poem, salvo, warp) closed the connection without a response; it now answers `500`
with an empty body (a `.layer()` that panics is covered too). The panic message is printed as before. Not covered: a build with `panic = "abort"`.

When a response body stream panicked, the warp adapter ended the stream normally, so the client saw a complete-looking truncated body; it now
drops the connection like the other adapters.

The `salvo` feature now needs `salvo_core` 1.2.2 or newer (Rust 1.95, as before). With `salvo_core` 1.0.1, a handler panic also left `shutdown()`
waiting out the whole grace period, because that connection was never counted as closed. Conformance case 26 on every adapter, with the mutant
`pass-handler-panics`.

New: `Server::on_event` (and `ServeOptions::on_event`) reports a `ServerEvent` for a failed accept and for a handler panic. Failed accepts now
wait 5 ms, doubling to 1 s, on hyper, axum, poem, salvo and actix-web with TLS (hyper used to retry at once). actix-web without TLS and warp
accept inside their library and report no accept failure. Errors on open connections are not reported.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.9.3] - 2026-12-04

With `salvo_core` 1.2 or newer, the salvo adapter's HTTP/2 (TLS and cleartext) needs `salvo_core/http2-cleartext`; the `http2` feature now enables
it; before this version a fresh resolve with `salvo` and `http2` lost HTTP/2; workaround for older versions: `cargo update -p salvo_core --precise
1.0.1`. The `salvo` feature now needs `salvo_core` 1.2.2 or newer. Cleartext HTTP/2 is still refused unless `h2c(true)`.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.9.2] - 2026-11-25

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

The `portfolio` job now calls `ciresnave/coderipper/.github/workflows/portfolio.yml@467fd259` (CODERIPPER_VERSION 0.48.1) instead of `dc45e363`. One-line CI change, no code touched; verified by the advisory job at the new pin.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.9.1] - 2026-11-23

`Server::local_route` and `LocalHandlers::route` now accept, besides a function of the `Request`, a function of nothing or of one to four extractors (`Path`, `Query`, `PathParams`, or your own `FromRequest`), through the new `LocalHandler` trait: the counterpart of `Handler` for futures that are not `Send`. A failing extractor is answered instead and the handler does not run, as on any other route. Existing local routes compile unchanged (the generic parameters of the two methods changed from the handler and its future and response to the handler and a marker, so only a caller that named them with a turbofish is affected). Tested on actix-web against the same handler body on an ordinary route, and checked to fail with the refusal removed.

## [0.9.0] - 2026-11-22

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

A handler that returns a `1xx` status (`100`, `101`, `102`, `103`, any other) now gets `500 Internal Server Error` with no body on all six adapters, and one line on stderr the first time it happens in a process. Before, five adapters already answered `500` for every `1xx` except `101`, actix-web sent the `1xx` itself as the final answer (a client reads a bare `100 Continue` as interim and waits for the real answer), and all six wrote `101 Switching Protocols` although nothing had been upgraded (measured at `cbd8e47`, a raw-socket probe, `47aeafc` in the history). An interim status is not a final answer and HTTPAnt has no way to send a real interim response, so nothing legitimate is refused; final statuses are untouched. Conformance case 25 (25 server cases now) runs it on every adapter with the pass-through mutant `pass-interim-statuses`; the README case count is updated. PM ruling: pm-ants 2026-11-22.

LICENSE-APACHE is now byte-identical to the canonical Apache-2.0 text (sha256 `cfc7749b`, 11358 bytes); it was 7 bytes over.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.8.1] - 2026-11-21

Documentation only. ROADMAP row 9 (`Server::local_route`, #91) is marked done; row 12 records a third flake-hunt capture at `cbd8e47` (the whole-suite test pinned to 4 cores with 4 busy loops on them, 20 runs, 20 passed, 0 failed); new row 20 lists the 1xx statuses row 18 did not run and the local-handler extractors. No code changed.

## [0.8.0] - 2026-11-21

`Server::local_route(method, path, factory)` (and `LocalHandlers::route`, `ServeOptions::local_handlers`) registers a handler whose future need not be `Send` and whose state may be an `Rc` or `RefCell`: `factory` runs once on every actix worker thread (two on the cleartext listener, one on the TLS listener) and returns an async function of the `Request`. The actix-web adapter now declares `local_handlers: Yes`; every other adapter refuses a server that has a local route with the new `Error::LocalHandlersNotSupported` before it starts (`require_local_handlers`), and never runs the handler elsewhere.

How: the service stays `Send` and a local route is not a second service. The router holds, for each local route, an ordinary `Send` handler that finds the worker thread's instance in a thread-local and runs its future on that thread's `LocalSet`, so routing (one 404, one 405 with `Allow`) and all five wrappers (body limits, shutdown grace, ACME prefix, `Origin`, HTTPS redirect) are the ones every other route has; none was rewritten, and a local route cannot get round them. A request that is abandoned (body limit, end of the shutdown grace, client gone) aborts the local task, as dropping the future does on the `Send` path. A panic in a local handler is a `500`.

Conformance case 24 (`local-handlers`): an adapter declaring `No` must refuse with the named error; `Yes` must serve a local route with an `Rc` held across an await, route it (404, 405 with `Allow`), refuse a declared 3 MiB body with 413, believe a trusted proxy's forwarded headers for it, answer the ACME prefix before a local route on that very path, redirect a listed host to https and answer 421 for another, and end a local handler that never finishes at the end of the shutdown grace. Five mutants, each serving local routes on actix with one wrapper's setting off, fail it (`local-no-body-limit`, `local-ignores-proxies`, `local-no-challenge`, `local-no-redirect`, `local-no-grace`). The whole suite passes on all six adapters (329 s); `docs/CAPABILITY-MATRIX.md` re-blessed (actix-web: non-`Send` handlers `yes`). Breaking for code that builds the conformance crate's `App` or `Setup` by struct literal (new fields `local`, `challenge`, `https_redirect`). Not published.

## [0.7.26] - 2026-11-19

`readme_claims.rs` gains a test that waits out the default shutdown grace for real: a handler that never finishes holds one request on each of the six adapters (run at once, one 30 s wait); `shutdown()` returns after 29 to 40 s and the client is answered `503`. No library change. Passed on all six at `c5a8bde`.
Also `client_revocation.rs`: a private CA issues a leaf for 127.0.0.1 and revokes it in a CRL; a rustls verifier given the CRL refuses the leaf (control; without the CRL it accepts), and the HTTPAnt client, given the CA, still connects, as the README says (`rustls does not check revocation`). No library change.

## [0.7.25] - 2026-11-19

The README said the `actix-web`, `salvo` and `warp` features can need a newer compiler than the default build; measured on 1.89 with `--locked`, only `salvo` does (1.95, mime-infer 4.1.0), so the sentence now says that. The `Cargo.toml` comment gave salvo as 1.94 and is corrected; `docs/CAPABILITY-MATRIX.md` no longer says there is no grace period (it is 30 s by default). New test file `crates/httpant-conformance/tests/readme_claims.rs` holds nine README claims on every adapter: every status 200 to 599, unknown methods never answered as GET, the default limits and their refusals, forwarded headers ignored unless the peer is listed, no redirect unless asked, bearer and query kept out of `Debug` and errors, the private-address guard, the proxy acknowledgement. ROADMAP rows 18 (the audit, with what was run and what was only read) and 19 (run what was only read). No code path changes.

## [0.7.24] - 2026-11-17

`Cargo.lock` takes actix-http 3.21.0 -> 3.22.0; no manifest or source change. 3.22.0 still requires `h2` ^0.3.27 (optional), so ROADMAP row 15 stays a watch. Verified: clippy -D warnings, workspace tests with all features (no failures), cargo deny.

## [0.7.23] - 2026-11-16

The case-11 deadline in `httpant-conformance` `live.rs` goes from 8 s to 15 s (the serialising mutant still needs 20 s) and a timeout now says how many of the 1,000 requests were unanswered and the first ten; row 12 captured the 8 s deadline failing twice on hyper under load. README says 23 server and 9 client cases (was 18). Verified: fmt, clippy -D warnings, the conformance tests.

## [0.7.22] - 2026-11-16

`--features actix-web` without `tls` failed `clippy -D warnings` (unused `gate`) because the workspace build always enables `tls` through the conformance crate and so never built that combination. The connection-limit check still runs on both paths; CI now clippy-builds `httpant-server` with `actix-web` alone. Verified: that command fails on origin/main 00cef75 and passes here; all-features clippy and the actix tests pass.

— lane: httpant

## [0.7.21] - 2026-11-16

The conformance crate's `app`, `subject` and `mutants` modules no longer import each other in a ring (the shared `BODY_LIMIT` moved to a new `consts` module), and the actix adapter's `handle` is generic over the in-flight guard it holds, so `actix_adapter` no longer names `actix_tls`. Verified: fmt, clippy, tests with `tls` and without.

— lane: httpant

## [0.7.20] - 2026-11-16

The Portfolio job calls the shared workflow at coderipper c72a6e0 (0.47.5) instead of 33cc3b7 (0.43.49). The rule-id migration tool finds nothing to rename here: `.coderipper.toml` already uses a numbered id (SEC-002). No code or version change.

## [0.7.19] - 2026-11-15

Cargo.lock moves warp 0.4.3 to 0.4.4 (SSE line-ending fix, absent path_and_query normalised) and actix-http 3.20.4 to 3.21.0. No source change; actix-http still pulls h2 0.3 only behind its off `http2` feature, so ROADMAP row 15 is unchanged. Clippy, the workspace tests and cargo deny pass.

## [0.7.18] - 2026-11-14

ROADMAP row 12 now holds the first captured failure of `the_whole_suite_passes_on_every_adapter` (1 in 40 under CPU load at 325d578: case 11 on hyper, 1,000 requests not answered within 8 s) and what to do if it recurs; no code changed.

## [0.7.17] - 2026-11-13

ROADMAP rows 16 (body bounds on every adapter) and 17 (connection, header-read and body-read limits) are marked done with the PRs that closed them; no code changed.

## [0.7.16] - 2026-11-13

- **New limit (ROADMAP row 17, third slice; httpant#73):** `Limits::header_read_timeout` (default **30 s**, `Duration::ZERO` = off, off in `Limits::unlimited()`): a client that starts a request head and does not finish it in that time is cut off. Set on each library's own head timer, because HTTPAnt cannot see a head before the library has parsed it: hyper's `header_read_timeout` (with a tokio timer, which the adapter did not have), actix-web's `client_request_timeout` (plain and TLS listeners), salvo's `FuseConfig::http1_header_timeout`. **Not enforced on axum, poem and warp:** they give HTTPAnt no way to set one (axum and warp run hyper-util's builder with no hook; poem has only an activity-based `idle_timeout`, which would also end a quiet long-poll), so they keep their own default, which is none (measured); declared `header_read_timeout: No` (new `Capabilities::header_read_timeout`) and held by the case.
- **Changes defaults:** hyper had no head timeout and now has 30 s; **actix-web had 5 s and now has 30 s** (one setting everywhere it is enforced; lower `Limits::header_read_timeout` to keep the old figure); salvo was already 30 s. hyper and salvo also close an idle keep-alive connection at the same time (measured: 3.0 s at a 3 s setting); actix-web's idle keep-alive stays its own 5 s.
- Conformance case 23 `header-read-timeout` with the mutant `no-header-read-timeout`: a head that stops half way is cut off (closed or `408`) within the timeout on the three adapters that enforce it, a head finished in two pieces inside the timeout is served, and an adapter that declares `No` must still be waiting 2.5 s later. Passes on all six adapters on Windows, and on Ubuntu (WSL) for the reference. `docs/LIMITS-BY-ADAPTER.md` now has all three limits and both probes (40 s with no limit set; 12 s with a 3 s setting). Not tested: the head timeout on the TLS listeners (case is cleartext). Not published.

## [0.7.15] - 2026-11-13

- **New limit (ROADMAP row 17, second slice; httpant#73):** `Limits::max_connections` (default **10,000**, `0` = off, off in `Limits::unlimited()`). At the limit the accept loop stops accepting and clients wait in the operating system's queue until a connection closes; nothing is refused or dropped. One gate (`connections.rs`) that each accept loop passes through before it accepts; the slot rides with the connection's I/O and goes back when it is dropped. Enforced on hyper, axum, actix-web (its own `max_connections`, per worker, so the total rounds up to an even number), poem and salvo, cleartext and TLS; **not on warp**, whose accept loop is private to warp: declared `connection_limit: No` (new `Capabilities::connection_limit`) and held by the case.
- **Changes a default's behaviour:** a server that has more than 10,000 connections open at once now stops accepting past that, where before only the operating system and the library limited it. Raise it with `Limits::max_connections` (and `ulimit -n`) for a server that really holds more.
- **Open files, stated (PM condition 2026-11-12):** on Unix each connection is a file descriptor. If the soft limit is below `max_connections` + 256, HTTPAnt raises the soft limit to what it needs (never past the hard limit); if the hard limit cannot hold it, starting fails with the new `Error::ConnectionLimitTooHigh` (500; the message names the numbers and `ulimit -n`), not mid-run. New dependency on Unix only: `rlimit` 0.11 (MIT, Rust 1.65). Windows has no per-process limit to check. Tested here on Windows and on Ubuntu (WSL): `a_limit_the_process_cannot_hold_fails_at_start`.
- Conformance case 22 `connection-limit` with the mutant `no-connection-limit`: limit of four, four connections each answered and kept open, a fifth client gets no answer while they are open and is served when one closes; an adapter that declares `connection_limit: No` must serve the fifth at once. Passes on all six adapters on Windows and on Ubuntu; the mutant fails it. **Not tested:** the limit on the TLS listeners (the case is cleartext; the gate is the same code path).
- **`docs/LIMITS-BY-ADAPTER.md` (PM condition):** one table of which of the three limits HTTPAnt enforces and which it inherits, per adapter, with the measured default of each (header read: hyper, axum, poem, warp none within 40 s, salvo 30 s, actix-web 5 s). The header read timeout and idle keep-alive are the next slice. Not published.

## [0.7.14] - 2026-11-13

- **New limit, every adapter (ROADMAP row 17, first slice; httpant#73):** `Limits::body_read_timeout` (default **60 s**, `Duration::ZERO` = off, off in `Limits::unlimited()`): a request body that goes that long without any data, while a handler (or the drain) waits for the next piece, fails the read with the new `httpant_core::Error::BodyTimeout` (answered `408`; `BodyReadTimeout` is the marker a body reports, as `BodyLimitExceeded` is for the size limit; `Error` is `non_exhaustive`, so the variant is additive). An idle time, like nginx's `client_body_timeout`, not a total: an upload that keeps moving is never cut. The clock runs only while somebody waits for data, so a handler that does other work before it reads is not charged. One wrapper on the service every adapter runs (`idle.rs`), so it is HTTPAnt's own limit on all six, not something inherited from the libraries.
- **Changes a default's behaviour:** a client that stalls mid-body used to hold the handler for as long as the underlying server allowed (nothing in HTTPAnt bounded it, and the libraries differ); it is now cut at 60 s. A server that takes uploads over slow links with long pauses should raise it with `Limits::body_read_timeout`.
- Conformance case 21 `body-read-timeout` with the mutant `no-body-read-timeout` (a stalled body answered `408` within the timeout on every adapter; a body arriving in pieces for four times the timeout, each piece inside it, is read whole); the mutant fails it with "was waited for past 5 s". `Setup` gains a `limits` field so a case can pick the limits it serves with. Unit tests in `idle.rs` (stall, moving body, zero, the clock runs only while somebody waits). Not in this slice: the header read timeout and the connection limit (row 17, next slices), and a `ServerSettings` key for the new limits. Not published.

## [0.7.13] - 2026-11-13

- **Fix, actix-web adapter (httpant#72, ROADMAP row 16):** after it had answered a request whose body was not read to its end, actix-web lingered for its `client_disconnect_timeout` (its default is 5 s) reading and discarding whatever the client kept sending, **with no limit on the bytes**: measured, a 256 MiB flood (chunked and declared) at a 256 KiB drain cap was read whole on a quiet machine, with the drain on or off (the linger is a time bound, so how much it reads depends on how fast the client sends). The HTTP/1.1 listener now sets `client_disconnect_timeout(0)`, so the connection ends after the answer as on the other adapters. The TLS listener builds its `HttpService` directly and its default is already zero, so it never lingered. Nothing from actix's own payload configuration is wired (`PayloadConfig` and the server-level limits act on actix's extractors, which this adapter does not use): `Limits::max_body_bytes` and the drain cap are HTTPAnt's own wrappers, which the six adapters share.
- **Consequence, stated:** on actix-web too, a body larger than the drain cap is cut off at the cap with `Connection: close`, and a client still sending may not see the answer (the rule on every adapter); what actix's linger used to give by luck, a longer window for the answer to arrive, is gone. Bodies within the cap are drained by HTTPAnt first, so their answers arrive.
- Tested: `tests/drain_bounds.rs` `a_flooded_body_is_not_read_past_the_cap` now floods all six adapters twice (a chunked body a handler refuses, a declared 256 MiB the body limit refuses with `413`) and no longer skips actix-web; with the setting removed the declared flood fails on actix-web every time (3 of 3), and the chunked one only when the machine is quiet, which is why it is a time-dependent control and the fixed code is not.

## [0.7.12] - 2026-11-12

- **Docs only:** ROADMAP row 16 (actix-web reads an unread request body whole; wire `Limits::max_body_bytes` into its payload configuration, httpant#72) and row 17 (connection limit and header and body read timeouts as `Limits`, httpant#73), both `next` (PM TASK 2026-11-12). Not published.

## [0.7.11] - 2026-11-12

- **CI only, no library change:** the advisory `portfolio` job now calls `ciresnave/coderipper/.github/workflows/portfolio.yml@33cc3b7e` (coderipper 0.43.49, coderipper#307), replacing `4bcf55e4` (PM TASK 2026-11-12). Not published.

## [0.7.10] - 2026-11-12

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

- **Fix, every adapter (httpant-server; configurant's probe, httpant#70):** a handler (or a limit) that answered HTTP/1.1 without reading the request body, then had the connection closed with that body unread, lost its answer to a TCP reset on Windows: a refused `GET` with a 1 MB or 5 MB body showed the client `ConnectionAborted` and no status, 30 of 30 times (50 B and 70 KB bodies were answered; the 70 KB case reset only under full-suite load, so a smaller drain default is not the cure). The server now reads and discards the unread body before it sends the answer: up to `Limits::max_drain_bytes` (new, default 8 MiB, `0` turns it off) within `Limits::drain_timeout` (new, default 5 s); a body not finished by then makes the answer say `Connection: close`. One wrapper on the service every adapter runs (`ServeOptions::wrap`, new module `drain`), so all six adapters behave alike. Not drained: HTTP/2, a request with `Expect`, a declared length over the cap, a body something still holds (a response that streams it back), no body at all.
- **Not Breaking (PM ruling 2026-11-12):** no API is removed or changed, and `Limits` is `non_exhaustive`.

**Changes a default's behaviour, and has a cost surface:** refusals now read up to `max_drain_bytes` (8 MiB) and wait up to `drain_timeout` (5 s) before answering, where they used to be answered at once. The client chooses the body and how fast it arrives, so this is an amplification surface. What bounds it, measured: per connection, the server reads at most the cap (unit tests in `drain.rs`; `tests/drain_bounds.rs` floods 256 MiB at a 256 KiB cap and the client's writes fail long before it has offered it all) and spends at most `drain_timeout` on it (`tests/drain_bounds.rs` trickles a body one byte per 100 ms for six seconds at a 500 ms timeout and the refusal arrives at the timeout). Both tests were checked by widening the bound (cap `1 << 40`, timeout 20 s): each then fails. What does **not** bound it: HTTPAnt has no connection limit and no request-body read timeout of its own (nothing in the server crate sets one, and the adapters' own defaults apply), so the total is open connections times the per-connection bound, as it already was for any handler that reads a body: a slow client could hold such a handler for as long as it liked, where a refusal's drain now ends at 5 s. Lower the two limits (`Limits::max_drain_bytes`, `Limits::drain_timeout`) for a server that faces the open internet and has no proxy in front.
- **Known limit, actix-web:** after it has answered, actix-web reads a request body to its end whatever HTTPAnt did: with the drain on and with it off (`max_drain_bytes(0)`) it took all 256 MiB of the flood. That is the library's own behaviour below the service, so the cap cannot hold on that adapter (the timeout test holds on it). The flood test leaves actix-web out with this comment; it is the same hazard a declared-oversize `413` already had there. Not fixed here.
- Conformance case 20 `refusal-delivered` (a handler's `403` for a GET with a 1.5 MiB body and the body limit's `413` for a declared 5 MiB, sent paced and written whole before the answer is read) with the mutant `no-drain`: it fails the case with "no answer reached the client" on Windows and with a cut write on Linux (CI on both; the first version, which only read the answer last, did not fail the mutant on Linux, where the 403 stays readable after the reset). Unit tests in `drain.rs` for the cap, Expect, HTTP/2, declared length, no body and a handler that reads. Limit: a body larger than the cap is still cut off with `Connection: close`, and a client still sending may not see the answer; refusals the web library makes itself before the service runs (a malformed head) are not covered.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.7.8] - 2026-11-11

- **Tooling only, no library change (PM TASK, CireSnave 2026-11-12):** from here a PR adds one `changelog.d/<topic>.md` and never edits `CHANGELOG.md`, a `Cargo.toml` version or `Cargo.lock`; the PM stamps the number at merge with `python tools/stamp-version.py <version>`. Added `tools/stamp-version.py`, `tools/check-fragment.py`, `.github/workflows/changelog-fragment.yml` (a PR must carry exactly one fragment or bump the version itself) and `changelog.d/README.md`, copied from the portfolio kit (v3). Tested: with a throwaway fragment, `stamp-version.py 99.99.99 --dry-run` lists `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md` and nothing else; a real stamp on a scratch worktree left the old version in no manifest and no `Cargo.lock` entry, and `cargo metadata --locked --offline` held. No `=X.Y.Z` pins exist outside `docs/`, so no `tools/stamp-extra.txt`. Not published.

## [0.7.7] - 2026-11-11

- **ROADMAP corrected against the forge (docs only, PM TASK):** G8 now says the hub entry is flipped (easyants `registry.toml` has `repo = "ThinkersJournal/httpant"` and `card = "required"`, easyants#4 `e62bce9`); "nothing is published" and "the client speaks plain http only" were stale and are marked as written-then; rows 11 and 14 updated (14: published in 0.7.5, tag `v0.7.5`). Checked against crates.io (all four crates have 0.5.19, 0.5.21, 0.5.22, 0.7.1, 0.7.5), the repository's tags, and PRs #17, #18, #37 (merged). Not checked: the PM's acceptance of the patent sweep (G11, row 11) and row 12's flaky-test history, which only this repository records. Not published.

## [0.7.6] - 2026-11-11

- **Benchmark harness follow-ups, ROADMAP row 5 (`httpant-bench`, unpublished; no library change):** per-round figures kept and the table shows the worst and best per-round ratio (default 11 rounds); a second route, `GET /items/:id` with `Path<Item>` and a handler that computes, written natively for each bare library (`--routes constant,item`); the response checker no longer allocates; a **ceiling** server (a bare TCP server answering every read with the right bytes) run through the same generator (`--load-threads` to vary it). Measured at `033b949` on Windows: the ceiling (about 41,000 req/s) equals what the bare libraries reach, so the generator or the machine was the limit and the ratios of hyper, axum and poem are upper bounds; warp's 0.62 to 0.69 is below it and real. Numbers and caveats in `docs/BENCHMARKS.md`. CI: CodeRipper portfolio workflow pinned to `4bcf55e4` (PM TASK 2026-11-11). Not published.

## [0.7.5] - 2026-11-10

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

- **Client redirects, ROADMAP row 14 slice 3c (the last of row 14):** `ClientBuilder::follow_redirects(max)` and `RequestBuilder::follow_redirects(max)`; default `0` follows none and hands back the redirect, as before. Done in the client above the adapter, so every adapter behaves alike. `301`, `302`, `303`, `307`, `308` with a `Location` (absolute, `//host`, `/path`, relative, `?query`; dot segments resolved; fragment dropped). **Never from https to http** (new `Error::Redirect`, non-exhaustive so additive; HTTP 502 as a server error); more than `max` is an `Error::Redirect`, not a loop. **`Authorization`, `Proxy-Authorization`, `Cookie` and `Host` are dropped when the scheme, host or port changes** (stricter than the host alone: an `http` to `https` upgrade on the same host also drops them). `303`, and `301`/`302` after a `POST`, become a `GET` with no body and no `Content-*` headers; `307`/`308` keep method and body when the body is bytes; **a streamed body cannot be sent twice, so that redirect is not followed and comes back to you**. A redirect with no usable `Location` comes back too. The head timeout applies to each hop. Tested against a scripted TCP server and a TLS one (`tests/client_redirects.rs`, 9 cases; with the credential rule or the downgrade rule switched off the matching test fails). **Not tested:** the private-address guard on a hop after a redirect (it acts on every connection, but the test would need a public first hop); `ClientResponse` does not yet say which URL it came from. Not published.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.7.4] - 2026-11-10

- **Client proxy, ROADMAP row 14 slice 3b:** `ClientBuilder::proxy("http://[user[:password]@]host[:port]")` sends `https://` requests through an HTTP proxy by CONNECT (hyper-util `Tunnel`; TLS runs inside the tunnel, so the proxy sees the host and port only). User and password become `Proxy-Authorization: Basic` on the CONNECT request and never appear in `Debug` or an error. New `Error::Proxy` (a refused or failed CONNECT, or a setting that cannot be honoured; non-exhaustive enum, so additive; HTTP 502 as a server error). **A plain `http://` URL with a proxy set is an error, never sent around the proxy**; a proxy reached over `https://` is not supported yet; no environment variable is read. **Guard caveat made a rule:** `refuse_private_addresses(true)` with a proxy makes the guard judge the proxy's address (the proxy looks the target up), so `build` refuses the pair with `Error::Proxy` unless `guard_judges_proxy(true)` says that is meant. Tested against a CONNECT proxy and a TLS origin written in the test (`tests/client_proxy.rs`: credentials on the CONNECT, request inside the tunnel, 407, plain http refused, guard and proxy); with the tunnel bypassed 4 of 6 fail. Not published.

## [0.7.3] - 2026-11-10

- **Client https, ROADMAP row 14 slice 3a (OS root store):** `ClientBuilder::root_store(RootStore::Bundled | Os | Both)`; the default stays `Bundled` (Mozilla's roots, the same trust everywhere), `Os` trusts only the platform's store (Windows, macOS, the system bundle on Linux; `rustls-native-certs` 0.8, only in the `https` feature), `Both` trusts the two. An empty or unreadable store is a `Tls` error from `build`, never a client that trusts nothing, and never a quiet fall back to the bundled set. `add_root_pem` works with any choice. Without the `https` feature a non-default choice is an error that names the feature. Tested: the three choices build here, and the no-feature error; **not** tested: a real handshake against a CA that only the OS store trusts (nothing here can install one). Proxy and opt-in redirects (slices 3b, 3c) not started. Not published.

## [0.7.2] - 2026-11-10

- Docs only: ROADMAP row 14 no longer says slice 2 (private-address guard) is in review (published as 0.5.22); HANDOFF rewritten after 0.7.1 was published. Not published.

## [0.7.1] - 2026-11-08

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

- Fix: `ServerCert::from_pem` and `from_der` refused a certificate carrying a **critical** `acmeIdentifier` extension (RFC 8737, which requires it critical) with "private key does not match the certificate", so a TLS-ALPN-01 challenge certificate could not be built. Cause: they called rustls `CertifiedKey::keys_match`, which parses the certificate like a validator and rejects any critical extension it does not know. They now compare the private key's public key with the leaf's SubjectPublicKeyInfo directly (x509-parser, already a `tls` dependency); a mismatched key, an unparseable leaf, an empty chain and an unsupported key type are still refused. Reported by WebServAnt at 0.5.22. Red first: `a_certificate_with_an_acme_identifier_extension_is_accepted_critical_or_not` failed on `critical=true` before the change. Not published.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.7.0] - 2026-11-08

- **Breaking:** the minimum supported Rust version is now **1.89** (was 1.88; `rust-version` in `Cargo.toml`, and the `msrv` CI job). Reason: `cargo deny` reports RUSTSEC-2026-0446, -0448 and -0455 against `actix-http` 3.20.0 and RUSTSEC-2026-0447 against `actix-web` 4.18.1, and the patched `actix-http` 3.20.4 and `actix-web` 4.18.2 need Rust 1.89. `Cargo.lock` now takes those two versions; `cargo deny check` is clean again without touching `deny.toml`. The `actix-http/http2` feature stays off (3.20.4 still depends on `h2 ^0.3.27`; ROADMAP row 15 is unchanged). Not published.

## [0.6.2] - 2026-11-01

- HANDOFF rewritten to current state (0.6.0 h2c off by default, 0.6.1 `ServerSettings.h2c`, the ConfigurAnt 0.6.3 end-to-end try, watch conditions as `WAIT:` lines). New `tools/crate-newer.sh` (not packaged): exit 0 when crates.io reports another latest version of a crate, used by those lines; a `.gitattributes` keeps `*.sh` LF on Windows checkouts. Docs and a script, no library change. Not published.

## [0.6.1] - 2026-11-01

- `ServerSettings` gains `h2c` (optional bool): `Server::apply` turns cleartext HTTP/2 on or off from a configuration, as `Server::h2c` does in code. `true` on an adapter that cannot serve it is the named `H2cNotSupported` error at start, not a quiet HTTP/1.1 server. An absent field changes nothing. Not published.

## [0.6.0] - 2026-11-01

- **Breaking (pre-1.0: the second number): cleartext HTTP/2 (h2c) is off unless asked for (ROADMAP row 13, PM ruling 2026-11-01).** It hit axum, poem and salvo users who relied on h2c on a cleartext listener (it was on, by accident of their libraries). **Migration: to keep h2c, call `Server::h2c(true)`** (or `ServeOptions::h2c(true)`; feature `http2`). Ask with `Server::h2c(true)` / `ServeOptions::h2c(true)` (feature `http2`). hyper (as before), axum, poem, salvo and actix-web now refuse the HTTP/2 preface on a cleartext listener by default and serve HTTP/1.1 as always; axum, poem and salvo, whose libraries have no setting, are guarded below the library (`preface_guard.rs`: the bytes pass through unchanged and unbuffered, and a connection whose first bytes spell `PRI * HTTP/2.0` is ended). **warp cannot be made to refuse it** (its accept path is private): it still accepts h2c, declared as `h2c_refusable: No` and shown in the capability matrix. An adapter that cannot serve h2c (actix-web, or any adapter without the `http2` feature) answers `h2c(true)` with the new `Error::H2cNotSupported` at start. New capabilities `Capabilities::h2c` and `h2c_refusable`, `require_h2c`, conformance case 19 (two mutants: h2c on by default, h2c request ignored), `tests/h2c.rs` (a real HTTP/2 client over h2c on hyper, axum, poem and salvo). Not published.

## [0.5.34] - 2026-11-01

- **Settings (ROADMAP row 10, PM GO 2026-11-01):** `ServerSettings` (adapter id, `addr`, `shutdown_grace_secs`, `limits.max_uri_len` / `max_headers` / `max_header_bytes` / `max_body_bytes`) is a plain serde struct and `Server::apply(&settings)` puts it on the builder, so a file, the environment or a command line (ConfigurAnt's `Config::deserialize::<T>()`, `toml`, `serde_json`) can configure a server with no dependency on any of them. An absent field keeps the default and anything set earlier in code; an unknown key is an error that names it; an unknown adapter id is an error, never a fallback; a setting cannot remove a limit or the grace, nor carry a certificate. `addr` is carried but not bound by `apply`. `httpant-server` gains `serde` (derive) as a normal dependency (it was a dev-dependency; already in the lock file). Not tested against ConfigurAnt itself. Not published.

## [0.5.33] - 2026-11-01

- ROADMAP row 13, step 1 (PM ruled 2026-11-01: opt-in, off by default): `docs/H2C-POLICY.md` records, from reading the sources (not run), that axum 0.8.9, poem 3.1.12, salvo_core 1.0.1 and warp 0.4.3 have no setting to refuse the h2c preface; axum, poem and salvo can be handled by wrapping their public accept path, warp cannot (private `Accept`). Docs only, no code change. Not published.

## [0.5.32] - 2026-10-31

- HANDOFF rewritten to current state (0.5.23 to 0.5.31 merged, rows 9, 10 and 13 waiting on the PM, peers retired for Synapse). ROADMAP row 4 says slices (a) and (b) are done and no longer says "PR open" for work that has merged; row 15 and the warp TLS blocker re-checked (HANDOFF). Docs only, no code change. Not published.

## [0.5.31] - 2026-10-31

- ROADMAP row 13: `docs/H2C-POLICY.md` sets out the cleartext HTTP/2 options (refuse everywhere, leave per adapter, opt-in off by default) with the compatibility consequence of each and a recommendation (opt-in, after reading whether axum, poem, salvo and warp can refuse the preface). Options only: nothing built, nothing run. Docs only, no code change. Not published.

## [0.5.30] - 2026-10-31

- ROADMAP row 9: `LocalHandler` analysed (read, not built) and the result written into `docs/ACTIX-ADAPTER-NOTES.md`: the one `Send` service carries every wrapper (limits, shutdown, ACME prefix, `Origin`, redirect), so a `!Send` route would silently bypass them; recommendation to defer until a consumer names it. Docs only, no code change. Not published.

## [0.5.29] - 2026-10-31

- ROADMAP row 10: ConfigurAnt's API read (not run) at its `bb7545e` and the result written into design section 10, replacing "UNVERIFIED": settings can reach HTTPAnt through a plain serde struct with no dependency on ConfigurAnt (whose `rust-version` is 1.95). A recommendation, nothing built. Docs only, no code change. Not published.

## [0.5.28] - 2026-10-31

- **Extractors (ROADMAP row 7):** a handler can take `Path<T>`, `Query<T>` and `PathParams` (and your own type through the new `FromRequest` trait) as arguments, one to four of them, built before the handler runs. `Path<T>` and `Query<T>` deserialize with serde into a struct or map (`Option` fields are optional); numbers and other text-parsed types are parsed. A value of the wrong kind, a missing required query field, or query bytes that are not UTF-8 are answered `400` before the handler runs, with a message that never repeats what the client sent (tested); a `Path` field the route does not capture is the handler's mistake and is `500`, naming no field. A failing extractor means the handler does not run (tested). The same on every adapter (`tests/extractors.rs` runs hyper, axum, actix-web, poem, salvo and warp). `httpant-core` gains two dependencies already in the lock file (`serde`, `serde_urlencoded`); the `Request` and no-argument handler shapes are unchanged. Not published.

## [0.5.27] - 2026-10-31

- HANDOFF rewritten to current state (0.5.23 to 0.5.26 merged, roadmap has no `next` rows, watch rows named). Docs only, no code change. Not published.

## [0.5.26] - 2026-10-31

- **Benchmark harness (ROADMAP row 5):** new unpublished crate `httpant-bench` runs each adapter against the bare web library it wraps (hyper, axum, actix-web, poem, salvo, warp) on the same constant route, machine and load (64 keep-alive connections), alternating sides between rounds, checking every response. First measurement in `docs/BENCHMARKS.md`: HTTPAnt served 0.91 (hyper), 0.93 (axum), 0.81 (actix-web), 0.93 (poem), 0.90 (salvo) and 0.69 (warp) of the bare library's requests per second; p99 latency 10 to 60 percent higher. The doc says what that supports and what it does not (the load generator may be the limit; spread not kept). A short run of all twelve servers is a test, so the harness is compiled and run in CI. No change to any published crate.

## [0.5.25] - 2026-10-31

- **actix-web now terminates TLS (`tls: yes`; HTTP/1.1 only, `http2: no`)**, the optional "clean route" `docs/TLS-ADAPTER-PROBES.md` described. `HttpServer` cannot take a stream already through the handshake, so for TLS the adapter skips it: HTTPAnt's own acceptor (the one hyper, axum, poem and salvo use) accepts and handshakes in tasks on the caller's runtime, and hands each finished stream to `actix_http::HttpService` over the same `actix_web::App` default service on an actix thread, as HTTP/1.1. So a slow certificate source costs only its own handshake (the spike had blocked an actix worker: 2035 ms for a fast handshake behind six slow ones), and the audit events come from HTTPAnt's acceptor. Cleartext still uses `HttpServer` with two workers; **the TLS listener is one actix thread**, so a TLS actix-web server is not multi-core. Cleartext h2c stays `no`. **HTTP/2 is deliberately not offered:** `actix_http`'s HTTP/2 is `h2` 0.3, and with it on `cargo deny` fails on RUSTSEC-2026-0258 (empty DATA frames queued without limit, low severity, patched only in `h2` 0.4.16, no 0.3 fix); I turned it on, saw `cargo deny check advisories` fail, and left the `actix-http/http2` feature off rather than touch `deny.toml`. No new crates (actix-http and actix-service were in the graph already); the workspace names them as dependencies of the `actix-web` feature.
- **Evidence:** conformance case 17 runs on actix-web (its mutants still fail) and case 18 on its `tls: yes`, `http2: no` branch (the first adapter on it); `tests/tls.rs` includes it; new `tests/tls_isolation.rs` (a fast handshake while six wait 1500 ms on the certificate source must take under half of that, on every TLS adapter, with a control that the slow ones were slow) and `tests/tls_shutdown.rs` (graceful shutdown over TLS on every TLS adapter: the request in flight completes, an idle keep-alive connection is closed, `shutdown` returns after; removing the wait for requests in flight fails it on actix-web only). The capability matrix, README and probe notes say actix-web terminates TLS. Not published.

## [0.5.24] - 2026-10-31

- Documentation only: an internal record updated. No code changed. Not published.

## [0.5.23] - 2026-10-31

- Documentation only: ROADMAP row 12 (the once-seen failure of `the_whole_suite_passes_on_every_adapter`) now records the measurement asked for: 40 consecutive runs of that test under 32 saturating CPU-bound processes on a 32-core Windows machine at `6d564a0`, all passed, 33 s to 45 s each. Not reproduced, and not claimed fixed; the row stays on watch, and the test's failure message already names the adapter and the failing cases. No code changed. Not published.

## [0.5.22] - 2026-10-31

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

- **The client's private-address guard (slice 2 of the client-https design; WebHostAnt need 10).** `Client::builder().refuse_private_addresses(true)` (off by default) makes the client refuse, with the new `Error::PrivateAddress`, to connect to loopback, private-network, link-local (the cloud metadata address 169.254.169.254 among them), carrier-grade-NAT, multicast, documentation and reserved addresses. It is checked on the address actually connected to, in three places: the name lookup keeps only public answers (so a name that resolves to a private address, or to a public and a private one, gets no private address to try and there is no second lookup to change), an IP literal in the URL is refused before connecting (hyper-util never sends a literal to the resolver), and the connection is looked at once more after it is made, before TLS and before any request byte. An IPv4 address inside an IPv6 one (`::ffff:10.0.0.1`, NAT64 `64:ff9b::/96`, 6to4 `2002::/16`) is judged as the IPv4 address. With the guard off both wrappers pass everything through, so there is one connector path, not a guarded and an unguarded one. A followed redirect (not built yet) would go through the same connector. Through a proxy (not built yet) the address reached would be the proxy's, which the proxy slice must say.
- **Conformance: client case 9 `client-private-guard`.** A plain TCP peer on loopback counts connections; a guarded client must refuse an IPv4, an IPv6 and an IPv4-in-IPv6 loopback literal **and the name `localhost`**, each with `Error::PrivateAddress` and no connection made, while the same peer answers a client that was not told to refuse. New mutant `client-guard-checks-name-only` (turns away a private IP written in the URL and nothing else) fails it on the name. Unit tests cover the classification (a table of private addresses and of public ones next to them, including the range edges), the resolver on a mixed public and private answer (the shape a rebinding answer takes), the literal check (no connection made), and the post-connect look on its own with an unfiltered resolver (the backstop, with a positive control that the unguarded connector does connect). Not tested: a real DNS server changing its answer between two lookups (not reproducible in CI); the argument is that the filtered answer is the only list the connector tries.
- Not published. Slice 3 (OS root store, proxy, opt-in redirects) is not started.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.5.21] - 2026-10-31

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

- **The client calls `https://` (slice 1 of the client-https design, `docs/HTTPS-CLIENT-DESIGN.md`).** New cargo feature **`https`** on `httpant-client` and on `httpant` (off by default; without it an `https://` URL is the error ``scheme `https` is not compiled in: enable the `https` feature``): hyper-rustls on rustls 0.23 with the `ring` provider (as the server), TLS 1.2 and 1.3, the bundled Mozilla roots (`webpki-roots`), the certificate chain and the host name verified. There is **no switch to turn verification off** in the API. rustls **does not check revocation** (the README says so). `Client::builder()` is new: `connect_timeout` (default 10 s), `timeout` (response head, default 30 s), `read_timeout` (a body quiet between chunks, default 30 s), `add_root_pem` (trust a private CA, an empty or key-only PEM is an error); `Client::new()` has the same finite defaults. New `RequestBuilder::bearer` and `Client::patch`; `Authorization`, `Proxy-Authorization`, `Cookie` and `bearer` values are marked sensitive, so `Debug` never prints them, and `RequestBuilder` has a `Debug` that shows header names only.
- **Fixed: errors leaked the query string.** `Error::InvalidUrl` printed the URL as given, a `?token=...` included; it now prints scheme, host and path only (no user name, password, query or fragment). New errors name which step failed: `ConnectTimeout`, `ReadTimeout` (and the existing `Timeout` is the response head), `TlsHandshake` (a certificate that is untrusted, expired or for another name, ending with what to do), `SchemeNotCompiledIn`. Transport errors now carry their whole cause chain. `Error` is `#[non_exhaustive]`, so these are additions.
- **Conformance: client case 8 `client-https`** against a TLS server written in the suite (self-signed certificates): a trusted certificate for the right name is fetched over TLS; an untrusted one, one for another host name, and a self-signed one with no extra root are each refused with a TLS handshake error before any request is sent. Two new mutants that must fail it: `client-accept-any-certificate` and `client-ignore-host-name` (a verifier that forgives a name mismatch). The capability matrix's client TLS cell is now **measured** (`yes`). The mutants are built inside the unpublished conformance crate with its own rustls connector; the published client has **no** way to be handed a rustls configuration, so no consumer can supply a verifier.
- Not in this slice: the private-address guard (slice 2), the OS root store, proxies, opt-in redirects (slice 3). Cost of the feature, measured (Windows, `CARGO_BUILD_JOBS=2`, cold `cargo build -p httpant-client`): 39 to 51 crates (cfg-if, getrandom 0.2, hyper-rustls, ring, rustls, rustls-pki-types, rustls-webpki, subtle, tokio-rustls, untrusted, webpki-roots, zeroize) and 47 s to 63 s. Licences: ring is `Apache-2.0 AND ISC`, webpki-roots `CDLA-Permissive-2.0`, the rest ISC or MIT/Apache-2.0; `cargo deny check` passes unchanged. Minimum Rust 1.88 still holds with the feature on. Not published.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.5.20] - 2026-10-31

- Documentation only: `docs/HTTPS-CLIENT-DESIGN.md`, the design note for https in the client (options and a recommendation, nothing built), and ROADMAP row 14. HANDOFF rewritten. It records, against WebHostAnt's 13 needs: rustls with the `ring` provider (as the server), bundled roots by default with the OS store as an explicit choice, a cargo feature `https`, and a private-address guard that works in three places (a filtering resolver, a check of IP-literal hosts that never reach the resolver, a post-connect check), plus one defect found while reading: `Error::InvalidUrl` prints the whole URL, query string included. Not published.

## [0.5.19] - 2026-10-31

Known defect in this version, fixed in 0.9.4: when a response body stream panicked, the warp adapter ended the stream normally, so the client saw a
complete-looking truncated body (0.9.4 drops the connection like the other adapters).

- **Fix: the Windows leg of CI was red on `main` after the restructure (#37).** Two examples were both called `hello` (the root `httpant` one a stranger copies, and `httpant-server`'s), so both wrote `target/debug/examples/hello.exe` (cargo warned `output filename collision`) and on Windows, linking at the same time, one failed with `LNK1104: cannot open file ... hello.exe`. The server crate's example is now `server_hello` (`cargo run --example server_hello -p httpant-server`). The root example, the README and the hub card are untouched. Not published.

With the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a complete-looking truncated response
(0.9.6 drops the connection; https://github.com/poem-web/poem/issues/1260).

## [0.5.18] - 2026-10-31

- **The package, not the checkout** (first-release gate, EXPECTATIONS 6.24). Nothing is published and no adapter behaviour changed.
- **README.** The repository README was the old crate's known-issues page; it is now HTTPAnt's front page: the ten-line hello-world first (the one in `examples/hello.rs`, compiled and run by rustdoc as a doctest and by CI as an example), install, choosing the web library by id, what you get, **what it does not do yet**, status, and a pointer from `web-server-abstraction`. The old crate's known-issues text moved, with its wording unchanged, to `docs/WEB-SERVER-ABSTRACTION-KNOWN-ISSUES.md`. `crates/httpant-conformance/tests/readme_example.rs` keeps the README block, `examples/hello.rs` and the hub card (`easyants-card.toml`, `example_lines = [2, 11]`) the same program; changing one fails the test (checked by editing the example).
- **Metadata.** `readme`, `keywords`, `categories` and `rust-version` on all four publishable crates; `rust-version = "1.88"` is the default build (measured, kept by a new CI job; the optional adapters can need 1.89 to 1.95). The root `httpant` ships exactly 10 files (`include`: it was the whole repository). Each member crate gets a short README that points at `httpant`, and copies of both licence files, which CI compares with the repository's.
- **Hub card.** `easyants-card.toml` (status `ready`, install `cargo add httpant`, example `examples/hello.rs` lines 2 to 11). The hub registry entry still has no `repo`, so nothing reads the card until the first release.
- **Fresh-eyes trial, passed** (`docs/FRESH-EYES-TRIAL.md`): a fresh Sonnet agent given only the packaged README, offline, behind a directory source holding the four crates exactly as packaged, reached the example's result and the other two tasks first time with no error or warning. It found a **wrong claim in the README**: it said an unknown adapter id gets an error that lists the ids and the feature, but there are two errors (`unknown adapter ...: use one of [...]` for an id that does not exist; `adapter ... is not compiled in: enable the ... feature` for one whose feature is off). The README now quotes both. Also fixed from the trial: the first example's silence (exit status 0 is success), the second example (now the first program with one call changed, complete and a doctest), how to print an error, what `httpant::Result` is. A second run (PM: re-run on the revised package), a new agent on the re-packaged crates, **also passed** (all three tasks first attempt, no error or warning, both error messages matching the README character for character); it asked for an error-printing snippet (added, a third README doctest) and an explanation of `Origin` (added). The ROADMAP gains the first-release gate table.
- **CI.** `cargo publish --workspace --dry-run --locked` packages the four crates in dependency order (core, client, server, httpant) and builds each from its tarball, resolving the others from the tarballs just made; the licence-copy check; and an `msrv` job on Rust 1.88.0. Publish order, from that dry run: `httpant-core`, `httpant-client`, `httpant-server`, `httpant`; `httpant-conformance` is `publish = false`. Not published.

## [0.5.17] - 2026-10-31

- **Restructure only: `httpant` becomes the root package** of the repository. A stranger writes `use httpant::{Client, Server}` (the design's hello-world, which had no crate behind it: the name was claimed on crates.io at 0.0.0 but nothing in the workspace was called `httpant`). The root package is a thin facade: `httpant::Client`, `Server`, `ServerAdapter`, `ClientAdapter`, `RunningServer`, `ServeOptions`, everything `httpant-core` exports (`Result`, `Error`, `IntoResponse`, `Handler`, `Router`, the `http` types), and `httpant::server` / `httpant::client` for the rest of each half. Features forward to `httpant-server`: `axum`, `actix-web`, `poem`, `salvo`, `warp`, `tls`, `http2`; the hyper adapter is always there. `examples/hello.rs` is the ten-line hello-world (plus the licence header), compiled and **run** in CI (`cargo run --example hello -p httpant`, and `test = true`).
- **What moves: nothing.** `httpant-core`, `httpant-server`, `httpant-client` and `httpant-conformance` keep their names and paths under `crates/`; the workspace gains one member (the root package) and `default-members` lists all five, so `cargo build` / `cargo test` at the root cover what they covered before. Why the root, not `crates/httpant`: the EasyAnts hub card reads its example from a path matching `^(examples|tests)/` at the repository root (`easyants/src/lib/card.ts`), which a virtual workspace cannot offer, and a root package lets the README, the licences and `examples/` be the repository's own with nothing copied. No README, metadata or packaging change is in this PR (they follow). Not published.

## [0.5.16] - 2026-10-31

- Conformance: case 10 (`connection-handling`) now has mutants for all three of its parts (ROADMAP row 8); it had one, for keep-alive. `Connection: close` and `Expect: 100-continue` are decided by the HTTP/1.1 layer below the service, so no wrapper around the service can break them; the mutants are subjects. `mutants::serve_stripping` is a copy of the reference accept loop whose stream drops one whole header line (matched without case) from what the HTTP/1.1 layer reads, so that layer never sees it, with the real application running on top. `ignore-connection-close` strips `Connection: close` (the server keeps the connection open after it); `skip-expect-continue` strips `Expect: 100-continue` (no `100 Continue` is sent, so a client that waits for it before the body never gets it). Both fail case 10, and a new test checks that each of the three case-10 mutants fails with the message that names its own defect, so none can pass by failing somewhere unrelated. The capability-matrix doc's sentence saying these two parts could not be shown to fail is replaced. Conformance and docs only; no adapter changed. Not published.

## [0.5.15] - 2026-10-31

- Documentation only: rocket's refusal of extension methods is now **measured** (ROADMAP row 6; PM: "read, not run" is not acceptable for the release matrix). A throwaway probe ran a real rocket 0.5.2 with one route and a raw TCP client: `GET /` `200` (control), `PROPFIND /` and `FOO /` **`400 Bad Request`**, and `PATCH`, `CONNECT`, `TRACE` (known methods, no route) `404`. The `404` rows are the control for the `400`: the same route table answers a known method without a route with `404`, so the `400` is the method being refused. This confirms the source reading behind CHANGELOG 0.1.9 (an extension method never reaches a route, so conformance case 1 cannot pass); rocket stays out. The design note's row says "measured" and points at `docs/ROCKET-PROBE.md`, which holds the result and the whole probe so it can be re-run. Not covered: a rocket fairing or request guard that might see the request first, and later rocket releases. Not published.

## [0.5.14] - 2026-10-31

- **salvo serves HTTP/2 over TLS**, the last HTTP/2 item for the adapters that terminate TLS: every one of them (hyper, axum, poem, salvo) now offers `h2`. With the `http2` feature of `httpant-server` it enables salvo's own `http2`; salvo's connection builder reads the first bytes and serves HTTP/2 or HTTP/1.1, so HTTPAnt only has to offer `h2` on the listener it already owns (`salvo_tls.rs`). Declared `http2: Yes`. `tests/http2.rs` now runs on salvo as well: h2 negotiated and served, 8 concurrent streams, an HTTP/1.1 client on the same listener, and the 2 MiB limit answering `413` over h2. Salvo's builder also detects the h2 preface on cleartext, so its cleartext h2c answer **changed from `no` to `yes`** with the feature on (re-measured: the matrix now has axum, poem, salvo and warp accepting h2c, hyper and actix-web not).
- **The case-18 mutant needed a server of its own.** `offers-h2-without-serving-it` used salvo as the HTTP/1.1-only server behind an acceptor that offers `h2`; with salvo serving HTTP/2 no real adapter is HTTP/1.1-only on TLS any more. `mutants::serve_http1_only_behind_h2_offer` is a small hyper HTTP/1.1 server behind a TLS acceptor that offers `h2`; case 18 still fails on it and passes on the reference. The read-back test's ALPN expectation no longer has a salvo exception. Not published.

## [0.5.13] - 2026-10-31

- The cleartext HTTP/2 (h2c) difference between adapters is now **measured and shown** in the capability matrix (PM ruling: record it as measured, do not paper over it). A probe in the conformance suite (`h2_case::h2c_support`, field `Measured::h2c`) sends the HTTP/2 connection preface and an empty SETTINGS frame to a cleartext listener and reads the reply: an HTTP/2 SETTINGS frame is `yes`; HTTP/1.1 text, a closed connection or silence is `no`. It is a probe, not a case: nothing in the need list asks for h2c, so no adapter is failed for either answer. Result with the `http2` feature on: **axum, poem and warp accept h2c; hyper, actix-web and salvo do not.** Warp was not known to accept it before this. The matrix gets a *cleartext h2c (measured)* column and a note saying what `yes` and `no` mean and that the column does not say which is right. Documentation and a probe only; no adapter behaviour changed. Not published.

## [0.5.12] - 2026-10-30

- HTTP/2 over TLS (WebHostAnt need 12: offer `h2` and `http/1.1`, with the chosen protocol visible), first slice, behind the new `http2` feature of `httpant-server` (hyper's `http2`, hyper-util's `server-auto`; pulls the `h2` crate). New capability `Capabilities::http2`. `TlsAcceptor::alpn_protocols(&[..])` sets what the listener offers (default `http/1.1`); **an adapter sets it to what it really serves**, `h2` first only if it speaks HTTP/2. The hyper adapter uses hyper-util's auto connection builder on TLS connections (HTTP/2 when negotiated, HTTP/1.1 otherwise) and keeps cleartext listeners on HTTP/1.1. axum and poem hand their own connection builders the TLS stream and offer `h2` too. Declared `http2: Yes` (with `tls` and `http2` on): hyper, axum, poem. Declared `No`: salvo (HTTP/1.1 on TLS), actix-web and warp (no TLS). `read_back` now offers `h2` and `http/1.1`, so the ALPN it reports is the one the listener would choose.
- Conformance case 18 `http2-alpn` on every adapter, client = hyper's HTTP/2 client and tokio-rustls: `Yes` negotiates `h2` with a client offering `h2` and `http/1.1` and answers a request over HTTP/2 with the request reported `https`; `No` with TLS `Yes` negotiates `http/1.1` and answers over it, never an `h2` it cannot serve; TLS `No` has nothing to negotiate (case 17); `Unknown` fails. Mutant `offers-h2-without-serving-it` (salvo, which speaks HTTP/1.1 on TLS, behind an acceptor that offers `h2`) must fail it. Trying the same mutant on axum and on poem showed they *do* serve h2 when offered (the case passed on them), which is what made it safe to declare them `Yes`. `tests/http2.rs` over real sockets on hyper, axum and poem: h2 negotiated and served, 8 concurrent streams, an HTTP/1.1 client on the same listener, and the 2 MiB body limit answering `413` over h2. The capability matrix gains an *HTTP/2 (over TLS)* column.
- **Found, not decided:** cleartext HTTP/2 (h2c by prior knowledge) is not uniform with the `http2` feature on: axum's and poem's builders accept the preface on a cleartext listener, hyper's (here `http1_only`) refuses it. Nothing in the need list asks for h2c, so it is neither required nor forbidden by conformance; ROADMAP has the row. salvo, actix-web and warp are not HTTP/2 yet. Not published.

## [0.5.11] - 2026-10-30

- TLS-ALPN-01 validation on the same port (WebHostAnt need 13), feature `tls`, on every adapter that terminates TLS (hyper, axum, poem, salvo), done once in `TlsAcceptor` below the adapters. `CertSource::acme_tls_cert(server_name)` (default: `None`, nothing pending) returns the challenge certificate for a name while a validation is pending; the source builds it (with its `acmeIdentifier` extension) and HTTPAnt only routes the handshake. The acceptor asks only when the client hello offers the ALPN protocol `acme-tls/1`; if the source has a challenge pending it answers with that certificate alone, negotiates `acme-tls/1`, completes the handshake, closes the connection, and the application never sees it. New audit event `TlsEvent::AcmeChallengeServed { server_name }` (not a refusal). If nothing is pending, a validator that offers only `acme-tls/1` is refused like any client with no protocol in common (`HandshakeRefused`, `Protocol`) and is never given the normal certificate under a protocol it did not agree on. An ordinary client is unaffected and the source is not asked about challenges for it. A client that offers `acme-tls/1` together with other protocols is treated as a validator while a challenge is pending. `tests/tls.rs` on all four adapters; offering the challenge to every client as a mutation fails the test. `docs/TLS-ADAPTER-PROBES.md` question 3 answered.
- Fixed: `httpant-server` used tokio's `AsyncWriteExt` without enabling tokio's `io-util` feature; the workspace build hid it because another crate enables it, and `cargo clippy -p httpant-server --features tls` (the crate alone) failed to compile. The feature is now declared. Not published.

## [0.5.10] - 2026-10-30

- Documentation only: the actix-web row of `docs/TLS-ADAPTER-PROBES.md` and the capability matrix note are now a **run**, not a reading (PM ruling: "read, not run" is not acceptable for the release matrix). A spike (`spike/actix-tls` at e799dc8, not merged) enabled `actix-web/rustls-0_23` and bridged HTTPAnt's async `CertSource` into actix's synchronous certificate resolver by blocking the worker thread. Result: case 17 and refusal of unknown names and failing sources work; a renewed certificate first failed to reach resuming clients (fixed by turning the session cache and tickets off); but a slow certificate source freezes the worker (a fast handshake took 2035 ms behind six 700 ms ones, against 7 ms on hyper and axum) and HTTPAnt's audit events for timeouts, protocol failures and certificate changes cannot be sent because actix-tls runs the handshake. actix-web stays `tls: No`, now with the run as evidence. Not published.

## [0.5.9] - 2026-10-30

- **poem and salvo now terminate TLS** (`Capabilities::tls` is `Yes` with the `tls` feature), the result of probing the four libraries that declared `tls: No` from memory (`docs/TLS-ADAPTER-PROBES.md`). poem takes any `poem::listener::Acceptor`: `poem_tls.rs` accepts TCP, runs HTTPAnt's handshake in a task of its own and hands over the finished stream. salvo takes any `salvo_core::conn::Acceptor`: `salvo_tls.rs` wraps the existing one so each connection's handshake is HTTPAnt's, inside salvo's own `HandshakeStream` (so its lazy handshake and timeout apply). Both report the request as `https` from the connection. `TlsAcceptor::accept` is now generic over the IO type (it was `TcpStream`), which salvo's wrapped stream needs. Proof is conformance case 17 (it ran the full HTTPS scenario on them the moment they declared `Yes`) and `tests/tls.rs`, which now runs on hyper, axum, poem and salvo: refusal on unknown name and source failure, renewal, handshake timeout, read-back, audit events.
- **warp and actix-web stay edge mode only, now with evidence.** warp 0.4.3: its `Accept` trait is in a private module, and implementing it from outside fails to compile with `E0603: module server is private`, "trait Accept is not publicly re-exported" (run); its own `Server::tls` is an empty stub. actix-web 4.18.1: `HttpServer` has no acceptor or stream entry point, only `listen_rustls_0_23(lst, rustls::ServerConfig)` whose certificate resolver is synchronous, so an async `CertSource` that may refuse a handshake cannot be honoured (read, not run). Case 17 still holds both to a named refusal. The capability matrix is re-blessed (terminates TLS: hyper, axum, poem, salvo). Not published.

## [0.5.8] - 2026-10-30

- Conformance case 17 `tls-terminate` on every adapter, and the rule behind it in one place. `httpant_server::require_tls(&dyn ServerAdapter)` (feature `tls`) is "TLS is only asked of an adapter that declares `tls: Yes`, else `Error::TlsNotSupported`"; `Server::serve` and the conformance `AdapterSubject` both call it, so the suite tests the rule `Server` applies and not a copy. The case holds each adapter to what it declares: `Yes` (hyper, axum): HTTPS on TLS 1.3 and on TLS 1.2 with the certificate it was given, the request reported as `https` by the connection (`127.0.0.1 https direct`), and a cleartext client gets no `200`; `No` (actix-web, poem, salvo, warp): refuses to start with a TLS acceptor, with the named error, so TLS asked for is never served in clear; `Unknown`: fails. Mutant `serve-tls-in-clear` (asked for TLS, serves cleartext) must fail it. Beyond the mutant, an adapter wrongly declaring `Yes` (warp, tried by hand and reverted) fails the whole-suite test.
- `Setup` gains `tls`; the conformance crate gains `rustls`, `tokio-rustls` and `rcgen` (it is `publish = false`). The server capability matrix (`docs/CAPABILITY-MATRIX.md`, blessed) gains a *terminates TLS* column: declared, held to its declaration by case 17; a `no` is not a measurement of what the web library could do, only that HTTPAnt does not terminate TLS on it yet (probing them is still open, ROADMAP row 4). Not published.

## [0.5.7] - 2026-10-30

- TLS audit events (WebHostAnt need 23, for AuditAnt), feature `tls`. `TlsAcceptor::audit(sink)` takes a `TlsAudit` (`fn event(&self, &TlsEvent)`, called on the connection's task, so it must not block). Two events: `HandshakeRefused { server_name, reason }` with `RefusalReason` `UnknownName`, `SourceFailed`, `Timeout` or `Protocol` (a plaintext client, a malformed hello, a failed handshake), and `CertificateChanged { server_name, serial }` when the certificate completed-handshake-served for a name differs from the one served for it before (a renewal or replacement; never for the first certificate a name gets, and only after the handshake completed). Events carry no key material, no certificate bytes, and not the text of a source's error (that text is the source's own business and could hold anything); a name in an event is client-supplied, so it is cut to 253 bytes and anything not printable ASCII becomes `?`, which makes it safe to write into a log line as it is. The memory that notices a change is bounded (1024 names; beyond that, further names are served as before but their changes are not reported), so a client inventing server names cannot grow it. **Not done: "listener rebound"**: HTTPAnt has no operation that rebinds a listener (a supervisor hands it a bound socket), so there is no such event to send; if rebinding is added it needs its event then.
- Tests over real sockets on hyper and axum (`tests/tls.rs`): nothing reported for a first or repeated certificate, exactly one `CertificateChanged` after a swap, unknown name and failing source each with their own reason and the name, the source's message and the key absent from the event, a silent client reported as `Timeout` with no name, a plaintext client as `Protocol`. Unit tests for the name cleaning and the bounded change memory. Treating the first certificate as a change made the test fail, as it should. Not published.

## [0.5.6] - 2026-10-30

- Port-80 redirect to HTTPS (WebHostAnt need 18), on every adapter. `Server::redirect_to_https(HttpsRedirect::new(["example.com", ..]).port(8443))` / `ServeOptions::redirect_to_https`: a cleartext request for a **listed** host gets `308 Permanent Redirect` (method and body kept) to `https://<host><path and query>`, with `:<port>` only when the port is not 443. Anti-abuse rules: the `Host` must be in the list (compared without case, port or trailing dot; IPv6 literals keep their brackets), any other host is `421 Misdirected Request` and a missing one `400`, so a forged `Host` cannot turn this server into an open redirect; text that is not a plausible host (spaces, `/`, `@`, `#`, CR/LF, `_`, bad ports) is never matched; an empty list refuses everything. A request that already arrived over HTTPS (this server's own TLS, or a trusted proxy saying `X-Forwarded-Proto: https`) passes through untouched, so there is no loop behind an edge, and the same header from an untrusted peer is ignored. The ACME challenge prefix is answered **before** the redirect, so HTTP-01 keeps working on the port that redirects everything else. A Tower wrapper like the others, inside the `Origin` wrapper (it reads the scheme from it).
- Tests: unit tests for host normalisation and `Location` building, and `tests/redirect.rs` over real sockets on every adapter feature (GET and POST redirected with the target kept, custom port, forged and missing hosts, challenge path answered, trusted-proxy https passes and untrusted forgery does not, no redirect configured). The allow-list check was removed as a mutation and the forged-host test failed, as it should. Not published.

## [0.5.5] - 2026-10-30

- ACME HTTP-01 challenge prefix (WebHostAnt need 14), on every adapter and on cleartext and TLS listeners alike (HTTP-01 is validated on port 80). `Server::acme_challenge(responder)` / `ServeOptions::acme_challenge` take a `ChallengeResponder` (`key_authorization(token) -> Option<String>`, `Debug`); HTTPAnt answers `/.well-known/acme-challenge/<token>` **before the application's routes**, so an app route on that path never shadows a pending challenge, and does nothing else of ACME (no account keys, no storage, no renewal). `200` with the key authorization as `application/octet-stream` and `Cache-Control: no-store` (HEAD: same head, no body); `404` for a token the responder does not know; `404` without asking the responder for a token that is not base64url (`A-Za-z0-9-_`, 1 to 256 characters: no `.`, `/`, `%`), so a crafted path cannot reach it; `405` with `Allow: GET, HEAD` for other methods. With no responder registered the prefix is the application's. It is a Tower wrapper inside the limits (so the limits apply) and outside the application, the same code for all six adapters. Tests over real sockets on every adapter feature (`tests/challenge.rs`, run with `--all-features`): answered ahead of an app route, HEAD, unknown and malformed tokens, wrong method, other paths pass, no-responder passthrough.
- Fixed: an unused `mut` warning in `edge.rs` that appeared when `httpant-server` was built without the `tls` feature (the workspace build hides it by enabling `tls`). Not published.

## [0.5.4] - 2026-10-30

- `httpant_server::read_back(addr, server_name, timeout)` (feature `tls`), WebHostAnt need 22: it connects to the **live listener**, handshakes with that SNI name and returns a `ServedCert` (issuer, subject, not-before and not-after as Unix seconds, chain length, leaf DER, TLS version, ALPN) of what is actually served, so a renewal is proved from the listener and not from the source's say-so. No request is sent. It does **not** validate the certificate (an expired or self-signed one is reported as it is), so it is for reporting only and must not decide trust. Parsing uses `x509-parser` (no default features). Tests on hyper and axum: the leaf equals the served one, a swapped certificate shows as swapped on the next read-back, a refused name and a plaintext port are errors. Not published.

## [0.5.3] - 2026-10-30

- Documentation only: an internal record updated. Not published.

## [0.5.2] - 2026-10-30

- Documentation only: an internal record updated. Not published.

## [0.5.1] - 2026-10-30

- TLS termination, first half of ROADMAP row 4 slice (b), behind the new `tls` feature of `httpant-server` (rustls with the `ring` provider only; no aws-lc, no native-tls). `CertSource` is the hole WebHostAnt/WebServAnt plug into: an async `cert_for(server_name) -> Result<Option<Arc<ServerCert>>>` called **once per handshake** with the SNI name (`None` when the client sent none; the source decides, `FixedCert` answers with its one certificate). `Ok(None)` (unknown name) and `Err` both refuse that handshake; neither falls back to another name's certificate. `TlsAcceptor::new(source).handshake_timeout(..)` (10 s default, source lookup included); `ServeOptions::tls` / `Server::tls`. TLS 1.3 and 1.2 only, ALPN `http/1.1` only (the adapters speak HTTP/1.1; `h2` waits for them). `ServerCert::from_pem` / `from_der` check that the key suits the certificate; its `Debug` shows `<redacted>` and no error carries key bytes.
- Capability `tls` (`Capabilities::tls`): `Yes` on hyper and axum (handshake below the adapter, so hyper takes the finished stream and axum a custom `Listener` that runs handshakes in their own tasks), explicit `No` on actix-web, poem, salvo and warp (edge mode only). `Server::tls` on an adapter that is not `Yes` fails with the new `Error::TlsNotSupported`; it never serves in clear. A request that arrived over TLS this server terminated gets `Origin.scheme == Https` from the connection itself (`TlsConnection` marker), whatever `X-Forwarded-Proto` says.
- `tests/tls.rs` over real sockets on hyper and axum: https served on TLS 1.3 and 1.2 with the presented certificate read back; plaintext client gets no answer; an unknown name and a failing source are refused (positive control in the same test); a swapped certificate serves the next connection; a silent client is dropped at the handshake timeout; the key is absent from `Debug` and errors; an adapter without TLS is refused. Not done (ROADMAP row 4): served-certificate read-back API (need 22), the ACME challenge-prefix handler (14) and `acme-tls/1` (13), port-80 listener with redirect (18), audit events (23), conformance case for TLS; `h2`. Not published.

## [0.5.0] - 2026-10-30

- **Breaking (pre-1.0: the second number):** edge mode. Behind a proxy that terminates TLS (Cloudflare, Caddy, WebServAnt) a handler needs the client's address and scheme, and must not believe them from just anyone. Every request now carries an `Origin { client, scheme, via_trusted_proxy }` in its extensions. `ServeOptions::trusted_proxies` / `Server::trusted_proxies` take a `TrustedProxies` (addresses and `address/prefix` networks, `parse("10.0.0.0/8")`); **nobody is trusted by default**. From a trusted peer the client is the rightmost `X-Forwarded-For` hop that is not itself a trusted proxy (hops a client invented sit to its left and are never reached) and the scheme is `X-Forwarded-Proto`; from any other peer the headers are ignored and the client is the peer. The headers are left on the request; handlers read `Origin`. Not done here: the RFC 7239 `Forwarded` header, and an `https` scheme for HTTPAnt's own listener (it serves plain HTTP until the TLS slice).
- **Adapter API (Breaking for third-party adapters):** an adapter puts a `PeerAddr` in each request's extensions before the service runs (`ServeOptions::wrap` computes `Origin` from it, and treats a request without one as having no origin). All six in-tree adapters do: hyper (accept), axum (`ConnectInfo`), actix-web (`peer_addr`), poem (`remote_addr`), salvo (`remote_addr`), warp (`addr::remote`). The conformance `Subject` trait's `start_with_grace` becomes `start_with(app, Setup)`.
- Conformance case 16 `edge-origin` on every adapter: no trusted proxy, a trusted network that does not contain the peer, a trusted network that does, and a trusted proxy that forwards nothing. Mutants `trust-any-peer` and `ignore-trusted-proxies` must fail it. Unit tests cover the chain walk, dual-stack `::ffff:` peers, prefixes and garbled headers. Not published.

## [0.4.0] - 2026-10-30

- **Breaking (pre-1.0: the second number):** `shutdown()` is bounded. A request that never finishes used to hold it for ever; now it waits for the grace period (30 s by default: `ServeOptions::shutdown_grace`, `Server::shutdown_grace`), then ends the requests still running: the handler is dropped, the client gets `503` with `Connection: close`, a response already streaming is cut, and `shutdown()` returns. `ServeOptions::no_shutdown_grace()` / `Server::no_shutdown_grace()` keep the old wait-for-ever, on purpose. If the web library has still not stopped 5 s (`FORCE_WAIT`) after that, its task is aborted and `shutdown()` returns anyway.
- **Adapter API (Breaking for third-party adapters):** `RunningServer::new` takes a fourth argument, the `Grace` from `ServeOptions::grace()`, and an adapter serves `opts.wrap(svc)` (limits and the shutdown switch together) instead of `opts.limits.wrap(svc)`. The switch is a Tower wrapper, so it works the same on every adapter and needs nothing from the web library; all six in-tree adapters are updated.
- Conformance case 15 `shutdown-grace` on every adapter: a `/hang` request is in flight, shutdown must not return before the grace period (1.5 s) is over and must return soon after it (a margin shorter than the abort fallback, so only a real forced end passes), and the abandoned client sees a 503 or a closed connection. Mutant `no-shutdown-grace` (waits for ever whatever it is asked) must fail it. Six mutations of the switch and of `shutdown()` (never force, period ignored, wrap ignores the force, body never cut, forced answer 200, forced answer keeps the connection open) are each caught by the unit tests or case 15. The suite's `Subject` gains `start_with_grace`; every other case runs with a 60 s grace so it never meets it. Not published.

## [0.3.0] - 2026-10-30

- **Breaking (pre-1.0: the second number):** the server now enforces limits by default, before any handler runs. `ServeOptions` gains `limits: Limits` (`ServeOptions::limits(..)`, `Server::limits(..)`); `Limits::default()` is conservative: request target 8 KiB (`414`), 64 header fields (`431`), 16 KiB of header names and values (`431`), request body 2 MiB (`413`). A request body over 2 MiB, which every adapter used to pass through, is now a `413` until the code raises it (`Limits::default().max_body_bytes(..)`) or takes the limits off on purpose (`Limits::unlimited()`). A body is refused on its head when its `Content-Length` says it is too big; a body that grows past the limit while streaming fails the read with `Error::BodyTooLarge` (new `BodyLimitExceeded` in `httpant-core`; `Body::bytes` maps it), which answers `413`.
- Enforced by HTTPAnt on the request each adapter hands over (`let svc = opts.limits.wrap(svc);` is one line in every adapter), so the limits mean the same thing on every adapter. They cannot stop a web library buffering what it reads first: each library's own ceiling still applies (the sizes in case 14 are below every adapter's own).
- Conformance case 14 `limits` on every adapter (at the limit is served, one over is refused, for each of the four limits), with four mutants (`no-uri-limit`, `no-header-count-limit`, `no-header-bytes-limit`, `no-body-limit`: the default limits minus one) it must fail on. The limit layer's own tests were each shown to fail when their limit is removed or off by one (ten mutations, all caught). Case 5 now declares 1.5 MiB (under the server limit) so it still tests the handler's own limit.
- `ROADMAP.md` (new): the repo's own work list, so work does not live only in HANDOFF. Not published.

## [0.2.0] - 2026-10-30

- **Breaking (pre-1.0: the second number):** `PathParams::get` now returns the **percent-decoded** value; before it returned the raw text. `PathParams` is no longer a tuple struct (`PathParams(pub Vec<..>)`): use `get`, `get_raw` (the text as sent) and `iter`. Rule, decided with the router: captures are decoded segment by segment (`+` stays a plus); a capture that cannot be decoded safely is a `400` before any handler runs, with a one-line reason: a `%` not followed by two hex digits, decoded bytes that are not UTF-8, an encoded `/`, backslash or NUL, an encoded `.` or `..` segment. Literals in a route are matched **raw**: `/h%65llo` is not `/hello` (404), so a layer that looks at the raw path cannot be sidestepped by an encoded spelling.
- Conformance case 13 `path-encoding` on every adapter (12 request targets, answers and refusals), with the mutant `decode-before-routing` (a framework that turns `%2F` and `%2e` into a real separator or dot segment before routing) it must fail on. The router's own tests were each shown to fail when their rule is removed (six mutations: no separator refusal, no dot refusal, lossy UTF-8, a bad escape kept literally, literals decoded, `+` read as a space). Not published.

## [0.1.9] - 2026-10-30

- Slice 7: warp adapter (`WarpAdapter`, feature `warp` of `httpant-server`, `Server::with_adapter("warp")`), warp 0.4 with default features off. One filter matches every request and hands it to the boxed service, so routing and error mapping are HTTPAnt's. Request bodies stream through (declared `Content-Length` is the size hint); response bodies stream through a one-frame channel (warp wants a `Sync` stream, `Body` is not); a body of known length keeps its `Content-Length`. warp closes its listener when it begins draining and waits for connections through hyper-util's `GracefulShutdown`. Conformance cases 1-12 pass on hyper, axum, actix-web, poem, salvo and warp; the matrix gains the row.
- **rocket is not built, on a source reading:** rocket 0.5.2 knows nine request methods (`rocket_http::Method`) and `Request::from_hyp` turns any other into a `BadMethod` error, so a `PROPFIND` request never reaches a route (rocket answers 400). Conformance case 1 requires extension methods, so the adapter could not pass; its source carries the comment "TODO: Allow made-up methods?". This is a reading of rocket's source, not a run; nothing was built. Recorded in the design note's section 8. Not published.

## [0.1.8] - 2026-10-30

- Portfolio check: a line-scoped `[[allow]]` for SEC-002 on `src/types/tests.rs` in `.coderipper.toml`, with its reason. The four gitleaks hits are in the history of a file deleted in 0.1.0 and are the public RFC 6455 section 1.3 WebSocket handshake sample (key and derived accept value) used as a test vector, not secrets. No code change. Not published.

## [0.1.7] - 2026-10-30

- Slice 6: salvo adapter (`SalvoAdapter`, feature `salvo` of `httpant-server`, `Server::with_adapter("salvo")`), salvo_core 1.0 with default features off. The one boxed service is the goal of a catch-all salvo route, so routing and error mapping are HTTPAnt's. Request bodies stream through (declared `Content-Length` is the size hint); a response body of known length keeps its `Content-Length`, unknown length is chunked. Conformance cases 1-12 pass on hyper, axum, actix-web, poem and salvo; the matrix gains the row. salvo keeps its listening socket open until it has finished draining, so on Linux CI (not on Windows) a client could still connect during shutdown and case 9 failed; the adapter hands salvo an acceptor it can close at shutdown, and counts requests (not only connections) so `shutdown()` returns when the last response has been sent. Not published.

## [0.1.6] - 2026-10-30

- Slice 5: poem adapter (`PoemAdapter`, feature `poem` of `httpant-server`, `Server::with_adapter("poem")`), poem 3.1 with default features off. poem serves the one boxed service as its only endpoint, so routing and error mapping are HTTPAnt's. Request bodies stream through (declared `Content-Length` is the size hint, as on actix); a response body of known length keeps its `Content-Length` (case 12 found the first draft sent every response chunked); unknown length is chunked. Conformance cases 1-12 pass on hyper, axum, actix-web and poem; the matrix gains the row. Not published.

## [0.1.5] - 2026-10-30

- Slice 4: actix-web adapter (`ActixAdapter`, feature `actix-web` of `httpant-server`, `Server::with_adapter("actix-web")`), actix-web 4.18 with default features off. Option C of `docs/ACTIX-ADAPTER-NOTES.md`: no Tower middleware inside actix and no `actix-tower`. actix's workers run on a thread of their own; the `!Send` request payload is moved chunk by chunk, with back-pressure, into a `Send` body by a pump task on the worker, so nothing is buffered. The declared `Content-Length` is the body's size hint, so an over-limit body is refused on its head (case 5 found the first draft waited for bytes that never came). Conformance cases 1-12 pass on hyper, axum and actix-web; the matrix gains the row. `non-Send handlers` stays `no` (the `LocalHandler` capability is not built). Not published.

## [0.1.4] - 2026-10-30

- Slice 3: the client half. New crate `httpant-client`: `Client` (`get`/`post`/`put`/`delete`/`head`/`request`, repeatable raw-byte headers, byte or streaming bodies, `timeout`), the `ClientAdapter` trait, and the hyper-util reference adapter (plain `http://`; `https://` is a named `UnsupportedScheme` error until the TLS hook exists; redirects are returned, not followed, and declared so). Response bodies are read only with a limit (`bytes`/`text` use the 2 MiB default, `*_limited` take one). `httpant-core` gains `ClientCapabilities` and the errors `InvalidUrl`, `InvalidHeader`, `UnsupportedScheme`, `Timeout`, `Request`.
- Client conformance (`httpant-conformance`): 7 cases against a raw-TCP peer written in the suite, never HTTPAnt's own server: method fidelity, headers, bodies, statuses, streaming response, streaming request, connection reuse; 7 known-bad client mutants, each shown to fail its case for the intended reason. A redirect probe measures follow/no-follow. The client matrix is in `docs/CAPABILITY-MATRIX.md`, rendered by the same stale-document test, and declared client capabilities must equal the measured ones. Timeouts live above the adapter, so they are tested in `httpant-client`, not as a case.
- The hello-world example now fetches with `Client` (no raw socket).
- `SECURITY.md` (new): supported versions, quoted from the portfolio support text, and a private-report route. README: `web-server-abstraction` 1.0.x is end of life and unsupported; use `httpant`. Not published.

## [0.1.3] - 2026-10-30

- Slice 2b: conformance cases 8-12 on every adapter. 8 streaming (response chunks and request chunks cross the wire while the other side is still producing them, gated by handler signals, not sleeps), 9 graceful shutdown, 10 keep-alive / `Connection: close` / `Expect: 100-continue`, 11 concurrency (1,000 requests, 250 at a time, each answered with its own number, handlers overlap), 12 HEAD. Six new known-bad mutants, each shown to fail its case. First capability matrix (`docs/CAPABILITY-MATRIX.md`), rendered from the suite by a test that fails when the document is stale; each adapter's declared `Capabilities` must equal what the suite measured.
- **Fixed a defect case 9 found in the 0.1.2 hyper adapter:** `shutdown()` only stopped accepting; idle keep-alive connections stayed open and kept being served, and `shutdown()` did not wait for requests in flight. It now drains: the listener closes, in-flight requests finish, idle connections close, and it returns when they have. (No grace period yet.)
- `Router`: `HEAD` runs the `GET` handler when no `HEAD` route exists (the server drops the body); `405 Allow` lists `HEAD` beside `GET`.
- The suite's raw client gains `Conn`, a connection that stays open (chunk-by-chunk reads, keep-alive, interim `100`, who-closes-when). Not published.

## [0.1.2] - 2026-10-30

- Slice 2a: axum adapter (`AxumAdapter`, feature `axum` of `httpant-server`, `Server::with_adapter("axum")`); axum 0.8 serves the one boxed service as its fallback, so routing and error mapping are HTTPAnt's. The conformance suite now runs cases 1-7 on every adapter (hyper and axum both pass). Not published.

## [0.1.1] - 2026-10-29

- Slice 1b (provisional option A): `httpant-core` gains `Router` (`:name`/`*rest`, exact-method matching, 405 with `Allow`, no path normalisation), the `Handler` trait, Tower layer helpers; `BoxService` is now cloneable. New `httpant-server` with `Server`, the `ServerAdapter` trait and the hyper reference adapter. `httpant-conformance` now runs cases 1-7 over real sockets, each with known-bad mutants that it must fail on (9 mutants). The hello-world example runs in CI and escapes control characters in anything it prints from the network (CodeQL log injection), with a test. Not published.

## [0.1.0] - 2026-10-29

- **Restart of the version line, taken knowingly (PM 2026-10-29).** The `httpant-*` crates are a new project, not a continuation of `web-server-abstraction` 1.0.x, so the number drops from 1.0.10 to 0.1.0; the old 1.0.x line stays end-of-life on crates.io, not yanked. The version-drop is deliberate.
- Slice 1a of HTTPAnt (provisional option A): workspace with `httpant-core` (http types, streaming `Body` with explicit limits, `Error`, `IntoResponse`, `Capabilities`, boxed Tower service type) and `httpant-conformance` (skeleton: case registry for cases 1-7, raw-TCP HTTP/1.1 client). Removed the old `web-server-abstraction` source tree from `main` (kept in git history); `cargo deny` is now green. Not published.

## [1.0.10] - 2026-10-29

- Added .github/CODEOWNERS and an internal record. Not published.

## [1.0.9] - 2026-10-29

- Added docs/HTTPANT-DESIGN.md: design for HTTPAnt (core, server half, client half, conformance suite, options A/B/C). Docs only, not published.

## [1.0.8] - 2026-10-28

- Added docs/BENCHMARKS.md (TechEmpower R23, Rust JSON and Fortunes) and docs/ACTIX-ADAPTER-NOTES.md (actix service model, actix-tower 0.1.4). Docs only, not published.

## [1.0.7] - 2026-10-28

- README: known-issues section for web-server-abstraction 1.0.2 (superseded by HTTPAnt), from the survey. Docs only, not published.

## [1.0.6] - 2026-10-28

- Added docs/OLD-CRATE-SURVEY.md: survey of this crate for HTTPAnt (what to keep, what to discard, first conformance cases). Docs only, not published.

## [1.0.5] - 2026-10-28

- Added CI (fmt, clippy -D warnings, build+test on ubuntu and windows, doc, cargo deny) and deny.toml, same shape as mcpant; committed Cargo.lock; cargo fmt; h2 updated past RUSTSEC-2026-0258. Not published.

## [1.0.3] - 2026-10-28

- Repository moved to ThinkersJournal/httpant (HTTPAnt); HANDOFF for the new lane. Docs only, not published.

## [1.0.2] - 2025-08-26

### Fixed

- **Documentation Accuracy**: Updated all documentation to reflect the true status of framework adapters
- **Version Consistency**: Corrected version references throughout documentation
- **Framework Status**: All adapters (Rocket, Salvo, Poem) are confirmed working and production-ready

### Changed

- **README.md**: Updated framework status table to show all adapters as complete
- **Copilot Instructions**: Corrected outdated status indicators for framework adapters
- **Cargo.toml**: Updated comments to reflect actual working status of all frameworks

## [1.0.1] - 2025-08-26

### Fixed

- Code quality improvements across all modules
- Resolved clippy warnings and style issues
- Fixed pattern matching and import optimization
- Enhanced error handling consistency
- Updated framework adapter documentation accuracy

### Changed

- Improved test coverage reporting (107/107 tests passing)
- Enhanced middleware performance optimizations
- Better dead code annotations for future features

## [1.0.0] - 2025-08-21

### Added

- Completed all framework adapters (Rocket, Salvo, Poem)
- Stable API with full backward compatibility guarantees
- Mountable interface support for modular applications
- Advanced authentication integration
- Full WebSocket support across all framework adapters
- Comprehensive documentation and examples

### Changed

- Refined middleware API for better ergonomics
- Improved error handling and reporting
- Enhanced performance in core components

### Fixed

- Compilation issues with Rocket adapter
- Memory leaks in long-running connection handling
- Thread safety issues in state management

## [0.3.0] - 2025-06-15

### Added

- Warp adapter implementation
- Advanced routing features (path parameters, wildcards)
- Basic WebSocket support
- HTTP method convenience functions (get, post, put, delete, patch)
- Scaffolding for Rocket, Salvo, and Poem adapters

### Changed

- Improved request/response handling
- Enhanced middleware composition
- More efficient path matching algorithm

## [0.2.0] - 2025-04-10

### Added

- Complete Axum adapter
- Actix-Web adapter
- Enhanced middleware ecosystem (9 middleware types)
- Performance benchmarks and profiling infrastructure
- Improved testing utilities

### Changed

- Refactored core abstractions for better performance
- Enhanced error handling with more context
- Improved documentation

## [0.1.0] - 2025-02-28

### Added

- Initial release
- Core abstractions and API design
- Mock adapter for testing
- Basic middleware system
- Documentation and examples
