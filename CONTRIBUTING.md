# Contributing to HTTPAnt

## Reporting

Use the [issue tracker](https://github.com/ThinkersJournal/httpant/issues). Report a suspected vulnerability privately instead, see
[SECURITY.md](SECURITY.md).

## The layout

- `crates/httpant-core`: types, router, extractors, errors.
- `crates/httpant-server`: the `Server` builder, the `ServerAdapter` trait and one adapter per web library (`*_adapter.rs`).
- `crates/httpant-client`: the client half.
- `crates/httpant-conformance`: the cases every adapter must pass, each with deliberately broken adapters ("mutants") it must catch.
- `src/`: the `httpant` facade, the production guide and the upgrade guide.
- `docs/`: design and measurements.

## Before a pull request

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked -p httpant-server --features actix-web --all-targets -- -D warnings
cargo test --locked
cargo test --locked -p httpant --doc --features tls,https
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo deny check
```

CI also checks the minimum Rust version, packages every crate and compares the public API with the published one (`cargo semver-checks`).

- A behaviour that all adapters should share gets a conformance case, and a mutant that the case catches.
- Do not edit the version or `CHANGELOG.md`: add one file under [`changelog.d`](changelog.d/README.md).
- Say what you measured and what you did not.

## A new adapter

Implement `ServerAdapter` (`crates/httpant-server/src/adapter.rs`): serve the service from `ServeOptions::wrap`, put a `PeerAddr` in each
request's extensions, and declare its `Capabilities`. Add it to `Server::with_adapter` and `ADAPTER_IDS` behind a cargo feature, and to the
conformance subjects. It is accepted when the suite passes and its declared capabilities match the measured ones.

## Licence

Contributions are licensed under MIT or Apache-2.0, at the user's option, as the project is.
