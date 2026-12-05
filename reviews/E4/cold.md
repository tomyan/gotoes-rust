Commit: 38e23a13b6387bde5712df5ce1b44bfde10e7570
Verdict: pass

Confirm pass of the cold review of slice E4 (`gotoes-postgres`: the persisted watermark, and founder decision 36), of `38e23a13b6387bde5712df5ce1b44bfde10e7570`. Base: origin/main at `9dfc22e` (`git diff 9dfc22e 38e23a1`). Go reference: `/home/user/gotoes` at `d9c89c7`.

The first round was of `b8c26fa59b8e4c80df95e7ec6d1050aef49e9671`: verdict fail, with 1 finding and 4 notes. Its report is the previous version of this file (committed in `f64b885`).

## What changed since b8c26fa

- **`4e53f89`, `slice(E4)`:**
  - rewords `MAPPING.md` rows 602 and 607;
  - adds a check in `refusal_tests.rs`;
  - names slice E7 in a deferred test row;
  - rewraps the doc comment in `erasure/expired.rs`;
  - gives `deadpool_postgres::Pool` in `connection_source.rs` a docs.rs link. The link is pinned to 0.14.2, the version in `Cargo.lock`.
- **`ed23381`:** merges main `9dfc22e`. Its library changes are in `gotoes-authorise` and `gotoes-protocol`, outside this slice. It also adds the gate's "feature forms" stage.
- **`9c6910b`:** the adversary's report, under `reviews/` only.
- **`38e23a1`, `test:`:** changes four test files of this crate and nothing else.

`git diff --stat b8c26fa 38e23a1 -- crates/ ':!*tests*'` shows the slice's library code unchanged, apart from the two doc comments above. So the "Checked, no finding" list of the first round still holds:
- `persisted_watermark.rs`, `persisted_watermark/error.rs`, `store/watermark.rs`, `checkpoint.rs`, `gap_marker.rs`, `system.rs`, `pq_text.rs`, `append/failure.rs` and `store.rs` are as reviewed.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at `38e23a1` exits 0 ("full gate passed"):
- the tests stage ran 1309 tests, with PostgreSQL set up: 1309 passed, 0 skipped;
- the new "feature forms" stage passes.

## First-round finding

1. **`Error::source` against rows 602 and 607: resolved.**
   - Row 602 now says `source` is the held error, except for `Malformed`, whose `source` is that error's own (the decoder's error, or none). `error.rs:54` does that, returning `malformed.source()`.
   - Row 607 now says `source` is the held error, except for `Load` and `Encode`, whose `source` is that error's own, none for `Encode`; and for `Insert`, the driver's error. `error.rs:156-157` does that: `EncodeError` has no source (`system.rs`), so `Encode` gives `None`.
   - Both rows now describe the code.
   - `38e23a1` adds tests of these sources. `load_tests.rs` expects the decoder's error from a malformed load, and `cadence_tests.rs` downcasts the source of a failed load.

## First-round notes

1. `store/watermark.rs:236`, the `created` time with no UTC form sent with its own offset: unchanged. Still a note; it gives the same instant, and only a test clock can reach it.
2. `cadence_tests.rs`, the "highest stored checkpoint never moves down" check that cannot fail: unchanged. Still a note.
3. `refusal_tests.rs`, the login role created and never dropped: unchanged. Still a note.
4. `erasure/expired.rs:36-37`: partly addressed. The new sentence now ends its own line. The next line, `A batch_size below 1 is refused ... The statement of Go's EraseExpiredEvents, which reads the`, is still longer than the lines around it. It is the same doc text otherwise, and style only.

## New code since the first round

- The tests in `38e23a1` are reviewed for the rules only.
- Each new test names the Go code it checks in a comment. They are on the Go functions (`recordWatermarkIfDue`, `observePersistedWatermark`, `loadAndCache` and others), not Go tests, since the adversary added them.
- They add no wait without a deadline: no new `sleep` or polling loop. They move the test clocks.
- The commit changes no library code, as a `test:` commit must not (decision 47).
- The `connection_source.rs` link changes only the rustdoc target; the text around it still says what the code does.

No finding remains that changes behaviour, public API or the truth of a statement.
