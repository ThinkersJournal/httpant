# Mutation testing record

Which tests would notice if the code were wrong? `cargo mutants` changes one thing at a time (a `>` to `>=`, a function body to
`Default::default()`), runs the tests, and reports whether any test failed. This file is the record of that, file by file. It is a map of
what the tests do not prove, not a score.

## How a run is made

```
CARGO_TARGET_DIR=<own dir> python C:/Projects/tools/build-slot.py -- \
  cargo mutants -p httpant-server --file crates/httpant-server/src/<file>.rs [--features <list>] -j 1 --output <dir>
```

- `cargo-mutants` 27.1.0, **one file per run, `-j 1`, its own target directory**, through the build slot. `-p` and a workspace-relative
  `--file` are both needed (`--file src/x.rs` lists nothing).
- A run uses the tests of the mutated package only (`httpant-server`'s own unit and integration tests), not `httpant-conformance`. A miss
  is therefore "no test in this crate noticed", which the conformance suite may still cover.
- **Features matter.** Code behind a feature that is not on is not compiled, so its mutants show as "missed" while nothing tested them. A
  first run of `tls.rs`, `connections.rs` and `preface_guard.rs` without features reported 45 of 45, 40 of 46 and 48 of 48 missed for that
  reason; those numbers are not results. The runs below turn the features on.
- Measured at `lane/audit-rows` on top of main `571dd9c` (0.10.8), 2026-12-19, on Windows. Code under `#[cfg(unix)]` is not compiled on
  this box.

## Results

"Before" is the run on main's tests. "After" is the run with the tests added by this change. Outcomes: caught (a test failed), unviable (the
mutant did not compile), missed (every test passed), timeout (the tests hung, which also means a test noticed).

| File | Features | Mutants | Before | After |
|---|---|---|---|---|
| `limits.rs` | none | 60 | 34 caught, 18 unviable, 7 missed, 1 timeout | 41 caught, 18 unviable, 0 missed, 1 timeout |
| `drain.rs` | `tls` | 56 | 23 caught, 28 unviable, 5 missed | 28 caught, 28 unviable, 0 missed |
| `tls.rs` | `tls,http2` | 45 | 11 caught, 32 unviable, 2 missed | 13 caught, 32 unviable, 0 missed |
| `preface_guard.rs` | `axum,poem,salvo,http2` | 48 | 8 caught, 32 unviable, 7 missed, 1 timeout | 15 caught, 32 unviable, 0 missed, 1 timeout |
| `connections.rs` | `axum,poem,salvo,http2` | 46 | 8 caught, 27 unviable, 11 missed | 15 caught, 27 unviable, 4 missed |

(`drain.rs` "before" was run with no features; the file has none, and the after run added `tls` only for the shared build.)

### What was missed, by name, and what covers it now

`limits.rs`: `Limits::max_connections`, `header_read_timeout`, `write_idle_timeout` each replaced by `Default::default()`; `-=` to `/=` in
`CappedBody::poll_frame` (line 289); `CappedBody::is_end_stream` with true and with false; `CappedBody::size_hint` with `Default::default()`.
Now: `every_builder_sets_its_own_field`, `many_small_chunks_still_add_up_to_the_limit`, `a_capped_body_reports_what_the_inner_body_reports`.

`drain.rs`: `Drain::poll_ready` with `Poll::from(Ok(()))`; `>` to `==` and `>` to `>=` in `finished` (line 148); `Tracked::is_end_stream` with
true and with false. Now: `the_wrapper_is_ready_only_when_the_service_under_it_is`, `chunks_that_jump_over_the_cap_still_stop_the_drain`,
`a_body_that_ends_exactly_at_the_cap_does_not_close_the_connection`, `the_handler_sees_the_real_end_of_stream_and_size`,
`after_the_handler_reads_to_the_end_the_body_says_so`.

`tls.rs`: `CertSourceError`'s `Display::fmt` and `TlsAcceptor`'s `Debug::fmt` with `Ok(Default::default())`. Now: `a_source_error_says_what_failed`,
`the_acceptor_debug_names_the_type_and_the_timeout` (the file had no unit tests; the TLS behaviour is covered by `tests/tls*.rs`).

`preface_guard.rs`: `GuardedIo::poll_flush`, `poll_shutdown`, `is_write_vectored` (true and false); the poem acceptor's `local_addr` (empty
and one default entry); the salvo acceptor's `holdings`. Now: `flush_shutdown_and_vectored_writes_reach_the_inner_stream`,
`the_poem_acceptor_reports_the_address_it_listens_on`, `the_salvo_acceptor_reports_its_holdings`.

`connections.rs`: `Held::poll_flush`, `poll_shutdown`, `is_write_vectored` (true and false); the poem acceptor's `local_addr` (two mutants);
the salvo acceptor's `holdings`. Now: `a_held_connection_passes_flush_shutdown_and_vectored_to_its_stream`,
`the_gated_poem_acceptor_reports_the_address_it_listens_on`, `the_gated_salvo_acceptor_reports_its_holdings`.

### What is still missed, and why

- **`connections.rs` `check_open_files`, four mutants:** `-> Ok(())` (line 278), `>=` to `<` (284), `&&` to `||` (289), `>=` to `<` (289). The
  function is `#[cfg(unix)]`; on Windows the compiler sees the stub that returns `Ok(())`, so these edits change nothing that runs. Its tests
  (`#[cfg(unix)]` in the same file) exist but cannot run on this box. **Not shown caught; run these four on Linux before calling them covered.**
- **Timeouts, two:** `Limits::body_read_timeout -> Default::default()` (`limits.rs:172`) and `GuardedIo::poll_write -> Poll::from(Ok(1))`
  (`preface_guard.rs:72`). Both hang the tests instead of failing one: the first is probably `Limits::default()` reaching the same builder
  and recursing (a hypothesis, not read from a stack); the second reports one byte written for any buffer, so `write_all` never ends. A hang
  fails a test run, so they are counted as noticed, but no assertion names them.

## `httpant-client` (measured 2026-12-19/20, `--features https`)

The client had no unit tests for `hyper_adapter.rs` and few for the redirect path in `lib.rs`; its behaviour is mostly checked by the
conformance crate, which these runs do not execute. A first run without `--features https` is not a result for the same reason as above.

| File | Mutants | Before (main's tests) | After (this change's tests) |
|---|---|---|---|
| `hyper_adapter.rs` | 53 | 24 missed, 6 caught, 23 unviable | 6 missed, 24 caught, 23 unviable |
| `lib.rs` | 110 | 47 missed, 45 caught, 16 unviable, 2 timeouts | 3 missed, 89 caught, 16 unviable, 2 timeouts |
| `guard.rs` | 106 | 12 missed, 83 caught, 11 unviable | 2 missed, 93 caught, 11 unviable |
| `proxy.rs` | 58 | 7 missed, 43 caught, 1 timeout, 7 unviable | 2 missed, 48 caught, 1 timeout, 7 unviable; with the bounded decode test added too (2026-12-22): 2 missed, 45 caught, 4 timeouts, 7 unviable (see below) |

(The "before" runs of `guard.rs` and `proxy.rs` were started after the `hyper_adapter.rs` and `lib.rs` tests had been added to the tree;
neither file's tests changed, so this does not move their numbers.)

`proxy.rs`, rerun with the new tests: the `ProxyError` `Display` and `source`, the `ProxyTarget` `Debug`, `Routed::poll_ready` and the `!=` in `Routed::call` (a plain `http://` address with a proxy set) are now caught. The `percent_decode` `+=` to `*=` mutant is still a **timeout** (the index never advances, so the loop never ends), not a failed assertion. Two are missed and equivalent:
- `base64` line 142, `|` to `^`: the three bytes are shifted to different bit positions, so no bit is set in two operands and `|` and `^` give the same number.
- `base64` line 143, same reason.

Still missed after the new tests, by name, all judged equivalent or unobservable in the notes below: `lib.rs` line 75 (`Client::builder` -> `Default::default()`), 506 (`uri.authority().is_some()` guard -> `true`) and 528 (`>` to `>=` in `remove_dot_segments`); `guard.rs` line 77 (`||` to `&&` in `private_v6`) and 188 (`is_private(..)` guard -> `true`). The two `lib.rs` timeouts (`ClientBuilder::read_timeout`, `ClientBuilder::build` -> `Default::default()`) are unchanged.

**Tests added** for `hyper_adapter.rs`: `the_adapter_says_its_id_and_what_it_can_do`,
`a_proxy_with_the_private_guard_needs_the_caller_to_say_what_the_guard_judges`, `an_https_url_is_tried_when_https_is_compiled_in`,
`an_error_chain_is_written_outer_first_with_colons`, `the_idle_timeout_says_how_long_and_what_to_do`,
`the_quiet_clock_restarts_with_each_frame`, `the_idle_wrapper_reports_the_end_and_size_of_the_body_under_it`, the `https` module
(`an_added_root_is_accepted_and_one_without_a_certificate_is_not`, `the_platform_store_is_read_for_os_and_both`,
`only_a_rustls_error_is_described`) and `without_https_what_needs_it_is_refused_by_name`.

**Still missed in `hyper_adapter.rs`, six, by name** (counted on the `--features https` run):
- `from_settings` line 132 (`delete !`) and 137 (`!=` to `==`) and `tls::describe` line 413 (`Some(String::new())`, `Some("xyzzy".into())`):
  these lines exist only without the `https` feature, so the run with it on cannot reach them. `without_https_what_needs_it_is_refused_by_name`
  now tests them; that test passes (2 of 2 in a default-feature run). Not re-run through cargo-mutants.
- `tls::client_config` line 364 (`store != RootStore::Os` to `==`) and 367 (`store != RootStore::Bundled` to `==`): the bundled set is added
  to, and the platform set read into, a `rustls::ClientConfig` that does not say which roots it holds, and on a machine with a platform store
  both choices build. Not observable without a handshake against a server certified by one set and not the other.

**Re-run results (2026-12-20, cargo-mutants 27.1.0, `-j 1`, `--features https`).** Thirteen tests in `lib.rs` and three in `guard.rs`, and the
`proxy.rs` tests, are now measured by the re-runs in the table. Line 482 (`||` to `&&` in `lib.rs`) is now caught, so it is no longer listed.

Missed, judged equivalent or unobservable, one reason each:
- `lib.rs:75` `Client::builder` -> `Default::default()`: the real body is `ClientBuilder::default()`, so the result is the same value.
- `lib.rs:506` `uri.authority().is_some()` guard -> `true` in `resolve_location`: it needs a URI with a scheme and no authority, which `Uri` does not parse.
- `lib.rs:528` `>` to `>=` in `remove_dot_segments`: the empty segment it then pops is added back, so the path is the same.
- `guard.rs:77` `||` to `&&` between `is_unspecified` and `is_loopback` in `private_v6`: `::` and `::1` are caught by the next clauses.
- `guard.rs:188` match guard -> `true` in `GuardConnector::call`: it needs a connection that really reaches a public address.
- `proxy.rs:142` `|` to `^` in `base64`: the three input bytes are shifted to different bit positions, so no bit is set in two operands.
- `proxy.rs:143` `|` to `^` in `base64`: same reason, the next pair of shifted bytes.

Timeouts (baseline of the unmutated tests: 3 s of test time after the build; cargo-mutants auto-set the per-mutant timeout to 20 s in all three runs). A timeout is
**not an assertion kill**; it counts as detected only where the mutant makes a loop or counter never end and the baseline never hangs:
- `lib.rs:173` `ClientBuilder::read_timeout` -> `Default::default()` and `lib.rs:225` `ClientBuilder::build` -> `Ok(Default::default())`: both ran the full 20 s. The cause was not
  traced, so they stay "timeout, cause unknown" and are not counted as caught.
- `proxy.rs:131` `+=` to `*=` in `percent_decode`: the index stays at 0, so the loop never ends; the baseline never hangs. A test that runs the
  decode on a thread and fails after 5 s (`percent_decode_ends_on_bounded_input`). The run with that test printed 4 timeouts (`:93` delete `!` in `parse`, `:123` `<` to `==` and `<` to `>` in `percent_decode`, and `:131`) at a 20 s limit, while the other runs of this file were under load. Re-run of just those lines with a 180 s limit (8 mutants: `:93` three, `:123` three, `:131` two): **7 caught, 1 timeout**: the three extra timeouts were the run's limit, not hangs; `:131` `+=` to `*=` is still a timeout even at 180 s, so it is a real hang, not an assertion kill.

### `httpant-server` `edge.rs` (measured 2026-12-20 and 2026-12-22, features `tls,http2,axum,poem,salvo`)

First run (main's tests): 31 mutants, 4 missed, 22 caught, 5 unviable. **Rerun with the new tests (2026-12-22): 31 mutants, 1 missed, 25 caught, 5 unviable.**
Confirmed killed by the rerun, by name: `edge.rs:52` `Display for BadProxy::fmt` (`the_refusal_names_the_text_and_shows_an_example`), `:78` `>` to `>=` in `TrustedProxies::network`
(`a_prefix_as_long_as_the_address_is_allowed_and_one_more_is_not`), `:122` the deleted `(V6, V6)` arm in `in_network` (`ipv6_networks_match_on_their_prefix`).
The one left, `edge.rs:65` `TrustedProxies::none` -> `Default::default()`, is equivalent: the real body is `Self::default()`, so the mutant is the same code.

### `httpant-server` `lib.rs` (measured 2026-12-20 and 2026-12-22, features `tls,http2,axum,poem,salvo`)

First run (main's tests): 44 mutants, 13 missed, 28 caught, 3 unviable. **Rerun with the new tests (2026-12-22): 44 mutants, 7 missed, 34 caught, 3 unviable.**
Confirmed killed by the rerun, by name (6 of 13): `require_h2c` -> `Ok(())` (`:117`) by `h2c_is_asked_only_of_an_adapter_that_declares_it`; `require_local_handlers` -> `Ok(())` and `==` to `!=` (`:128`, two mutants) by
`local_handlers_are_given_only_to_an_adapter_that_declares_them`; `Server::shutdown_grace` (`:285`) and `no_shutdown_grace` (`:291`) by `the_shutdown_grace_is_kept_as_given`; `Server::local_route` (`:332`) by `a_local_route_is_recorded`.

Still missed in that run: the seven deleted match arms of `Server::with_adapter` (`:190`, `:192`, `:194`, `:198`, `:202`, `:204`, `:206`). Why: `every_listed_adapter_id_is_known_to_with_adapter` walks `ADAPTER_IDS`,
which lists only the adapters compiled in, so an arm that serves an adapter that is off, or an arm that only exists when its feature is off, was never reached. Five of the seven are arms that
this feature set compiles out (`#[cfg(not(feature = "axum"))]`, `"poem"`, `"salvo"`, and the `#[cfg(feature = "actix-web")]` and `"warp"` arms), so no test could see them in this run. The other two (`:194`, `:206`: "not compiled in" for
`actix-web` and `warp`) are compiled and had no test. Tests are added now for every adapter whose feature is off (`<id>_without_its_feature_says_which_feature_to_enable`, for `actix-web`, `poem`, `salvo`, `warp`; `axum` had one); they pass in a default-features build.
**Reruns of the `with_adapter` mutants (2026-12-23/24, 13 mutants each):** with `tls,http2,axum,poem,salvo`: 8 caught, 5 missed. With default features, main's tests: 7 caught, 6 missed. With default features after `an_adapter_you_built_yourself_is_the_one_the_server_runs_on` (`lib.rs:217` `with_adapter_impl` -> `Default::default()`; known-bad: the test fails when the method ignores its adapter): **8 caught, 5 missed, so `:217` is killed.** **All seven adapter features on** (`tls,http2,axum,poem,salvo,actix-web,warp`, 2026-12-24, 13 mutants, SHA 10cdea5, whose `lib.rs` is identical to 54b14bc by `git diff --stat`): **8 caught, 5 missed.** The earlier "full" run lacked `actix-web` and `warp`, so those two were never compiled in by any run before this one (a feature-set gap, not an equivalent). Which arms: the five missed with default features are the `#[cfg(feature = "<id>")]` arms (`lib.rs:188`, `:192`, `:196`, `:200`, `:204`, attribute lines, compiled out there); the five missed with every feature on are the `#[cfg(not(feature = "<id>"))]` arms (`:190`, `:194`, `:198`, `:202`, `:206`, compiled out there). Reading, reasoned from two runs (default features at 54b14bc, every feature at 10cdea5), not proven by a run of each arm alone: each arm was caught only in the matching feature build, and missed only in the build that compiles it out, where the mutant changes no code that build contains. Read from the two missed lists and the source lines above, not by a third run of each arm alone.

### `httpant-server` `salvo_adapter.rs` (measured 2026-12-21, features `tls,http2,axum,poem,salvo`)

First run (main's tests): 39 mutants, 5 missed, 10 caught, 22 unviable, 2 timeouts (unmutated baseline 29 s of test time, per-mutant timeout auto-set to 148 s).
Rerun with the tests in `crates/httpant-server/tests/salvo_inflight.rs` (3 tests): **3 missed, 12 caught, 22 unviable, 2 timeouts** (baseline 28 s, timeout 142 s).
Killed by the new tests, by name: `:140` delete `!` in `run` (`a_header_timeout_of_zero_means_none`) and `:262` `||` to `&&` in `Goal::handle`
(`the_framing_headers_a_handler_sets_are_not_copied`).

Still missed, by name, with the reason for each:
- `:181` `InFlight::drained` -> `()` and `:197` `==` to `!=` in `InFlightGuard::drop`: **reasoned, not proven.** `drained` runs only after `serving.await`, that is after
  salvo has finished its own graceful stop, which waits for the connections. A probe that tried to make a handler outlive its connection (a client sends the request,
  leaves, shutdown follows) showed the handler is cancelled when its client leaves, so its guard is dropped and the count is already zero when `drained` runs. With the
  count always zero at that point, `drained` returning at once and the last request not notifying make no visible difference. The shutdown test
  (`shutdown_waits_for_the_request_in_flight_and_then_returns_promptly`) holds the surrounding behaviour but cannot tell these two mutants apart.
- `:338` `Closable::holdings` -> `Vec::leak(Vec::new())`: no test. **Reasoned, not proven:** in `salvo_core` 1.3.0 `Server::serve` and its variant read `acceptor.holdings()` in the same way
  (`src/server.rs`, the loops at about lines 394 and 578): it writes the `listening <address>` log line for each holding and, only with salvo's `quinn` feature (HTTP/3, not enabled here:
  `salvo_core` is taken with `default-features = false`), builds the `Alt-Svc` header. With no holdings the only difference is the missing log line.
  HTTPAnt takes the bound address from the listener it built itself, not from `holdings()`, so no request, reply or shutdown behaviour changes.
  A test would have to capture salvo's `tracing` output; not written.

Timeouts, not assertion kills (the same two as before): `:185` `==` to `!=` in `InFlight::drained` and `:197` `InFlightGuard::drop` -> `()`. In both, the count never reaches the point
where `drained` is told the last request is done, so the wait never ends and the run stops it at the timeout. Because of the reasoning above, a hang here is a hang in the
mutant's own code path, not a measured difference in behaviour.

### `httpant-core` `router.rs` (measured 2026-12-21 and 2026-12-22)

First run (main's tests): 75 mutants, 6 missed, 66 caught, 1 unviable, 2 timeouts (unmutated baseline 4 s of test time, per-mutant timeout auto-set to 23 s). **Rerun with the new tests (2026-12-22): 75 mutants, 0 missed, 72 caught, 1 unviable, 2 timeouts.**
Confirmed killed by the rerun, by name (all 6): `:213` `Router::put`, `:218` `patch`, `:223` `delete` -> `Default::default()` by `put_patch_and_delete_each_register_their_own_method`; `:258` `+` to `-` and `+` to `*` in `matches` by `a_rest_capture_needs_its_segment_but_may_be_empty`;
`:309` `&&` to `||` in `dispatch` by `allow_names_head_only_next_to_get_and_only_once`.
Still **timeouts, not assertion kills**: `:104` and `:107` `+=` to `*=` in `decode_segment` (the index never advances, so the loop never ends). The bounded test (`decoding_a_segment_ends_on_bounded_input`) was meant to turn them into failures after 5 s,
but the run still stopped them at its timeout; the cause (the mutant's thread keeps pushing into a growing buffer while the run waits) was not checked.

### `httpant-core` `response.rs` and `error.rs` (measured 2026-12-26 at main 25aa47a, cargo-mutants 27.1.0, Windows)

`response.rs`: 13 mutants (every `into_response` and `with_type` replaced by `Default::default()`): 12 caught, 1 missed, 0 timeouts, 0 unviable (13 = 12 + 1). Missed: `:39` `<impl IntoResponse for ()>::into_response` -> `Default::default()`. Reasoned equivalent, not proven: `Response::default()` is `http::Response::new(Body::default())` and `Body::default()` is `Body::empty()` (`body.rs:164`), the same value the original returns. `error.rs`: 1 mutant (`Error::status` -> `Default::default()`), caught. Lines of #122 changed in `router.rs`, `error.rs`, `response.rs` and the server `lib.rs` hold no mutant (`--in-diff` lists none; control: `router.rs` unfiltered lists 75): they are error message text and test code.

**Minimum Rust, run 2026-12-26** (`cargo +1.95.0 check --locked --all-targets`, rustc 1.95.0 59807616e, a compile check and not a test run): CI's two steps' packages (default, and `httpant/tls,httpant/https,httpant-client/https`) and `httpant-server` with `tls,http2,axum,poem,salvo,actix-web,warp` all finished, rc 0.

### The new README-claims tests, `readme_claims` alone as the test command (measured 2026-12-26 at `61080a6`, cargo-mutants 27.1.0, Windows)

`git diff origin/main...HEAD` changes no `src` line, so `--list --in-diff` lists 0 mutants ("No mutants to filter"); the control that the tool lists anything is `edge.rs` unfiltered, 31. These runs therefore mutate the code the new tests aim at, by name filter `timeout|Origin|TrustedProxies|trusted|contains|unmap|drop|Drop|addr|shutdown|abort`, and kill only with `cargo test -p httpant-server -- -p httpant-conformance --test readme_claims` (cargo-mutants always adds `--package=<mutated>`, so the conformance package is added after `--`). Four earlier attempts used `--test-package`, `--test-workspace` and `--workspace`; each failed in the unmutated tree, so their totals of 0 say nothing about the tests and are not counted here.

| File | Control (list) | Tested | Caught | Missed | Timeout | Unviable |
|---|---|---|---|---|---|---|
| server `edge.rs` | 31 unfiltered, 13 filtered | 13 | 4 | 7 | 0 | 2 |
| server `adapter.rs` | 5 filtered | 5 | 0 | 0 | 1 | 4 |
| client `lib.rs` | 124 unfiltered, 7 filtered | 7 | 2 | 2 | 0 | 3 |

Each row adds up (13 = 4 + 7 + 2; 5 = 0 + 0 + 1 + 4; 7 = 2 + 2 + 3).

- **`edge.rs` misses** (seven, "not exercised by `readme_claims`", not "killed elsewhere"): `:65` `TrustedProxies::none`, `:77` `network`, `:78` three `>` mutants, `:87` `parse`, `:201` the `Origin` `scheme` field in `wrap`. Rerun of exactly these seven (control list N = 7) with the `edge.rs` unit tests as the test command (`cargo test -p httpant-server --features tls -- --lib`, baseline 125 s build + 2 s test): 5 caught, 2 missed. Missed: `:65` `none` -> `Default::default()`, reasoned equivalent (the body is `Self::default()`), not proven; and `:201` `delete field scheme` in `wrap`, which runs only for a TLS connection and which `--lib` does not reach. Run alone with `--features tls` and `-- --test tls --test redirect --test tls_isolation` (control list N = 1, limit 600 s, baseline 98 s build + 4 s test): 1 tested, **1 caught**, by `every_tls_adapter_serves_https_and_says_so` (`tests/tls.rs:123`), the only failure in that mutant's log (`tls` 14 passed, 1 failed).
- **`adapter.rs`**: the one non-unviable mutant is `RunningServer::shutdown` -> `Ok(())`: **timeout, not an assertion kill**. Limit 150 s; the unmutated baseline took 129 s of test (ratio 1.16, one baseline sample, which never hung). So the mutant ended by hanging past the limit, or by a slow run; this is unconfirmed.
- **client `lib.rs`** (limit 600 s; baseline 25 s build + 162 s test, no hang; a first attempt at 150 s hit its limit in the unmutated tree and tested nothing): the two misses are `ClientBuilder::connect_timeout` and `read_timeout` -> `Default::default()`. `readme_claims` checks the default constants and the `.timeout` builder method, never these two builders. No other test is claimed to kill them; not rerun with the client's own tests.

### Client builder timeouts, N = 2 rerun (2026-12-27)

`cargo-mutants` on `httpant-client` `lib.rs`, the client's own tests, `--features https`, `--timeout 600`, control list N = 2, baseline 114 s build + 3 s test, run finished 03:38:07Z at head `61080a6` (source unchanged since). Result: 2 mutants tested, 2 caught, 0 missed, 0 timeout, 0 unviable: `ClientBuilder::connect_timeout -> Default::default()` (`lib.rs:152`) and `ClientBuilder::read_timeout -> Default::default()` (`lib.rs:175`). Killing tests, read from each mutant's own log (`mutants.out/log/*.log`, the `FAILED` lines; the run had 77 lib tests, baseline 77 passed): `connect_timeout` (`lib.rs:152`) failed `tests::the_builder_setters_each_store_their_value_and_build_carries_them_to_the_client` (assertion at `lib.rs:1109`) and `resolve::tests::a_client_built_to_refuse_private_addresses_refuses_a_custom_answer_that_is_private` (`resolve.rs:196`, the log shows a DNS error for `10.0.0.5`; why that test fails under this mutant was not investigated); `read_timeout` (`lib.rs:175`) failed the same setters test and `tests::a_body_that_goes_quiet_ends_in_a_read_timeout_error` (`lib.rs:874`, `started.elapsed() < 5 s`, the run took 30.03 s). Each caught by an assertion, not a timeout. This supersedes the earlier "missed by `readme_claims` alone" note for these two only when the client's own tests are the test command.

### `adapter.rs` shutdown mutant: timeout, baseline of the same command run three times (2026-12-27)

The mutant `RunningServer::shutdown -> Ok(())` ended in a timeout at a 150 s limit, which is not an assertion kill. It counts as detected only when the unmutated baseline of the same command never hangs. A first check used a different command (`-p httpant-server -p httpant-conformance ...`) and does not count. The same command as the mutation run, `cargo test --package=httpant-server@0.11.0 -p httpant-conformance --test readme_claims` (preceded by `cargo test --no-run --package=httpant-server@0.11.0`, as `cargo-mutants` does), was then run three times at `155851e`, 22 passed each time:

| run | step 1 (`--no-run`) | step 2 (the test command), wall | test time inside it |
|---|---|---|---|
| 1 | 73 s | 50 s | 33.05 s |
| 2 | 2 s | 36 s | 33.10 s |
| 3 | 3 s | 35 s | 33.07 s |

None hung. Limits of this check: `CARGO_TARGET_DIR` was set per run but the build-slot wrapper used one shared target directory for all three (every path read `C:/cb/a3`), so runs 2 and 3 did not recompile the conformance test crate; run 1 did. The mutation run's own baseline was 129 s for the same step, so that step has been seen at 129 s under load but not reproduced here (35 to 50 s). Against the 150 s limit the largest baseline seen is 129 s, a ratio of 1.16, thin; against these three runs the ratio is 3.0 or more. Verdict by the rule (same command, never hung): **timeout, counted as detected, not an assertion kill, margin thin against the 129 s reading**.

### The four remaining client mutants: read again, none has a test that tells it apart (2026-12-27)

Read at `155851e`, not run; each is **reasoned equivalent, not proven**, except the last, which is not testable in CI.

- `lib.rs:528` `out.len() > 1` to `>= 1` in `remove_dot_segments`: the only difference is when `out` is exactly `[""]` (the root). The mutant pops it, the original keeps it. Traced by hand: `/../x` gives `[""]` then `..` then `x`: original `["","x"]` = `/x`; mutant `["x"]` = `x`, and the final `starts_with('/')` fix-up inserts `/`, so `/x`. `/..` (last): original `["",""]` = `/`; mutant `[]` then the `last` push `[""]` = `` then the fix-up makes `/`. `/a/../../x`: original `/x`, mutant `x` then `/x`. The fix-up on `joined` makes every case the same string.
- `lib.rs:506` (now `lib.rs:536`) `uri.authority().is_some()` guard to `true` in `resolve_location`. **Reasoned, not proven**; it rests on one fact about `http::Uri`: a URL with scheme `http` or `https` and no host does not parse, and `uri` there has just come from `text.parse()`. The mutant differs only for such a `Uri`. The fact is pinned by `a_url_with_a_scheme_and_no_host_does_not_parse_as_a_uri` (five inputs, `http` 1.x as locked): the argument is void if that test ever fails.
- `guard.rs:77` `||` to `&&` between `is_unspecified()` and `is_loopback()` in `private_v6`. **Reasoned, not proven** (a finite case check, no run): the two calls are true only for `::` and `::1`, whose first six segments are all zero, so the last clause of the same expression (`s[..6] == [0; 6]`, `guard.rs:85`) is true for both and the whole expression returns the same. The mutant changes the result for no address.
- `guard.rs:188` `Some(info) if is_private(..)` match guard to `true` in `GuardConnector::call`: **not testable in CI, and not testable on loopback either.** With the guard `true` every connected address is refused, so a test kills it only by connecting to an address that is allowed, which is a public one. A loopback listener on `127.0.0.1` is private and is refused by the original too, so it cannot tell them apart. A fake inner connector cannot report a public address: `HttpInfo`'s fields are private and its only constructor is the connector in `hyper-util` 0.1.22 (`http.rs:609`). A real public connection needs the network, which CI does not use (row 54 ruling). A hand check only; no run.

### Not run yet

Nothing is left unrun in the five files named above; the reruns marked "queued" are the only open item. Unix-only `check_open_files` mutants (`connections.rs`) need a Linux run.
