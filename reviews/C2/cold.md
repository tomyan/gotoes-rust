Commit: 28a47c93d5f831a60329e5bc5a4cc6c22ae02550
Verdict: pass

Re-stamp on 28a47c9. That commit merges origin/main at 2b013f6 into slice-C2; its first parent is 9a70292, which is 2d129ca plus one commit that changes only `reviews/C2/`.
- **The change.** `git diff 9a70292 28a47c9` is one added line of `PLAN.md`, founder decision 48. `git diff 2d129ca 28a47c9 -- . ':!reviews'` is that line only. No file of the crate, `MAPPING.md` or `TIDY.md` changed.
- **The gate.** `CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` at 28a47c9 exited 0 ("full gate passed").
- **Decision 48.** It accepts slice A8's store and stream traits. It contradicts no statement of slice C2; it confirms the ones that rely on A8:
  - The shape note in `MAPPING.md` Area C, section "Write scope, origin, read scope and filter/map (slice C2)", says the resolvers have "async methods, as the store traits of slice A8 are": `Send` futures, `Send + Sync` traits, not used as `dyn`, the client generic over them. Decision 48 describes the store traits the same way.
  - The client row (`MAPPING.md:144`) says the client is built "on the store traits of slice A8", and `TIDY.md` item 3 says the same. Those traits are now accepted.
  - The stream adapter in `TIDY.md` item 3 ends with `None` and clears `StreamState::queued`. Decision 48 says a query's stream is a `futures_core::Stream` of `Result<StreamEvent, Error>`, ended by `None`. `StreamState::queued` is a field in A8's row of `MAPPING.md`, which decision 48 accepts.

  No C2 statement needs to change.

The confirm pass on the merge 2d129ca follows, unchanged.

Confirm pass of the cold review of slice C2, on the merge commit 2d129ca. That commit merges origin/main at 31008eb (slice E2b) into slice-C2. Its parents are 3c43d33 and 31008eb, and 3c43d33 is b71e9fb plus one commit that changes only `reviews/C2/` (`git diff --stat b71e9fb 3c43d33`). Go reference: gotoesdev/gotoes d9c89c7.

Earlier passes:
- 2c14824: pass;
- 5c3fc20: fail, finding F1;
- b71e9fb: pass.

## The merge changes nothing of slice C2

- **The crate.** `git diff b71e9fb 2d129ca -- crates/gotoes-authorise` is empty.
- **Only C2's work over main.** I compared `git diff 8fa936d b71e9fb` with `git diff 31008eb 2d129ca`, outside `reviews/` and leaving out the `index` lines. They are the same:
  - in the crates;
  - in the changed lines of `MAPPING.md`, `TIDY.md` and `Cargo.lock`.

  `git diff --numstat 31008eb 2d129ca` gives `Cargo.lock` +1, `MAPPING.md` +31 -1 and `TIDY.md` +13 -0, the same as C2 against its own base.
- **The `TIDY.md` conflict lost nothing.**
  - E2b's text is kept whole: the first lines of `TIDY.md` at 2d129ca, up to the length of the file at 31008eb, are identical to `TIDY.md` at 31008eb. That includes the section "2026-12-05, slice E2b" (`:379`).
  - C2's section follows it (`:394`). From its heading to the end of the file, it is identical to the section at b71e9fb, so F1's fix (`filter_map.go:67-69`) is kept.
- **What E2b changed that this crate uses.** E2b changed `gotoes` only in `prepare` (a new `prepare/context.rs`, decision 46) and in its public-surface lists. It did not touch `event.rs` (`Event`, `EventMetadata`, `Origin`, `ErasureConfig`) or `prepare/params.rs` (`EventParams`), the items slice C2 uses. So the behaviour reviewed earlier is unchanged.

## Gate

`CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` at 2d129ca exited 0 ("full gate passed").

## Findings of the earlier passes

- **F1 (5c3fc20; `TIDY.md` cited `filter_map.go:65-67` for the `continue` of `filterMapStream.Next`): resolved at b71e9fb, and kept by the merge.** `TIDY.md:403` at 2d129ca cites `filter_map.go:67-69`.
- **Note (2c14824; unused `Infallible` import in the first example of `EventFilterMap`): resolved at 5c3fc20,** and unchanged since.
- **Note (2c14824; the documentation of `WriteIntent.schema_type`): unchanged.** It was a note, not a finding, and is left to the client slice.

No new finding.
