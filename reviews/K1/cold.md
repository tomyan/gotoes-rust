Commit: 756a02ac85cb414495894ba810513bfbe61b61a1
Verdict: pass

Confirm pass of the cold review of slice K1, the `gotoes-client` crate, on `756a02a`. That commit merges main `3718020`, which brings slice E4 in `gotoes-postgres` and a factory commit. The previous pass, on `543ed34`, passed with no findings. Reference: `PROTOCOL.md` at gotoes-meta `fa21491`; Go `d9c89c7`.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` in the checkout at `756a02a`: exit 0. 1445 tests passed in 13.7 s; doc tests, docs, feature forms, the new feature docs stage and dependencies passed.

## The merge

`git diff 543ed34 756a02a` changes nothing in `crates/gotoes-client`, `crates/gotoes`, `crates/gotoes-protocol`, `Cargo.toml` or `Cargo.lock`. No line it changes in `MAPPING.md` names `gotoes-client` or K1.

Outside `reviews/` it changes:

- **`crates/gotoes-postgres`.** Slice E4, the persisted watermark. Its `Cargo.toml` gains `tokio` with the `sync` feature, a workspace dependency already in the lock file. The client does not depend on `gotoes-postgres`.
- **`scripts/check`.** A new full-gate stage, "feature docs": `cargo doc -p gotoes-postgres --no-default-features --no-deps` with `RUSTDOCFLAGS="-D warnings"`, under a 120 s timeout. It adds a check and relaxes none. `FACTORY.md` changes one line to match.
- **`MAPPING.md`.** E4's rows.
- **`TIDY.md`.** Two hunks, at lines 464 and 473, both above the "2026-12-05, slice K1" section (line 492), which is unchanged.

## Earlier findings

All still fixed at `756a02a`; the client's code is unchanged since `543ed34`.

- **The first round, on `4099a5f`:**
  1. **`EncodeError`'s conversion.** It has no public `From<serde_json::Error>`.
  2. **The password in `BaseUrlError`'s text.** User information is written `<user information>`.
  3. **`append_batch`'s argument.** It takes `&BatchRequest`.
  4. **`Client::new`'s `# Errors`.** It names all four rules.
- **The pass on `13d347d`:**
  1. **`existing_seq` on the client's errors.** `Refusal::existing_seq` gives the stored sequence for `event_already_exists` and `idempotency_conflict`, and `None` otherwise. `Error` passes it through to the error it holds.

## New findings

None.
