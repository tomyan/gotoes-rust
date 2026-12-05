Commit: 7c0c599f9cb793c3e7ff72386df5b0e9538da52d
Verdict: pass

This is the confirm pass of the cold review of slice M1, on 7c0c599. The pass at 352e30c04e0d21066bae8c9ab7d5f6067c89e23b had no findings, and its verdict was pass. This pass checks `git diff 352e30c 7c0c599`. That diff changes `crates/gotoes-memorystore/src/store.rs`, `query/start_tests.rs`, `TIDY.md` and `reviews/M1`.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed"). The suite stays within the gate's time limit with the two longer waits.

## Changes

- **`store.rs:122-132`.** `impl Default for MemoryStore` now builds `Self { state: Arc::default(), markers: Arc::new(random_seq_ref_marker) }` itself.
  - **Same value as `new`.** `new` is `with_marker_source(Arc::new(random_seq_ref_marker))`, which builds exactly that value (`store.rs:89-101`). So the `MAPPING.md` row's "`impl Default` (the same store as `new`)" is still true, and behaviour is unchanged.
  - **The recursion is gone.** Neither `new` nor `with_marker_source` calls `default`, so the mutant that replaces `with_marker_source` with `Default::default()` no longer recurses without end.
  - **The doc comment.** It says what the code does.
- **The interval tests** (`query/start_tests.rs:16-25, 155-164, 268-279`). The window is now 1 s (`INTERVAL_WINDOW`) and the wait 1.5 s (`INTERVAL_WAIT`), up from Go's 100 ms and 150 ms. The ratio is Go's, so the wait still puts the first event outside the window. What each test asserts is unchanged.
  - The comments say the values differ from Go's, and why: the store reads its own clock.
  - This answers the note of the earlier passes. It is a test-only change, and it adds no test knob to library code.
- **`TIDY.md` "2026-12-05, slice M1" item 10.** It records what remains: the tests still depend on the machine's speed until the store takes slice A8's clock. This is true, and it names its owner.

No findings. The earlier note on the interval tests is answered.
