Commit: 2d129cae2603c9f87cd0ae01772fd7b0dbe49f57
Verdict: pass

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
