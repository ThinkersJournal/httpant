# Benchmarks note: TechEmpower round 23 (source for adapter speed claims)

Purpose: any HTTPAnt statement about how fast an adapter is must cite this file or a measurement of our own, with ref.

## The round

- **Round R23**, GitHub release `TechEmpower/FrameworkBenchmarks` tag `R23`, published 2025-03-03 (release body: "First round with new
  hardware"; environment "Citrine", `hw=ph`). A blog post "Framework Benchmarks Round 23" dated 2025-03-17 appeared in a web search result;
  the page was not opened.
- Raw data read: `https://www.techempower.com/benchmarks/results/round23/ph.json` (5.0 MB), fetched 2026-10-28. Run name "Continuous
  Benchmarking Run 2025-01-30 18:47:41", uuid `91a66052-9d86-446c-b31a-eadbd669ed08`, ran 2025-01-30 to 2025-02-06, repo commit
  `523534bb61450e3522d775a749ad060753e26e3a`, 15 s per level, concurrency levels 16..512, 841 frameworks listed.
- **Is it the latest?** Unverified beyond: `R23` is the newest release tag, a web search found no Round 24, and the GitHub repository is
  **archived** (`archived: true`, last push 2026-03-24). A later round published elsewhere would not have been found.
- `tfb-status.techempower.com` refused the connection on 2026-10-28, so no newer continuous run was read.

## Numbers (requests per second, peak over the concurrency levels)

Method (ours, not TechEmpower's published table): per framework, `totalRequests / (endTime - startTime)` per concurrency level from
`rawData[test][framework]`, then the maximum. The website's table may select differently; **treat these as a reading of the raw file, not a
quote of the site**. Rust entries only (`language == Rust`: 57 in this file).

| Entry (class) | JSON | Fortunes |
|---|---|---|
| may-minihttp (micro) | 3,102,063 | 1,327,379 |
| hyper (micro) | 2,885,610 | no plain entry; `hyper-db`: 1,066,645 |
| xitca-web (micro) | 2,720,330 | 1,075,043 |
| axum (platform) | 2,709,795 | no plain entry; `axum-pg` (fullstack): 1,114,266; `axum-pg-pool`: 67,449; `axum-sqlx`: 38,712 |
| salvo (micro) | 2,089,153 | `salvo-pg`: 969,747; `salvo-sqlx`: 32,289 |
| rocket (fullstack) | 540,665 | 220,494 |
| actix, actix-web-*, actix-http, actix-server | **no data in this file** | **no data in this file** |
| warp-rust | **no data in this file** | **no data in this file** |
| poem | not looked up | not looked up |

Control: the same script returns the figures above for entries that exist. Its "absent" result for `actix` is `name in rawData[test]`
being false; the run's `failed` map is empty for those names, so it is not a recorded failure and the reason is unknown.

## What these numbers can and cannot support

- They compare whole programs (framework + database driver + test code) on one machine, not adapters. Fortunes entries differ by database
  driver by a factor of ~30 (`axum-pg` vs `axum-sqlx`), more than any framework-to-framework difference, so a Fortunes figure says little
  about the web framework. JSON is the closer reading of transport cost.
- R23 was the first round on new hardware; rankings can move between rounds with environment changes.
- Actix-web has no figure here, so HTTPAnt must not claim anything about actix speed from R23. Measure it in our own bench harness.
- Nothing in the TechEmpower figures says what HTTPAnt's own overhead is. That is the next section, measured by our own harness.

## HTTPAnt's own overhead: adapter vs the bare library (our measurement)

Harness: `crates/httpant-bench` (unpublished; `cargo run --release -p httpant-bench`). Both sides serve `GET /` with the same 13-byte body
(`Hello, World!`) on a loopback listener, on the same machine, under the same load: 64 keep-alive connections, one request in flight on each.
The server and the load generator run on separate 4-thread runtimes; actix-web runs two workers on both sides (what HTTPAnt's actix adapter
uses). Each adapter is measured 5 times per side for 3 s after a 0.5 s warm-up, and the order of the two sides alternates between rounds so a
slow minute on the machine lands on both. Every response is checked (status 200, exact body); a wrong answer is counted, never counted as
speed (a unit test feeds the checker a wrong body and requires 0 requests and some errors). A short run of all twelve servers is a test in CI,
so the harness cannot rot; the numbers below are not produced in CI.

Measured at `5bbeeda` plus the harness (0.5.26 placeholder), 2026-10-31, release build, rustc 1.99.1, Windows 11, AMD Ryzen 9 7940HX
(32 logical processors), other lanes' processes possibly running on the same machine (not controlled). The route in the HTTPAnt run goes
through the router, the boxed service and the adapter's request and response conversion; the bare run goes through the library's own route.

| Adapter | bare req/s (median of 5) | HTTPAnt req/s (median of 5) | HTTPAnt / bare | bare p99 us | HTTPAnt p99 us | wrong answers |
|---|---|---|---|---|---|---|
| hyper | 44,992 | 40,741 | 0.91 | 2,585 | 2,906 | 0 |
| axum | 42,894 | 39,709 | 0.93 | 2,719 | 3,056 | 0 |
| actix-web | 41,848 | 33,961 | 0.81 | 3,002 | 3,733 | 0 |
| poem | 40,898 | 38,159 | 0.93 | 2,898 | 3,210 | 0 |
| salvo | 40,675 | 36,567 | 0.90 | 2,995 | 3,453 | 0 |
| warp | 42,666 | 29,483 | 0.69 | 2,715 | 4,410 | 0 |

What this supports, and what it does not:

- **A cost per adapter, on a route that does nothing.** On this machine HTTPAnt served 0.69 to 0.93 of the bare library's requests per second.
  The adapters differ: hyper, axum, poem and salvo lose 7 to 10 percent, actix-web 19, and warp 31. p99 latency rose by 10 to 60 percent.
- **It is an upper bound on relative cost, not an absolute speed.** A route that returns a constant spends nothing on application work, so the
  conversion layer is the largest share it will ever be; a real handler dilutes it.
- **The load generator may be the limit.** About 40,000 requests per second from 64 connections on a 32-thread machine is far below what these
  libraries do (TechEmpower JSON above, on other hardware). I did not measure whether the generator or the server saturated; if the generator
  did, the ratios are compressed toward 1 and the real gaps are larger. The harness gives the generator 4 threads and parses each response
  with allocation; both are the first things to change.
- **Spread was not recorded.** The table shows medians of five runs; the per-round figures were not kept, so how stable the ratios are is
  not shown. The ordering of warp, actix-web and the other four is large next to the run-to-run noise I saw, but that is an impression, not a
  measurement. Re-run with more rounds before quoting a single ratio.
- **One route, one body size, HTTP/1.1 cleartext, keep-alive.** Nothing about TLS, HTTP/2, request bodies, large responses, connection
  setup, or many routes. Nothing is claimed about actix-web or warp in absolute terms (TechEmpower R23 has no figure for either).
- Do not compare rows with each other as a framework ranking: the harness measures each library against itself.

## Follow-up measurement: more rounds with spread, a route with a handler, a ceiling for the generator (0.7.6 placeholder)

Measured at `033b949` plus the harness changes (0.7.6 placeholder), 2026-11-11, release build, same machine and settings as above (Windows 11,
Ryzen 9 7940HX, 64 connections, 4 server threads, 4 load threads, 3 s per run, 0.5 s warm-up, other lanes' processes possibly running), **11
rounds** per side. Changes to the harness: the per-round figures are kept and the table gives the worst and best per-round ratio (each round's
two sides ran back to back); a second route, `GET /items/12345`, whose handler takes `Path<Item>` (the router's capture parsed to a `u32`) and
answers `item 24690` (twice the id), written natively for each bare library (its own path capture and extractor); the checker no longer
allocates per response; and a **ceiling**: a bare TCP server that answers every read with the right bytes, run through the same generator.

Constant route (`GET /`):

| Adapter | bare req/s | HTTPAnt req/s | HTTPAnt / bare | worst..best round |
|---|---|---|---|---|
| hyper | 42,817 | 39,691 | 0.93 | 0.87..0.96 |
| axum | 41,728 | 38,921 | 0.93 | 0.86..1.07 |
| actix-web | 37,280 | 29,621 | 0.79 | 0.76..2.35 |
| poem | 40,295 | 37,752 | 0.94 | 0.83..1.08 |
| salvo | 39,552 | 35,452 | 0.90 | 0.72..1.29 |
| warp | 41,185 | 28,428 | 0.69 | 0.51..0.85 |

Item route (`GET /items/12345`, capture parsed and used):

| Adapter | bare req/s | HTTPAnt req/s | HTTPAnt / bare | worst..best round |
|---|---|---|---|---|
| hyper | 39,744 | 34,358 | 0.86 | 0.81..1.13 |
| axum | 35,110 | 33,991 | 0.97 | 0.89..1.08 |
| actix-web | 29,819 | 22,518 | 0.76 | 0.74..0.93 |
| poem | 37,360 | 31,881 | 0.85 | 0.83..1.19 |
| salvo | 38,886 | 33,694 | 0.87 | 0.76..0.94 |
| warp | 42,465 | 26,474 | 0.62 | 0.53..0.68 |

Zero wrong answers in every cell (p99 columns are in the harness output; not copied here).

What this adds, and what it still does not support:

- **The generator was the limit, or the machine was.** The ceiling server (no web library at all) reached a median of 41,045 req/s on the constant
  route (best 44,631) and 36,947 on the item route (best 44,969): the same 40,000 or so the bare libraries reach. hyper, axum and poem bare sit at
  or within a few percent of the ceiling, so **their ratios are compressed toward 1 and are upper bounds on HTTPAnt's share**. Raising the load
  threads to 16 lifted the ceiling only to about 47,000 (hyper 0.91, warp 0.68, 5 rounds of 2 s, constant route); 256 connections lowered it
  (43,000) and raised p99. So the limit is not the generator's thread count; it could be Windows loopback, the one request per connection in
  flight, or the ceiling server itself, and **this harness cannot tell those apart**. A stronger generator needs another machine or another OS,
  not more threads here.
- **warp's gap is not a generator artefact.** warp's HTTPAnt side is 0.62 to 0.69 of bare, far below the ceiling, in every round (best round
  0.85 on the constant route, 0.68 on item). The adapter's cost there is real on this machine.
- **Spread is wide where the server nears the ceiling.** actix-web's constant route ranges 0.76 to 2.35 across rounds (probably one slow bare round; not checked),
  salvo 0.72 to 1.29, axum and poem both reach above 1.0: a single round says little, the median of 11 is the figure, and **a difference of
  about 0.1 between two adapters on one route is inside this noise**. The actix, warp and (item route) hyper ordering is outside it.
- **A real handler dilutes the cost less than the constant route suggested for some adapters.** On the item route hyper fell from 0.93 to 0.86 and
  poem from 0.94 to 0.85, actix-web 0.79 to 0.76, warp 0.69 to 0.62; axum rose to 0.97 and salvo 0.90 to 0.87 (a change inside the noise).
  The item route is still small work (one capture, one multiplication, no body, no database, no middleware); do not read it as a typical
  application. HTTPAnt's `Path` extractor goes through the form encoding and back (see `extract.rs`), which costs an allocation per request.
- Still one body size, HTTP/1.1 cleartext, keep-alive, GET only; nothing about TLS, HTTP/2, request bodies or many routes.

## Re-run at 0.10.1: lower ratios, an actix-web drop, and a bisect that did not isolate it

Measured at `dd5626c` (0.10.1), 2026-12-15, release build, rustc 1.100.1, same harness defaults as the 11-round run above (11 rounds, 64 connections, 3 s, 4 and 4 threads), same machine, other lanes' processes possibly running. Median HTTPAnt / bare, constant route, with the 2026-11-11 figure in brackets: hyper 0.84 (0.93), axum 0.83 (0.93), actix-web 0.62 (0.79), poem 0.83 (0.94), salvo 0.81 (0.90), warp 0.61 (0.69). Item route: hyper 0.83 (0.86), axum 0.79 (0.97), actix-web 0.63 (0.76), poem 0.82 (0.85), salvo 0.76 (0.87), warp 0.60 (0.62). Zero wrong answers in every cell. The ceiling was 37,493 req/s (constant) and 41,930 (item), against about 41,000 and 37,000 in November, so the machine was not the same in every respect.

- **Is it the machine?** Partly, for the bare numbers; not for actix-web. Run back to back on the same machine, alternating, 5 rounds, constant route: the old commit `033b949` gave hyper 0.91 and 0.90 and actix-web 0.76 and 0.78; `dd5626c` gave hyper 0.85 and 0.91 (the second pass had a ceiling of 35,005 and a worst round of 0.25) and actix-web 0.60 and 0.63. **actix-web's drop is outside that noise; hyper's is not clearly.** The two harnesses differ (the old one lacks later changes), so this is a lead, not a measurement of the library alone.
- **Bisect, not conclusive.** From `bc8826c` (actix-web 0.79, 5 rounds) the same measurement gave 0.72 at `0e33dc8`, 0.66 at `ef8a0de`, 0.70 at `4957918`, 0.65 at `874bdd4` and 0.67 at `395dea1`. `git bisect` with a 0.70 cut stopped on `395dea1`, whose diff is a version stamp: the cut sits inside the noise (about 0.04), so the stop is not a cause. What the series does show is a drift down between `0e33dc8` and `ef8a0de` (PRs #91 to #99, among them local routes, panic handling and `Server::on_event`), not a single step. Nothing was profiled; no cause is claimed. **Superseded below: the drift is mostly one step at #71, the unread-body drain, which a later A/B isolated.**
- Still one body size, cleartext HTTP/1.1, GET only.

## The drain wrapper cost actix-web about 0.10; a body-less shortcut recovers part of it

A/B on actix-web, constant route, median HTTPAnt/bare, 8 interleaved passes of 5 rounds in one session (2026-12-16):

| Build | actix-web | hyper |
|---|---|---|
| bc8826c (before #71) | 0.78 | 0.90 |
| eca11ae (#71) | 0.695 | n/m |
| eca11ae with `drain::wrap` removed | 0.79 | n/m |
| main (dd5626c) | 0.645 | 0.835 |
| drain as its own service, body-less requests straight through | 0.685 | 0.86 |

`n/m`: not measured. A first attempt (one non-waiting look at the body, no timer) recovered nothing (0.615 against 0.615 for main). The shortcut recovers about 0.04 of
the 0.14 gap to bc8826c; the rest is not isolated (the range holds #77 to #85, each inside the spread). No cause is claimed for it.

## Where the actix-web ratio went, and what is and is not known (2026-12-16, 0.10.3)

Everything below is **measured with noise: the ranges overlap**, on a machine other lanes were building on, so differences of 0.02 to 0.04 cannot be read. Medians are HTTPAnt / bare, actix-web, constant route; `n` is the number of passes (each pass is 3 or 5 rounds), and the box load is the count of `cargo`, `rustc`, `clippy-driver` and `link` processes at launch where it was recorded.

| Measurement | Builds (median, range) | n | Load |
|---|---|---|---|
| Range A/B, 5 rounds | bc8826c 0.80 (0.76-0.89); eca11ae (#71) 0.685 (0.66-0.72); d47fde5 (#77) 0.71; e244c02 (#78) 0.67; b0a2cd9 (#79) 0.67; e3136df (#80) 0.685; 4700bee (#85) 0.68; 0e33dc8 0.655 (0.61-0.70) | 6 (5 for two) | not recorded |
| Drain A/B, 5 rounds | bc8826c 0.795; 6f7209b (#68) 0.79; eca11ae without `drain::wrap` 0.79; eca11ae 0.695 | 8 | not recorded |
| Layer A/B, 5 rounds, direct | bc8826c 0.77 (0.76-0.80); eca11ae without the drain 0.77 (0.72-0.82); 0e33dc8 0.675 (0.63-0.72); 0e33dc8 without the drain 0.735 (0.69-0.80); 0e33dc8 without the drain and `idle::wrap` 0.76 (0.74-0.81) | 6 | not recorded |
| 0.10.3 check, 3 rounds, plain build slot | bc8826c 0.815 (0.73-1.09); main at 0.10.3 0.66 (0.57-0.84); idle-timeout bypass 0.655 (0.46-0.79) | 6 | 4 to 76 |

- **What the data say:** the drain wrapper from #71 accounts for about 0.06 of the ratio and `idle::wrap` (the body read timeout) for about 0.025; the rest of the range between `bc8826c` and `0e33dc8` is inside the spread. 0.10.3 (#111) skips the drain for a request that cannot carry a body and recovered about 0.04, to 0.66 to 0.69 (`bc8826c` was 0.77 to 0.80 in the same sessions).
- **What they do not say:** which part of the remaining 0.08 is the two layers' per-request cost (a clone and an extra boxed future each) and which is noise. Taking the same shortcut in `idle::wrap` (`lane/idle-cost`, 7718c2a, pushed, not opened as a PR) measured 0.655 against 0.66, no gain.
- A clean A/B needs a box with no other build running (load at most 2); none was available. **No further optimisation is claimed**, and the 0.10.3 figure is accepted as measured with noise.
