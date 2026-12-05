Commit: 199ef833921799b8921c8cb32d7cb1b2caa6c0f2
Verdict: pass

Confirm pass of the cold review of slice K1, the `gotoes-client` crate, on `199ef83`. That commit merges main's `9dfc22e`, a factory commit, into the branch.

Earlier rounds:

- `4099a5f`: fail, four findings.
- `3358f31`: pass, all four fixed by `a79809e`.
- `af9a761`: pass, after the tidy-T6 merge, whose `gotoes-protocol` changes only move code and do not change what the client reads.

Reference: `PROTOCOL.md` at gotoes-meta `fa21491`; Go `d9c89c7` (`internal/eventclient`) for the client's behaviour only.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` in the checkout, at `199ef83`: exit 0. Every stage passed, the new "feature forms" stage among them. The test run took 15.6 s, for 1330 tests.

On the earlier pass, the run on `af9a761` was stopped at the 30 s test limit with 26 to 29 s runs. This run was well under the limit. The margin depends on the load on the machine, and that is for the factory, not a K1 finding.

## The merge

`git diff af9a761 199ef83` changes three files and nothing in `crates/` or `MAPPING.md`:

- **`scripts/check`.** A new stage, "feature forms", in the full gate after "docs". It runs `cargo clippy -p gotoes-postgres --no-default-features --lib --quiet -- -D warnings` under a 120 s timeout. It adds a check and relaxes none.
- **`FACTORY.md`.** The row of `scripts/check full` names the new stage, and a paragraph says why it exists and that the documentation of gotoes-postgres in that form is not built yet.
- **`TIDY.md`.** Entry 13 of the factoring review of `7c6238d` records that the factory part is done, and leaves the doc build to the next slice that changes `gotoes-postgres`.

None of the three affects `gotoes-client`, its dependencies, or its rows.

## Earlier findings

All four are still fixed at `199ef83`, since no crate changed after `af9a761`:

1. **`EncodeError`'s conversion.** It has no public `From<serde_json::Error>`; a crate-private `EncodeError::new` replaces it (`encode_error.rs`).
2. **The password in `BaseUrlError`'s text.** User information is written `<user information>`, whatever the reason the URL was refused, and `Debug` shows the same stored text (`base_url.rs`). Its row says so.
3. **`append_batch`'s argument.** It takes `&BatchRequest`, with no `#[expect]`, and its row matches.
4. **`Client::new`'s `# Errors`.** It names all four rules (`client.rs`).

`TIDY.md`'s K1 item 10 records the test adversary's two survivors as tests to add. The code is correct on both points: `rsplit_once('@')` in `base_url.rs`, and `!=` on the sequence in `read.rs`.

## New findings

None.
