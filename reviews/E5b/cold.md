Commit: 80f82137fb5923fe754b25d94b865b32620140cf
Verdict: fail

Cold review of slice E5b: `git diff origin/main...80f8213`. Requirements: `PLAN.md` decisions 67 and 68. Rows: `MAPPING.md`, "The store on its pool alone (slice E5b)" (lines 948-961), which passed rows review at cc555ae. Go reference: `gotoesdev/gotoes` at d9c89c7.

## Gate

The first run of `scripts/check full` exited 1. Its "tests" stage hit the 30 s limit at 29.25 s, with 2037 of 2397 tests run, while two other reviewers were running tests. The tests it stopped were `gotoes-server` route tests that this slice does not touch. A second run under the same load exited 0: format, structure, lints, tests (2397 passed in 28.4 s), doc tests, docs, feature forms, feature docs and dependencies all passed. Run alone, `cargo nextest run -p gotoes-postgres` passed 745 of 745 tests in 14 s.

## What was checked and holds

- **The wrappers add no behaviour of their own** (`src/postgres_store.rs`, `src/postgres_store/stream.rs`). Each public method is one of the five kinds of row 954:
  - `start`, `close`, `buffer_stats`, `add_event`, `add_event_batch`, `event_by_seq` and `wait_for_sequence` call the core's method of the same name with the same arguments. `add_event`, `add_event_batch` and `start` resolve to the core's inherent methods, which the core's own `EventStore` implementation also calls (`src/store/traits.rs:34,38`), so the result is the same.
  - `query_events` wraps the core's stream.
  - The four `with_*` steps unwrap the core and wrap it again.
  - `PostgresStoreBuilder::build` (`src/store/construct.rs:175`) wraps `Store::from_source` on the pool it built, and `new` is `builder(..).build()`.
  - `append_event_from_snapshot` wraps each stream before calling `build` (`postgres_store.rs:226`).
  - Neither `EventStore` nor `ConsistentSnapshotStore` has a provided method (`crates/gotoes/src/store.rs:65-142`), so no default method takes the place of one the core overrode.
  - `Stream`, `FusedStream` and `Unpin` are the core's. `Unpin` is automatic, because `StoreStream` is `Unpin` for every `S` and `C` (`query_stream.rs:93`).
- **Bounds** match the earlier rows, less `S`:
  - `close`, `buffer_stats` and the `with_*` steps have no bound on `C`.
  - `start`, `EventStore` and `ConsistentSnapshotStore` have `C: Clock + Clone + 'static`.
  - `Stream` and `FusedStream` have `C: Clock + 'static`.
  - `Debug` on the store holds where `C` is `Debug`.
- **Documentation:** each public method's documentation matches the core's text, less `S`.
  - The `wait_for_sequence` text changed, in the core and in the wrapper. It now says "at each 10 ms mark from the start (founder decision 61)" and "of kind `WaitTimeout`". Both are true of the code: `next_look` is at `src/store/read.rs:39-50`, and `ReadFailure::Timeout` has kind `WaitTimeout` (`src/error/read.rs:206`).
  - The cadence is Go's ticker: `wait_for_sequence.go:29-53` at d9c89c7.
- **Removed from the public surface:** `ConnectionSource`, `from_source`, `S` and the feature `deadpool` (`public-surface.txt`, `public-items.txt`, `Cargo.toml`). Nothing outside the approved rows was added. No source, crate-level documentation or Cargo file still names them as public.
- **Decision 68:** row 7 (`MAPPING.md:904`) now says "Dropping the last handle on the store closes it as `close` does, without waiting for the tasks to end (founder decision 68)", with no "provisional". `PostgresStore` holds the core by value, so dropping it drops the core's `CloseOnDrop` as before.
- **The `TestSharedReader_WhenItFails_*` record** (`MAPPING.md:936-937`) is correct against Go. `shared_reader_failure_test.go` has six tests (lines 39, 74, 140, 157, 175 and 201):
  - two are ported on the row before;
  - the connection half of `WhenItFails` is ported in `live_tests/failure_tests.rs:89-90`;
  - "the other three" are the remaining three.
- **`TIDY.md`:** E2c item 3, E5 items 1 and 12, and the new "2026-12-07, slice E5b" item 1 are true of the tree.
- **`#[expect]`:** no attribute was added or changed.
- **Commit messages:** both commits record the Go commit d9c89c7.
- **The new tests** (`database_tests/public_store_tests.rs`) end within their 2 s deadline. With `LeapingClock`, the wait's deadline passes after one look (`read.rs:238-259`).

## Findings

1. **The public `QueryStream`'s `Debug` writes the crate-private name `StoreStream`.**
   - `src/postgres_store/stream.rs:69-72` passes `Debug` through to the core. The core now writes `formatter.debug_struct("StoreStream")` (`src/query_stream.rs:214`; it was `"QueryStream"` at `origin/main`). So `format!("{stream:?}")` on a public `gotoes_postgres::QueryStream` now gives `StoreStream { state: "reading" }`, where before this slice it gave `QueryStream { state: "reading" }`.
   - The unit tests were edited to expect the new text (`src/query_stream/tests.rs:64,83,97,105`), and no test reads the public type's `Debug`.
   - This changes a public type's output, which the slice says it does not do ("adding no behaviour of their own", `MAPPING.md:950`). It also names a type an application cannot name, which goes against Rust's `Debug` convention (API guideline C-DEBUG), and against `gotoes_memorystore::QueryStream`, which writes `QueryStream {..}` (`crates/gotoes-memorystore/src/stream.rs:116`).
   - Row 956's "written as the core writes it" holds only literally: the core's name was chosen in this build.
   - Fix: have the core keep writing `"QueryStream"`, or have the wrapper write its own name. Then add a test of the public type's `Debug`.

No other finding. Not findings, and already recorded:
- the gate's feature stages now check nothing more (`TIDY.md`, "2026-12-07, slice E5b", item 1);
- the public `with_buffer_bytes` is no longer `const` (row 954 does not say `const`);
- the record under decision 67 in `PLAN.md` is the lead's.
