Commit: b8c26fa59b8e4c80df95e7ec6d1050aef49e9671
Verdict: fail

Cold review of slice E4 (`gotoes-postgres`: the persisted watermark, and founder decision 36), of `git diff ea462d8 b8c26fa`. Go reference: `/home/user/gotoes` at `d9c89c7`: `postgresstore/persisted_watermark.go`, `watermark_checkpoint.go`, `sequence_taken.go`, `scan_owned.go` (`queryFirstRow`) and `checkpoint_due_test.go`. Rows: `MAPPING.md` section "Persisted watermark (slice E4)" and the changed rows of slices P4 and P8. The rows review is `reviews/E4/rows.md`.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at `b8c26fa`, run on a clean checkout, exits 0 ("full gate passed"). The nextest run includes the PostgreSQL setup script, with 1301 tests run, 1301 passed and 0 skipped, so the database tests of this slice ran.

## Findings

1. **`Error::source` does not do what rows 602 and 607 say.**
   - `MAPPING.md:602` (`WatermarkLoadError`) says "`source` is the held error".
   - `MAPPING.md:607` (`CheckpointError`) says "`source` is the held error; for `Insert`, the driver's error".
   - The code does not return the held error for these variants:
     - `crates/gotoes-postgres/src/persisted_watermark/error.rs:54` (`WatermarkLoadError::Malformed`) returns `malformed.source()`, the cause inside the `MalformedCheckpointError`, not the `MalformedCheckpointError` it holds.
     - `error.rs:156` (`CheckpointError::Load`) returns `load.source()`. For a failed query that is the driver's error, not the `WatermarkLoadError`.
     - `error.rs:157` (`CheckpointError::Encode`) returns `encode.source()`. `EncodeError` implements `Error` with no `source` (`system.rs`, `impl std::error::Error for EncodeError {}`), so it returns `None`, not the `EncodeError`.
   - The tests rely on this forwarding: `database_tests/watermark_tests/load_tests.rs:165` expects the source of a malformed load to be "the decoder's error". The code comment at `error.rs:154-155` gives the reason: `Display` writes these errors in full.
   - Forwarding is a reasonable choice, and it matches Go, where these errors are returned unwrapped, so `errors.Unwrap` reaches their own cause. But the approved rows state something else.
   - Fix: change either the rows or the code so the two agree. For example, the rows could say: "for `Malformed`, `Load` and `Encode`, which `Display` writes as they are, `source` is that error's own source".

No other finding. The points below were checked and found to agree with Go or with the rows.

## Checked, no finding

- **The cache** (`persisted_watermark.rs:102-124`) against `persistedWatermarkValue` and `loadAndCache` (`persisted_watermark.go:25-46,74-86`):
  - A value loaded less than 1 s ago is used as it stands. An unset load time is never fresh, as Go's zero `loadedAt` is not.
  - One caller loads at a time. A waiter checks again once it has the lock, so it loads when the earlier load failed or was dropped.
  - After a load, the value is raised and the load time set.
- **`reload_persisted_watermark`** (`store/watermark.rs:52-60`) against `:50-59`: no wait for a load in progress, no load time set, and the higher value returned.
- **`raise`** (`:168-173`) against `raiseLocked` (`:65-70`).
- **`checkpoint_due`** (`:136-149`) against `watermark_checkpoint.go:143-153`. The sums wrap as Go's do, and the six cases of `TestCheckpointDue` and its two other tests are ported with Go's values.
- **`record_watermark_if_due`** (`store/watermark.rs:107-139`) against `:88-116`. Go's order is kept:
  - the value through the cache;
  - whether a checkpoint is due;
  - the reload only when it is due by time, and Go's return condition after it;
  - the insert;
  - the cache raised to `proven`.
  The health report is left to slice E6, as the row says.
- **`observe_persisted_watermark`** against `:126-133`.
- **`record_watermark`** against `:159-182`:
  - The payload is encoded once, from the first time read, before a connection is taken.
  - Each attempt reads the time again for `created`.
  - The statement is Go's, byte for byte (`checkpoint.rs`, `insert_statement`).
  - A unique violation is classified only on SQLSTATE 23505, through the shared `sequence_taken`, which is Go's `sequenceTaken` (`sequence_taken.go:46-62`) with the code check moved to the caller.
  - When classifying fails, `errors.Join` is written as a line break followed by `read primary key name of <table>: <cause>` (`sequence_taken.go:78`).
  - The text after 5 lost sequences is Go's.
- **The load** (`store/watermark.rs:72-98`) against `persisted_watermark.go:93-123`:
  - The query is Go's, byte for byte, with `$1` declared `text`.
  - No row means no watermark.
  - The text of a failed query is `load the persisted watermark: <cause>`.
  - A malformed checkpoint is returned unwrapped.
- **Decision 36:**
  - `watermark_of_checkpoint` compares the id with Go's `%020d` id of the claimed `int64` before anything else, so a mismatch keeps Go's text. It then reads 0 as `None` and refuses a claim below 0 with the text stated in the row.
  - `erase_expired_statement` and `erasure_overdue_statement` bind `None` as 0, as Go binds its 0.
  - `checkpoint_id`, `checkpoint_data`, `new_gap_marker_row`, `no_wait_fill_message`, `EncodeError` and `GapMarker::missing_sequence` take `Seq`. `GapFilledCheckpoint::checkpoint_seq` stays `i64`, for the reason its row gives.
  - The golden counts asserted in the tests match the rows: 72 of 110 markers and 24 of 38 checkpoints are kept; the loads are 41 read, 9 read as none and 2 refused; 12 of 57 and 2 of 40 erasure cases go.
- **The time argument:** it comes in as the store's append takes it today, a function the caller passes, here returning `reader_problem::Timestamp`. The cadence uses the monotonic reading and the rows use the wall-clock reading. `TIDY.md` item 1 records the seam for slice A8's clock.
- **Public surface:** the slice adds no public item. Everything in `public-surface.txt`'s new lines is `pub(crate)` (decision 19 does not apply). The signatures match the rows.
- **`#[expect(dead_code)]`:** each reason holds. Nothing outside the tests calls `persisted_watermark`, `store::watermark`, `StoreParts::watermark` or `PqText` until slices E3 and E5, and the gate would report an expectation that was not met.
- **Waits:** the store's waits have no deadline of their own. This is stated in rows 561 and 571 and sent to the founder in `TIDY.md` item 2, which the rows review accepted. Every wait in the tests has a deadline (`WAIT`, the pool's `wait_timeout`, `tokio::time::timeout`).

## Notes (do not change the verdict)

1. `store/watermark.rs:236`: when the wall-clock reading has no UTC form, `created` is sent with the reading's own offset (`unwrap_or(wall)`). That is the same instant, so the server stores the same `timestamptz`. Go's `time.Now().UTC()` cannot fail, so Go has no such case, and the row does not mention it. A real clock cannot reach this; only a test clock near the end of year 9999 can.
2. `database_tests/watermark_tests/cadence_tests.rs:178-181`: the check that the highest stored checkpoint "never moves down" cannot fail, because rows are only ever inserted, so the maximum read over time cannot fall. The check that each store's cache never moves down is the meaningful one. Go's test (`watermark_persistence_test.go`) makes the same claim through its reads.
3. `database_tests/watermark_tests/refusal_tests.rs:114-127`: each run creates a login role and never drops it, so roles build up in the test cluster over runs.
4. `erasure/expired.rs:36-37`: the doc comment's new sentence leaves one line far longer than the lines around it.
