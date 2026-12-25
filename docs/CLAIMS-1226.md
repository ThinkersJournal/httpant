# Claims of the combined 12-26 PR: new public items and where each is tested

Read from `lane/combined-1226` at 14d1c38 (not run for this table; the gate ran the suites at 84082a1). One row per new public item or new sentence.

| Item | Claim | Test, by name (or UNTESTED) |
|---|---|---|
| `Resolve` trait, `crates/httpant-client/src/resolve.rs` | the answer is returned as given with the guard off | `a_custom_answer_is_returned_as_given_with_the_guard_off` |
| same | guard on: only public addresses of a mixed answer are kept | `with_the_guard_on_only_the_public_addresses_of_a_mixed_answer_are_kept` |
| same | guard on: an all-private answer is `PrivateAddress` whoever gave it | `with_the_guard_on_an_answer_of_only_private_addresses_is_refused_by_name` |
| same | an IP written in the URL is never looked up | `an_ip_address_in_the_url_is_never_looked_up` |
| same | the port is the URL's, the hook is used | `the_hook_is_used_and_the_url_port_is_kept` |
| same | addresses are tried in order | `the_addresses_of_an_answer_are_tried_in_order_and_the_next_is_used_when_one_is_refused` (branch `lane/resolver-order-test`; green, and red with a `.take(1)` known-bad: "tcp connect error ... refused (os error 10061)" at `resolve.rs:275`; Windows run only) |
| same | a failing resolver is a request error, not a hang | `a_resolver_that_fails_is_a_request_error_not_a_hang` |
| `ClientBuilder::resolver` (`lib.rs:227`) | the guard still applies to what it returns | `a_client_built_to_refuse_private_addresses_refuses_a_custom_answer_that_is_private` |
| `httpant::Resolve` re-export (`src/lib.rs:12`) | nameable as `httpant::Resolve` | the README example below imports it, as a doctest of the root crate (README is `include_str!`ed at `src/lib.rs:4`) |
| README resolver paragraph and example | the example prints the private-address refusal and asserts `Error::PrivateAddress` | root-crate doctest of README.md; not read for its output text, only the `matches!` assert |
| `Error::Tls` and `Error::InvalidHeader` text | each ends with what to do | `every_error_variant_has_a_status_and_ends_with_advice` (`response.rs`; its check is that advice is present; whether the advice names the right fix is read, not tested) |
| MSRV 1.95 | README and Cargo agree | `the_readme_minimum_rust_version_is_the_cargo_one`; that 1.95 builds is the CI msrv job only |

UNTESTED rows: 0.

— lane: httpant
