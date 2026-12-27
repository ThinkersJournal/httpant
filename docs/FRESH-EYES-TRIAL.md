# Fresh-eyes trial of the published-shape package

EXPECTATIONS 6.24: *a fresh-eyes trial (an agent given only the README must reach the example's result) is part of the first-release gate.* This is
the record of the first one. It is advice for the person deciding the publish, as well as a required step: a pass that reads as lucky, or an ugly
path it took, is a reason to hold.

**Run 1, 2026-10-31**, a fresh `sonnet` subagent (no memory of this project), Windows, offline, at `feat/release-packaging` (0.5.18 placeholder).
**Result: pass**, and the README was fixed from it; **run 2** and **run 3** (below), each with a new agent, also passed. All three tasks worked on the first attempt from the README alone, with no compiler error or warning. It took the agent about
60 seconds of work; about 25 s of that was the first compile.

## What the agent was given, and what it was not

- The README of the **packaged** `httpant` crate (byte-identical to the repository README, checked with `cmp`), and nothing else about HTTPAnt.
- A cargo configuration that replaces crates.io with a **directory source** holding the 40 crates a published `httpant` would pull in (vendored
  from a seed project that depends on it) **plus the four crates exactly as `cargo package` made them** (`httpant`, `httpant-core`,
  `httpant-server`, `httpant-client`, extracted from their `.crate` tarballs, with their checksums). So `cargo add httpant` resolves to the
  packaged 0.5.18 and the build compiles the packaged sources, not the checkout.
- Tasks: (1) from the README alone, create a binary project and get the first example running; (2) switch to the second example's
  `Server::with_adapter("hyper")?`; (3) find out what an unknown id does.
- Rules it was given: use only the README, do not read other folders or the vendored sources, do not search the web.

## Limits of the method (so the pass is not read as more than it is)

- **The agent was told, not prevented,** from reading other folders. Its report lists five tool calls and none of them looks outside the working
  directory, but nothing enforced it.
- **The mirror simulates publication.** A real stranger's `cargo add httpant` reads the crates.io index and downloads; here it reads a directory.
  What it cannot show: the crates.io page rendering, the docs.rs build, and how long a cold download takes.
- **One agent, one run, one platform.** An AI model is a proxy for a stranger, not a stranger; it has Rust knowledge a newcomer to Rust would not.
  It does show that nothing in the README or the package needs knowledge that is not written down.
- The `cargo add` output listed every optional feature (`actix-web`, `axum`, `http2`, `poem`, `salvo`, `tls`, `warp`), which is good, and means
  the agent could see the adapters exist without reading anything else.

## The agent's report (model output, quoted)

> **1. Commands, in order** (all in `...\scratchpad\trial\stranger`)
> 1. `cargo new try1`, which succeeded.
> 2. `cd try1 && cargo add httpant`, exit 0. It added httpant v0.5.18 and listed these optional features: actix-web, axum, http2, poem, salvo, tls, warp.
> 3. `cargo add tokio --features macros,rt-multi-thread`, exit 0. It added tokio v1.54.1.
> 4. I pasted the README's first example into `src/main.rs`, then ran `cargo run`. **Exit status 0.** The last lines were:
> ```
>    Compiling httpant v0.5.18
>    Compiling try1 v0.1.0 (...\stranger\try1)
>     Finished `dev` profile [unoptimized + debuginfo] target(s) in 25.83s
>      Running `target\debug\try1.exe`
> ```
> The example prints nothing, so a silent run with status 0 is the success signal.
> 5. I changed `Server::new()` to `Server::with_adapter("hyper")?` and added a println and the "nonexistent" check. `cargo run` again gave **exit status 0**:
> ```
>     Finished `dev` profile ... in 1.86s
>      Running `target\debug\try1.exe`
> ok: hello
> error: unknown adapter `nonexistent`: use one of ["hyper"]
> ```
>
> **2. Errors and warnings.** None, so nothing needed resolving.
>
> **3. Results.** Task 1: yes, 1 attempt. Task 2: yes, 1 attempt. Task 3: yes, 1 attempt (`Server::with_adapter("nonexistent")` returns an `Err`; matched
> on it and printed it with `{}`; the compiler needed no help, because `httpant::Error` implements `Display`).
>
> **4. README issues.**
> - **Mismatch on the error message.** The README says an unknown id "is an error that lists the ids you can use and the feature that enables each."
>   The actual message was ``unknown adapter `nonexistent`: use one of ["hyper"]``. It lists the usable ids, but it names no feature. With only default
>   features that may be right, since hyper needs none. A stranger would still not learn from the message that `axum` and the others exist, or which
>   feature turns them on. The README's own comment line does say that.
> - **Silent success.** The first example prints nothing, so a newcomer cannot tell it ran. The README could say "it prints nothing; exit code 0 is success".
> - **Second example is a fragment.** It only shows `with_adapter("hyper")?` inside a different program that ends in `server.shutdown().await`. I had to
>   work out for myself how to merge it with the first example. It worked, but the README never says the rest of the first example stays unchanged.
> - **Task 3 has no worked example.** The README never shows how to print an error. I used a `match` and `{}` from general Rust knowledge, and the
>   README's error sentence does not say the error implements `Display`.
> - **Bare `Result`.** `httpant::Result<()>` is used without explanation. It compiled fine.
> - **Minor.** The Install section comes after the first example, so a stranger copies code before seeing the setup commands.
>
> **5. Verdict.** Yes, a stranger can get from the README to a working program without help. It took about five minutes, most of it the first compile,
> and the cargo add output was clear. The single biggest friction was the gap between the README's claim about the unknown-id error and the real
> message, which lists only `hyper` and names no features. Close behind was the lack of any visible output from the first example.

(The agent's "about five minutes" is its own estimate; the harness measured about 60 s of agent work, most of it the first compile.)

## What was done about each finding

| finding | verdict | what changed |
|---|---|---|
| README claimed one error lists the ids *and* the feature | **right, and a wrong claim of ours.** There are two errors: `unknown adapter ...: use one of [...]` (an id that does not exist) and `adapter ... is not compiled in: enable the ... feature` (an id that exists but whose feature is off) | README now quotes both messages exactly and says which mistake gets which; both are covered by unit tests in `httpant-server` |
| the first example prints nothing | right | README says it prints nothing and that exit status 0 is the success signal |
| the second example is a fragment | right | it is now the first program with the one call changed, complete and compiled as a doctest, and the text says so |
| no way shown to print an error | right | README says `httpant::Error` prints with `{}` as a sentence ending with what to do next |
| bare `Result` | right | README says `httpant::Result<T>` is `Result<T, httpant::Error>` |
| Install after the example | **kept on purpose:** the rule (6.24) is that the hello-world comes first | a line under the example now points at the two `cargo add` commands |

The README changed after the trial in response to it, in wording only: the first example is unchanged byte for byte (and still checked against
`examples/hello.rs` and the hub card by a test), and the second now compiles as a complete program. The PM asked for a re-run on the revised
package; it follows.

## Run 2: the revised README, a new agent

**Run 2026-10-31**, a second fresh `sonnet` subagent (it was not told what the first found), on the crates re-packaged from the revised tree
(`feat/release-packaging`, 0.5.18 placeholder; the mirror was rebuilt, the README `cmp`-identical to the repository's). Same tasks, with task 3
widened to both errors. **Result: pass.** All three tasks first attempt, no error or warning, about 66 s of agent work.

- Task 1 and 2: `cargo add httpant` (added 0.5.18), `cargo add tokio ...`, the README's example in `src/main.rs`, `cargo run` exit 0; then
  `Server::new()` became `Server::with_adapter("hyper")?`, `cargo run` exit 0. It noted that "the program printed nothing, as the README says".
- Task 3 output, as the agent saw it: ``nonexistent: unknown adapter `nonexistent`: use one of ["hyper"]`` and
  ``axum: adapter `axum` is not compiled in: enable the `axum` feature``. Its words: "Both messages match the README's quoted text character for character."
- Its verdict (quoted): "yes, a stranger could get from the README to a working program without help. The README's instructions worked as written, and
  every message I saw matched what the README said. The single biggest friction was minor: the Install section is below the first example, and the
  README never shows the error-handling snippet for Task 3."

What it raised, and what was done:

| finding | verdict | what changed |
|---|---|---|
| no snippet for catching and printing the error | right | a short `match` example, compiled and run as a doctest (the README now has three doctests) |
| "Read them from `Origin`" is confusing; it could not tell what `Origin` is | right | the bullet now says a handler reads `httpant::server::Origin` from the request's extensions, and what it holds (client address, scheme, whether it came through a trusted proxy) |
| Install is below the first example | kept on purpose (rule 6.24: the hello-world first); the sentence under the example points at it, and the agent noted that sentence | none |
| it did not test the "id from your settings" claim, nor the feature-off message with the feature on | not a defect; the first is a `&str` argument, the second is covered by unit tests in `httpant-server` | none |

These two wording changes (a sentence, and a doctested snippet) came after run 2; run 3 covers them.

## Run 3: the final packaged form, a third agent

**Run 2026-10-31**, a third fresh `sonnet` subagent, on the crates re-packaged after the packaging branch was rebased onto `main` (restructure #37
merged; 0.5.18 placeholder; README `cmp`-identical to the repository's; mirror refreshed). Same tasks as run 2. **Result: pass.** All three tasks first
attempt, exit status 0 each time, no error or warning; the cold first compile took 1 m 44 s. Both messages matched the README character for character.

Its words (quoted): "Yes, a stranger can get from README to a working program without help. Install, the first example, the adapter switch and both error
messages all worked as written, first try, with no warnings. The single biggest friction was minor: the first example is silent ... and the cold build
takes about 1m45s." Smaller notes it raised, none acted on: the README does not show a full axum example (it says `cargo add httpant --features axum`;
the agent did not try that path); it does not state the minimum Rust version in words (it points at `rust-version` in `Cargo.toml`, which the packaged
crate does contain); it does not mention the cold build time. Not defects; recorded here so the PM can decide whether any is worth a line.

## To repeat it

1. `cargo package --workspace --locked --allow-dirty --no-verify` (the `.crate` files appear in `target/package/`).
2. Make a seed project that depends on `httpant` (by path) and `tokio`, and `cargo vendor` it into a `vendor/` directory; extract the four `.crate`
   files into `vendor/`, each with a `.cargo-checksum.json` of `{"files":{},"package":"<sha256 of the .crate>"}`.
3. In an empty directory put the packaged `README.md` and a `.cargo/config.toml` that replaces `crates-io` with that directory and sets
   `net.offline = true`.
4. Give a fresh agent (on Sonnet, never Opus) only that directory and the three tasks above.

## Run 4 (2026-12-05): the 0.9.6 README, a service over two adapters

A fresh `sonnet` subagent, README only, on the crates packaged from `origin/main` at `ef8a0de` (0.9.6, not yet on crates.io then) in an offline
mirror, as in "To repeat it" (extract with `tar --force-local` under Git Bash). Task: a small notes service with its client, over `hyper` and `axum`,
run until Ctrl-C, one JSON response, an unknown adapter. **Result: pass**, every item done; the JSON response took four attempts. The same limits as
above apply: it was told, not prevented, from reading elsewhere, and its starting directory was this repository.

### The agent's report (model output, quoted; the scratch path is shortened)

> ## httpant 0.9.6 trial report
>
> All task items work on both hyper and axum, with the assertions passing. All work stayed in `...\trial`, and the README was the only documentation I read. One compiler error printed a vendored source path with a line of its signature; I did not open it.
>
> ### 1. Commands and exit results
> | Command | Exit |
> |---|---|
> | `cargo init --name notes` | 0 |
> | `cargo add httpant --features axum` (got 0.9.6) | 0 |
> | `cargo add tokio --features macros,rt-multi-thread,signal` | 0 |
> | `cargo add serde --features derive`, `cargo add serde_json` | 0, 0 |
> | `cargo build` on the empty project | 0, two unused-dependency warnings |
> | `cargo build` while writing the code | 101 four times, then 0 |
> | `cargo run -q` with no argument, `hyper`, `axum` | 0, "all checks passed" |
> | `cargo run -q -- nonexistent` | 2 (my own exit code) |
> | `cargo run -q -- poem` | 2 (feature not enabled) |
> | `timeout 5 ./target/debug/notes.exe axum --serve` | 124: still running when `timeout` killed it |
> | `cargo remove serde`, `cargo build`, runs on hyper and axum | all 0 |
>
> Messages for the two bad adapter names:
> ```
> unknown adapter `nonexistent`: use one of ["hyper", "axum"]
> adapter `poem` is not compiled in: enable the `poem` feature
> ```
>
> ### 2. Errors and warnings
> 1. **Warnings, unused `httpant` and `serde_json`:** expected on the empty project; they went away once the code used them.
> 2. **E0432, no `Json` or `StatusCode` in the root:** I guessed `httpant::http::StatusCode` (correct) and `httpant::response::Json` (wrong).
> 3. **E0432, no `httpant::response`:** I gave up on a `Json` type and removed the `Serialize` struct. I did not try other paths, so I can't say no JSON helper exists.
> 4. **E0277, `Handler<_>` not implemented:** I had returned `([("content-type", "application/json")], body)`, an axum habit. The message did not say which return type was at fault or what is accepted.
> 5. **E0277, `Body: From<String>` not implemented:** I had tried `Response::new(body.into())`. I switched to `httpant::IntoResponse::into_response(body)` and then inserted the header, which compiled.
>
> The `serde` dependency ended up unused, so I removed it. The final build showed no warnings.
>
> ### 3. Task items
> | Item | Done | Attempts | README or guess |
> |---|---|---|---|
> | `GET /health` | yes | 1 | README |
> | `POST /notes` stores the body | yes | 1 | README (`req.into_body().text(n)`); shared state via `Arc<Mutex>` and `move` closures was a guess |
> | 201 with id | yes | 1 for the tuple, 2 for the import | Guess: `(StatusCode, String)` and `httpant::http` |
> | `GET /notes/:id`, 404 | yes | 1 | `:name` and `PathParams` from README; the 404 tuple was a guess |
> | Refuse over 4 KiB (413) | yes; 4096 accepted, 4097 refused | 1 | README |
> | Client for every route, status codes | yes | 1 | README (`status() == 200`) |
> | Send a header and read it in a handler | yes | 1 | Guess: `.header(k, v)` and `req.headers().get()` |
> | Adapter from the command line, print it | yes | 1 | README. I print the string I passed in; I did not look for a way to ask the server which adapter it is |
> | Run on hyper and axum | yes | 1 | README |
> | Run until Ctrl-C | built; Ctrl-C and shutdown after it not tested | 1 | README only says to wait for something and points to the guide; I used `tokio::signal::ctrl_c()` from my own Tokio knowledge |
> | JSON response (`GET /stats`) | yes, content type and body asserted | 4 | Pure guessing; the README says nothing about JSON |
> | Unknown adapter message | yes | 1 | README, accurate (the list grows with enabled features) |
>
> In `--serve` mode I did not send a request from outside the process. The port is random and printed at startup.
>
> ### 4a. README gaps
> - No example of setting a status code, and no mention of where `StatusCode` or `HeaderValue` live (`httpant::http`).
> - No list of what implements `IntoResponse`. "A `&str` here" is the only hint.
> - Nothing on JSON, either as a helper or as "build it yourself".
> - Nothing on setting response headers.
> - Nothing on reading request headers, or setting them on the client.
> - Nothing on shared state between handlers.
> - No Ctrl-C snippet. It is deferred to an online guide, which was not available to me, and the `tokio` `signal` feature is not mentioned.
> - No fixed port example for a server meant to stay up (easy to guess).
> - It does not say whether the client's `status()` and `headers()` types are the `http` crate's.
>
> ### 4b. Library limitations and surprises
> - A header array in a response tuple, as in axum, is not accepted.
> - `Body` has no `From<String>`, so `Response::new(string.into())` fails.
> - I found no JSON helper at the two places I tried.
> - The `Handler<_>` error is unhelpful when only the return type is wrong.
> - Pleasant: `(StatusCode, String)`, `?` inside a handler returning `Result<_, httpant::Error>`, the exact 4 KiB boundary, and identical behaviour on both adapters for what I tested. The adapter error messages were clear.
>
> ### 5. Verdict
> It is good to use. The README's paths (routing, limits, client, adapter choice) worked first time, and switching adapters took no code changes. The biggest friction is building responses beyond a plain string: status, headers and JSON are undocumented in the README, and JSON cost me all of the failed builds. One README example returning `(StatusCode::CREATED, ...)` and a JSON response with a `content-type` header would have removed nearly all of it.
>
> ### Final `src/main.rs`
> ```rust
> use httpant::server::Limits;
> use httpant::{Client, PathParams, Request, Server};
> use httpant::http::StatusCode;
> use std::sync::{Arc, Mutex};
>
>
> type Notes = Arc<Mutex<Vec<String>>>;
>
> #[tokio::main]
> async fn main() -> httpant::Result<()> {
>     let args: Vec<String> = std::env::args().skip(1).collect();
>     let serve = args.iter().any(|a| a == "--serve");
>     let adapter = args.iter().find(|a| !a.starts_with("--")).map(String::as_str).unwrap_or("hyper");
>
>     let app = match Server::with_adapter(adapter) {
>         Ok(app) => app,
>         Err(e) => {
>             eprintln!("{e}");
>             std::process::exit(2);
>         }
>     };
>
>     let notes: Notes = Arc::default();
>     let (n_post, n_get, n_stats) = (notes.clone(), notes.clone(), notes);
>
>     let mut limits = Limits::default();
>     limits.max_body_bytes = Some(4 * 1024);
>
>     let server = app
>         .limits(limits)
>         .get("/health", || async { "ok" })
>         .post("/notes", move |req: Request| {
>             let notes = n_post.clone();
>             async move {
>                 let author = req
>                     .headers()
>                     .get("x-author")
>                     .and_then(|v| v.to_str().ok())
>                     .unwrap_or("anonymous")
>                     .to_string();
>                 let body = req.into_body().text(4 * 1024).await?;
>                 let mut notes = notes.lock().unwrap();
>                 notes.push(format!("{author}: {body}"));
>                 Ok::<_, httpant::Error>((StatusCode::CREATED, notes.len().to_string()))
>             }
>         })
>         .get("/notes/:id", move |p: PathParams| {
>             let notes = n_get.clone();
>             async move {
>                 let note = p
>                     .get("id")
>                     .and_then(|s| s.parse::<usize>().ok())
>                     .and_then(|id| id.checked_sub(1))
>                     .and_then(|i| notes.lock().unwrap().get(i).cloned());
>                 match note {
>                     Some(n) => (StatusCode::OK, n),
>                     None => (StatusCode::NOT_FOUND, "no such note".to_string()),
>                 }
>             }
>         })
>         .get("/stats", move || {
>             let notes = n_stats.clone();
>             async move {
>                 let body = serde_json::json!({ "count": notes.lock().unwrap().len() }).to_string();
>                 let mut res = httpant::IntoResponse::into_response(body);
>                 res.headers_mut().insert("content-type", httpant::http::HeaderValue::from_static("application/json"));
>                 res
>             }
>         })
>         .bind("127.0.0.1:0")
>         .await?;
>
>     let base = format!("http://{}", server.addr());
>     println!("serving with adapter {adapter} on {base}");
>
>     let client = Client::new();
>     let r = client.get(format!("{base}/health")).send().await?;
>     assert_eq!(r.status(), 200);
>     assert_eq!(r.text().await?, "ok");
>
>     let r = client
>         .post(format!("{base}/notes"))
>         .header("x-author", "ada")
>         .body("hello")
>         .send()
>         .await?;
>     assert_eq!(r.status(), 201);
>     let id = r.text().await?;
>     assert_eq!(id, "1");
>
>     let r = client.get(format!("{base}/notes/{id}")).send().await?;
>     assert_eq!(r.status(), 200);
>     assert_eq!(r.text().await?, "ada: hello");
>
>     for missing in ["999", "0", "abc"] {
>         let r = client.get(format!("{base}/notes/{missing}")).send().await?;
>         assert_eq!(r.status(), 404);
>     }
>
>     // Exactly at the limit is accepted; one byte over is refused.
>     let r = client.post(format!("{base}/notes")).body("x".repeat(4096)).send().await?;
>     assert_eq!(r.status(), 201);
>     let r = client.post(format!("{base}/notes")).body("x".repeat(4097)).send().await?;
>     assert_eq!(r.status(), 413);
>
>     let r = client.get(format!("{base}/stats")).send().await?;
>     assert_eq!(r.status(), 200);
>     assert_eq!(r.headers().get("content-type").unwrap(), "application/json");
>     let v: serde_json::Value = serde_json::from_str(&r.text().await?).unwrap();
>     assert_eq!(v["count"], 2);
>
>     println!("all checks passed");
>     if serve {
>         println!("serving until Ctrl-C");
>         tokio::signal::ctrl_c().await.expect("cannot listen for Ctrl-C");
>     }
>     server.shutdown().await
> }
> ```
>
> The adapter name is the first argument not starting with `--`; add `--serve` to keep the server running.

### What was done about each finding

| finding | what changed |
|---|---|
| status codes, response and request headers, JSON, shared state, what is `IntoResponse`, where the `http` types are | README section "Status, headers, JSON and shared state", with a compiled example |
| Ctrl-C and the tokio `signal` feature | already said in the README on this branch (not in the 0.9.6 text the agent had) |
| printing the adapter | `Server::adapter_id`, on this branch |
| fixed port | left: the examples take `127.0.0.1:0` so they can run anywhere |
| no header array or `HeaderMap` tuple, no `Body: From<String>`, unhelpful `Handler` error | ROADMAP row 38 |
| no JSON helper | left: documented as not offered |

## Run 5 (2026-12-15): the 0.10.0 README against the published crates

A fresh `sonnet` subagent, given only the README at `8a3d8b7` and the real crates.io (httpant 0.10.0 published), told not to read other folders, the web or the registry sources (told, not prevented). About 164 s, 110 s of it waiting for build slots. **Pass**: the first example, the `hyper` example, both unknown-adapter messages (`unknown adapter `nonexistent`: use one of ["hyper"]`, `adapter `axum` is not compiled in: enable the `axum` feature`) and the routes/limits example all built without a warning and matched the README. Not tried: TLS, JSON, State, Form, proxy.

Its notes, for the README owner: example 2 prints nothing, like example 1, and the "exit status 0 worked" sentence is stated only for the first; later examples need `src/bin/*.rs` and `cargo run --bin`, which the README does not say (a plain `cargo run` then stops working); the features (`actix-web`, `axum`, `http2`, `https`, `poem`, `salvo`, `tls`, `warp`) are never listed in one place; the C-compiler need of `tls` and `https` is far below the Install section; `serde_json` appears only in the example at line 73.

## Run 6 (2026-12-19): the README against the published 0.10.8 crates

A fresh `sonnet` subagent, given only `README.md` (byte-identical to `v0.10.8:README.md`, `v0.10.8` = `571dd9c`, checked with `cmp`) and the real crates.io, where `cargo add httpant` gave 0.10.8; told not to read other folders, the web or registry sources (told, not prevented). About 47 minutes, nearly all of it waiting for build slots (the first `cargo new` waited 850 s); compiling took 30 to 115 s a project on a shared target directory. **Pass**: the first example (silent, exit 0), the `hyper` example, both unknown-adapter messages (`unknown adapter `nonexistent`: use one of ["hyper"]` and `adapter `axum` is not compiled in: enable the `axum` feature`, matching the README), the routes and limits example (its 413 and `:name` assertions held), the JSON and headers example (201, `application/json`, `{"count":1}`), and an `https` client GET (`ok 200 OK`, with the `https` feature) all built without a warning and ran with exit 0. A bonus probe, a client GET of an `https://` URL without the feature, printed `scheme `https` is not compiled in: enable the `https` feature`.

An earlier run the same day against 0.10.6 (same README bytes) also passed, on the same set plus a `Form` and `State` handler the agent had to guess. Not tried in either run, because the README has no code for them: `Form<T>`, `State<T>` with `Server::state`, `Json<T>` as a request body, `Client::builder()` options, server TLS and `CertSource`, and the adapters other than `hyper` enabled.

Its notes, for the README owner (condensed): `Form<T>` and `State<T>` appear in prose only; the "Choose the web library" section has no example of a non-hyper adapter; there is no https client or server TLS code; the Install section implies `tokio` for every example though the two adapter-error snippets are plain `fn main`; "where the file goes" is one line but was enough. Run 5's notes (silent examples, `src/bin`, features in one place) did not recur. Limits beyond those above: the agent ran projects t2 to t6 as parallel background chains on a shared `CARGO_TARGET_DIR`, and did not verify the README's "compiled and run in CI" sentence.

## Run 7 (2026-12-21): a JSON POST on the axum adapter, against the published 0.10.10 crates

A fresh `sonnet` subagent, given only `README.md` (the text of `origin/main` at `da19259`, 13 kB) and the real crates.io, where `cargo add httpant` gave 0.10.10; told not to read other folders, the web or the registry sources (told, not prevented; its report says it did not look). Task not used in runs 1 to 6: serve `POST /count` on `Server::with_adapter("axum")` that reads a `Json<T>` body and answers `201` with JSON, and call it with httpant's own client.
**Result: pass after one fix.** The first build failed with three errors of one cause: the agent guessed `.json(&value)` on the client's `RequestBuilder`, which did not exist at 0.10.10 (the other two errors follow from it). It then sent the body as `.header("content-type", "application/json").body(text)` and the second build printed `201 Created` and `{"count":3}`. Waits for a build slot were 165 to 365 s each. I ran the same program separately and got the same two outcomes (the `.json()` error, then the same output).

Its notes, for the README owner: the README never said how the client sends JSON (it pointed to the guide), never showed the `Json<T>` closure form, and did not say the handler's type needs `serde` with `derive`. All three are now one sentence in the README (this change). `Server::with_adapter("axum")` with the feature on worked as the README's comment on the `"hyper"` example implied. Whether the client should have a `.json()` method is a question for the owner, not decided here.
Still untried, because the README has no code for them: `Form<T>`, `State<T>`, server TLS/`CertSource`, adapters other than axum.

## Run 8 (2026-12-21): a custom name lookup under the private-address guard, on the branch before it is published

A fresh `sonnet` subagent, given only `README.md` of `lane/client-resolver` at `65316bc` (14 kB) and told not to read other folders, the web, or the dependency's sources (told, not prevented; its report says it did not look). Because the release is not on crates.io yet it depended on the branch by path (`httpant = { path = ".." }`), so this run shows the README and the API together but not `cargo add`. Task: build a client that refuses private addresses, looks names up with its own `Resolve` (`internal.example` -> `10.0.0.5`), request `http://internal.example/` and print the error.
**Result: pass on the first attempt, 0 compile errors**, by copying the README's example and replacing the `assert!` with a `println!`. Reported output (not re-run by me; it is the `PrivateAddress` text in `error.rs`): `refused to connect to the private address 10.0.0.5: this client was built to refuse loopback, private, link-local and other non-public addresses; ...`. It finished at once, no hang; about 23 s with a warm cache.

Its notes: (1) the example has no `Cargo.toml`, so a reader goes back to Install for tokio; (2) the example only asserted, so the printed text had to be inferred; the example now prints it (this change); (3) what an `https` URL does without the `https` feature is not said in this section (it is said elsewhere). Nothing was wrong or misleading.
Still untried: a resolver that returns a public address next to a private one (the unit tests hold that), and `https`.

## Run 9 (2026-12-24): the client's `.json(&value)` and `.json::<T>()`, on the branch before it is published

A fresh `sonnet` subagent, given only `README.md` of `lane/client-json` at `359b924` (told, not prevented, to read nothing else; its report says it did not). It depended on the branch by path, so this shows the README with the API, not `cargo add`. Task: a server with `POST /count` taking JSON and `GET /plain` returning text, and the client in the same program posting a struct, reading the reply into a struct, and printing the error for `/plain` read as JSON.
**Result: pass on the first attempt, 0 compile errors**, by adapting the README's last JSON example. It reported (not re-run by me) `Count { count: 2 }` and `error: the response is not JSON (its content type is text/plain): read it as text or bytes instead`. The first build waited about 1.5 h for a build slot; its first report said "blocked" and was corrected when the build ran.

Its notes: the README did not show the not-JSON error text (it does now); the example returns `StatusCode::CREATED` without saying the status is free to choose; the Install note that later examples need `serde_json` applies to the second example only (the client example needs only `serde`). Nothing was wrong or misleading.

## Run 10 (2026-12-24): a request served through a non-hyper adapter (axum), on the branch before it is published

A fresh `sonnet` subagent, README only (the "Choose the web library" section had no non-hyper example before this branch; `lane/readme-axum` at `0ebcee5` added one), told not to build; it wrote `Cargo.toml` and `src/main.rs` (path dependency, feature `axum`) and I built and ran it once. Task: `GET /hello` answered "hi" through axum, fetched by httpant's client, print the status and body and which web library runs.
**Result: 0 compile errors; the program printed `status: 200 OK` and `body: hi`** (my run, 11:37Z). It printed nothing for "which library": the README did not say how, though `Server::adapter_id()` exists. Fixed: the README now says it and the example asserts it (the conformance test `the_readme_axum_program_serves_hello_through_axum` asserts the same).
Its guesses, one line each: status printed with `{}` (works: `200 OK`); "status text" read as the status line; port 0 and `server.addr()` copied from the first example; `server.shutdown().await` as the tail copied from the guide example; tokio `"1"` and edition 2021 from nothing in the README (compiled). Misleading: "change only the id" hid that the feature is a separate step (reworded to "two steps"). The adapter_id guess is the only behaviour it could not make; none of the others changed behaviour.

## Run 11 (2026-12-24): the first screen of the README, read twice

Two fresh `sonnet` subagents, each given only the first 41 lines of `README.md` (the text of `origin/main` at `704d249` for the first, this branch for the second), no tools but one read, told to answer six short questions (what is this, the commands, the program, what `127.0.0.1:0` means, what was unclear, what to learn next). Nothing was built: a read test, not a build test.
**Before:** the reader understood the project and the program, but named three gaps: the README never says to create a project first (it guessed `cargo new myapp && cd myapp`), `127.0.0.1:0` was unexplained (it guessed), and a program that prints nothing is a weak first success (it had to trust the exit code).
**After:** the first screen now gives `cargo new hello && cd hello`, the two `cargo add` commands, where the program goes and `cargo run`, and says what port 0 is. The second reader listed the commands in order, explained port 0 correctly and knew it had worked from exit status 0. Its remaining doubts, one line each: "put the program in `src/main.rs`" might not mean replace the generated file (fixed: now says "replace the generated `src/main.rs`"); the two `cargo add` commands are further down the page (kept on purpose, the rule is that the program comes first; the sentence names them and the Install section is the next heading, so the README answers it); no minimum Rust version on the first screen (kept: it is under Status, which the first screen does not show, so the README does not answer it there).
Not tried: building or running the program from a project made this way (the program is the same text that `examples/hello.rs` and a doctest run).

## Run 12 (2026-12-26): a cold read of the README, no commands, against main 25aa47a

One `sonnet` subagent was told to read only `README.md` and report where a reader could not proceed (categories a to e, quoted words). It reported **50 items** and listed 16 things it guessed. Each was checked against the README text and, where a claim was involved, the source; its tool use was one read (the report says nothing was run).

| Verdict | Count | Items (the agent's numbers) |
|---|---|---|
| real, fixed on `lane/readme-trial12` | 8 | 4 ("needs nothing else" next to a tokio line), 5 (`CertSource` unnamed), 14 (the guide named before its link), 36 ("target" is the request target, `max_uri_len`), 38 (peers you list: `Server::trusted_proxies`), 40 (ambiguous "as does the query string"), 44 (`RootStore::Os \| Both` reads as a bitwise OR; variants are `Bundled`, `Os`, `Both`), 48 (CI checked only the default build on 1.95; the CI step is added on `lane/mutants-0110` and the sentence now says what it checks) |
| real, low, not changed | 6 | 12 (`*name` read like any parameter: no test yet, so no sentence added), 18 (`State`/`Form` have no example in the README), 22 (the JSON error variant is not named), 45 (what happens at the redirect limit), 47 (what the lockfile claim means to a crates.io reader), 37 (whether the 30 s is configurable) |
| not a gap (the text answers it, or the code block compiles in CI) | 29 | 1, 2, 3, 6, 7, 8, 9, 10, 11, 15, 16, 17, 19, 20, 21, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 39 |
| not a gap, minor or answered elsewhere in the README | 4 | 41 (`CryptoProvider` is a rustls name; stated as such by "rustls"), 46, 49, 50 |
| guess-open (needs the code or a run, not read) | 3 | 13 (whether dropping a server stops it), 42, 43 |

8 + 6 + 29 + 4 + 3 = 50. "Not a gap" is my reading and one reader's report; the 29 were not re-run with a second reader. Round 2 is not run yet: a verified count of 0 needs a fresh reader on the fixed README.

**Round 2 (same day, a fresh `sonnet` reader, README only, at `lane/readme-trial12` 818ec9b): 42 items.** Checked the same way: 5 real and fixed (2: my own round-1 wording "only tokio, above" was ambiguous; 16: `.json(&value)` needs a `Serialize` value; 33: "the crate this replaces" unnamed; 35: the `tls` row did not say warp is the exception; 38: CI list did not name `http2`), 1 guess-open (36: what `http2` does with `actix-web`; needs a run, not read), 13 real-low and unchanged (3, 5, 11, 15, 22, 26, 27, 28, 29, 30, 34, 37, 39), 23 not a gap (1, 4, 6, 7, 8, 9, 10, 12, 13, 14, 17, 18, 19, 20, 21, 23, 24, 25, 31, 32, 40, 41, 42). 5 + 1 + 13 + 23 = 42; ids 1 to 42 each appear once. Verified-real counts: round 1: 8, round 2: 5. Not 0 and not flat, so round 3 on the fixed README is next.

Round 3 (README at `6e2a1df`, fresh Sonnet reader, README only, nothing run): 28 items. My reading of each against the text and `crates/*/src`: 3 real and fixed (13 "both halves" had no referent; 16 `json_limited` named no receiver or argument; 11 the `Err` side of `Result<T, E>` was not said; the source is `impl<T: IntoResponse, E: IntoResponse> IntoResponse for Result<T, E>`, `response.rs:116`), 11 real-low unchanged (3, 4, 7, 8, 14, 18, 22, 24, 26, 12 on the `headers` wording is judged not a gap), and the rest not a gap or skipped by the reader (1, 2, 5, 6, 9, 10, 15, 17, 19, 20, 21, 23, 25, 27, 28). Verified-real counts by round: 8, 5, 3. Falling, not yet 0 or flat twice, so a round 4 follows. Classification is my reading only, with no second pass over the "not a gap" calls.

Round 4 (README at `d311ff4`, fresh Sonnet reader, README only, nothing run): 44 items (the reader skipped 44 itself). Verified against the text and source: 2 real and fixed (19 "the id is a different mistake" was a garbled sentence of mine; 12 the default JSON size limit was never given, and the source says `DEFAULT_BODY_LIMIT` is 2 MiB, `capabilities.rs:3`), the rest repeat round-3 real-low items (CertSource, `http2` without `tls`, `*name`, `Form`/`State` examples, timeouts' defaults, the proxy sentence, `http2` with actix-web) or are not gaps (for example 18, where `Server::adapter_id()` is ordinary Rust notation for a method). Verified-real counts by round: 8, 5, 3, 2. Falling by one, not 0 and not flat, so a round 5 follows. Classification is my reading only.

Round 5 (README at `d112df4`, fresh Sonnet reader, README only, nothing run): 31 items. Verified against the text and source: 1 real and fixed (25 and 5: "Raise or remove a limit with one call" named no call; it now names `Server::limits` and `Server::shutdown_grace`, both in `httpant-server/src/lib.rs`; I did not claim `None` removes a limit, because I did not verify that), the rest repeat earlier real-low items (CertSource, `http2` without `tls`, `*name`, `State`/`Form`, timeouts, `Origin`, `trusted_proxies`) or are not gaps. Verified-real counts by round: 8, 5, 3, 2, 1. Not 0 and not flat, so a round 6 follows. Classification is my reading only.

Round 6 (README at `fd9285a`, fresh Sonnet reader, README only, nothing run): 57 items. Verified against the text: 2 real and fixed (3 "the example builds its value with `cargo add serde_json`" was a garbled sentence of mine; 25 "the private-address guard" was used before the text names the option that switches it on), the rest repeat earlier items or are not gaps. Two stay open for a run, not a read: what `bind` returns and whether dropping a `Server` stops it (56, 57). Verified-real counts by round: 8, 5, 3, 2, 1, 2. Classification is my reading only.

Round 7 (README at `4c5dd6e`, fresh Sonnet reader, README only, nothing run): 57 items. Verified against the text: 1 real and fixed (33 "in code that says so" was a phrase two readers called cryptic; dropped), the rest repeat earlier items or are not gaps (for example 46: the "every `Error` prints what to do next" claim is about `Error`, not about a limitation note). Verified-real counts by round: 8, 5, 3, 2, 1, 2, 1. **Stop, with the reason:** the rule's literal condition (0, or flat twice) is not met; the count has hovered at 1 to 2 for four rounds, and each of those was a phrase I introduced in an earlier round's edit. What every reader still reports is the same set of real-low items (an example of implementing `CertSource`, `http2` without `tls`, how to read `*name`, `State`/`Form` examples, the timeouts' default values and method names, `trusted_proxies`' argument, `Origin` access, what `bind` returns and whether dropping a `Server` stops it). Closing those means adding examples and API detail, not rewording, and the last two need a run. Classification is my reading only, with no second pass over the "not a gap" calls.

### Run 12, round 8 (README at `f6e737d`, one fresh Sonnet reader, README only; classification mine)

111 items reported. Every one is classified, and the counts add up: **5 real + 7 duplicate + 44 real-low + 55 not a gap = 111**. This is the first round read after the round-7 stop, so "last edits not re-read" is closed for `f6e737d` only (the fixes below are not re-read); the trial is still **not converged** (5 real in this round).

- **Real (5), fixed on `lane/client-builders`:** 10 (the `http2` row said "needs `tls`" against the cleartext h2c section), 13 ("a handler that needs the body takes the `Request`" against `Json<T>` / `Form<T>`), 38 (a stray capital after a semicolon), 88 (a garbled "Run (`tests/h2c.rs`...)" sentence), 108 (the README said "actix-web has no HTTP/2"; read 2026-12-27 03:10Z from crates.io, actix-web 4.25.0 has an `http2` feature, on by default, enabled through `actix-http` 3.24.0's `http2` -> `h2`; what is true is that httpant serves actix-web without it because that needs the `h2` 0.3 line, RUSTSEC-2026-0258, so the README now says that; `docs/CAPABILITY-MATRIX.md` and `docs/H2C-POLICY.md` still use the shorter "no HTTP/2" and are not changed here).
- **Duplicate (7):** 25 (of 24), 31 (of 13), 42 (of 17), 57 (of 2), 80 (of 9), 83 (of 78), 85 (of 10).
- **Real-low (44), ROADMAP work, not fixed:** 2, 5, 9, 14, 15, 18, 19, 22, 24, 27, 29, 39, 40, 43, 44, 48, 49, 59, 60, 62, 63, 65, 67, 69, 71, 72, 73, 76, 77, 78, 79, 81, 82, 86, 87, 89, 92, 96, 97, 101, 103, 104, 110, 111. Real-low means the README is defensible but the reader would need a second source (a forward reference, an unstated default, a missing example). 63 (the "26 server cases and 9 client cases" count) was not re-counted this round.
- **Not a gap (55):** 1, 3, 4, 6, 7, 8, 11, 12, 16, 17, 20, 21, 23, 26, 28, 30, 32, 33, 34, 35, 36, 37, 41, 45, 46, 47, 50, 51, 52, 53, 54, 55, 56, 58, 61, 64, 66, 68, 70, 74, 75, 84, 90, 91, 93, 94, 95, 98, 99, 100, 102, 105, 106, 107, 109. Checked by a run or by code: 17, 36, 41, 91, 93, 95 (the README doctests compile and pass, 22 ok at this commit), 37 (row 56 test), 56 (the `adapter_id` doctest), 84 (`add_root_pem` takes `impl AsRef<[u8]>`, so a `String` works). The other 46 are checked by re-reading the README text, which already answers the item or whose answer is standard Rust.

Stop rule for round 9 (pm-ants): verified-real 0, or two equal counts of the same kind with a reason.

**The 44 real-low, one reason each (none fixed in this PR; they are ROADMAP row 58):**
- A forward reference or a term used before it is explained (9): 2, 9, 19, 48, 62, 72, 86, 97, 110.
- An unstated default or meaning (6): 14, 15, 65, 73, 76, 104.
- A missing example or API detail (20): 5, 22, 29, 43, 59, 60, 69, 71, 77, 78, 79, 81, 82, 87, 89, 92, 96, 101, 103, 111.
- A behaviour the README does not show and no run here has shown (9): 18, 24, 27, 39, 40, 44, 49, 63, 67.
Why not fixed: each one is answerable from the guide or the API docs, and answering all 44 in the README would add dozens of sentences to a file that is already about 27 KB.

**Spot-check of the 46 text-only not-a-gap items, by code or run (read 2026-12-27, branch `0d34835`):** 3 (`response.rs:51`, the impl is for `&'static str` only), 4 (`response.rs:116`, `Result<T, E>` needs both `IntoResponse`), 12 (`router.rs:587`, a test that `{x}` is a literal segment), 16 (`body.rs:135`, `text(limit)` returns `Result<String>`), 20 (`adapter.rs:230`, `shutdown(mut self)` consumes the server), 35 (`httpant-core/src/lib.rs:37`, `Request` is `http::Request<Body>`), 54 (`httpant-server/src/lib.rs:189-197`, the adapter ids are the feature names), 70 (`lib.rs:59`, `Origin` is re-exported), 107 (`no_h2_0_3_is_in_the_lockfile`, in the 22 passing `readme_claims`). Nine of the ten asked for; item 105 (warp refuses a TLS acceptor by name) was confirmed afterwards by a run at `e6873cb`: `tests/tls.rs:824` `warp_refuses_a_tls_acceptor_by_name_and_never_serves_in_clear` passes, and fails by name when warp's `tls` capability is set to `Yes` in `warp_adapter.rs:39` (restored). So all ten agreed with the README.

### Run 12, round 9 (README at `0d34835`, one fresh Sonnet reader, README only; classification mine)

The brief was narrower than round 8's (contradictions, wrong claims, undefined terms and broken examples only), so 33 items against round 8's 111 is not a comparison. **33 items: 0 real + 23 duplicate of a round-8 item + 4 new real-low + 6 new not-a-gap = 33.**
- Duplicates of round 8 (23): 2, 3, 5, 7, 9, 11, 12, 13, 15, 16, 17, 18, 19, 21, 23, 24, 25, 26, 27, 28, 30, 31, 32.
- New real-low (4): 6 (the two return-type lists differ in length), 8 (a `State<T>` nobody gave: the README does not say it is a runtime `500`; the core test `state_nobody_gave_is_500_and_the_handler_does_not_run` shows it), 20 (what a `None` server name means), 22 ("left off" against the `Cargo.lock` remark).
- New not a gap (6): 1, 4, 10, 14, 29, 33.
- **Stop rule met: verified-real 0 in round 9.** The caveat stays: the brief changed between rounds, so this is not a like-for-like drop; the fixes after `f6e737d` were read in this round (it read `0d34835`); and 0 real is my classification of 33 items from one reader.
