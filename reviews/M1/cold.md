Commit: 4ebe992fee8211424c26768f18d5f6899ce165d5
Verdict: pass

This is the confirm pass of the cold review of slice M1, on 4ebe992. The pass at 7c0c599f9cb793c3e7ff72386df5b0e9538da52d had no findings, and its verdict was pass. This pass checks `git diff 7c0c599 4ebe992`. That diff changes `crates/gotoes-memorystore/src/store.rs`, `append/tests.rs` and `reviews/M1`.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

## Changes

- **`store.rs`.** `with_marker_source` (`store.rs:95-100`) now builds `Self { markers, ..Self::default() }`, and `Default` (`store.rs:122-131`) is unchanged from 7c0c599.
  - **What each constructor builds.** `new` passes `Arc::new(random_seq_ref_marker)` to `with_marker_source`, so `new()` and `default()` build the same value: an empty state and the random marker source. The `MAPPING.md` row's "`impl Default` (the same store as `new`)" still holds.
  - **The fixed source in tests.** A store built through `with_marker_source` keeps the source it is given, because the source given overrides the default's. The default's own `Arc` is dropped unused.
  - **No call cycle.** `Default` calls no other constructor, so there is no cycle, under any mutant of `new` or `with_marker_source` either.
  - **The doc comment.** "`new` and its private constructor start from it, and it calls neither" is what the code does.
- **`append/tests.rs:337-375`.** Two default stores are separate:
  - references in a batch on one resolve to that batch's sequences;
  - the other store is empty and starts at sequence 1.

  The expected text `"accepts":{"batch_index":N}` is the encoding the earlier batch test reads back (`batch_tests.rs`). The test adds coverage and loosens nothing.

No findings.
