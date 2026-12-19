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

### Not run yet

`edge.rs` (31), `lib.rs` (44), `salvo_adapter.rs` (39), `httpant-core/src/router.rs` (75), and `httpant-client` (327). The largest risk
first would be the client request path and connect retries, then `router.rs`. One file per run, `-j 1`, as above.
