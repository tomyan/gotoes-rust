Commit: d22b6c8519bffa9672c1f1f34259b2aec76c462f
Verdict: fail

Cold review of slice A8 (base 795ec5c, Go d9c89c7). `CARGO_BUILD_JOBS=4 scripts/check full` exited 0 ("full gate passed"). The deep gate was not run, as asked. The refactor commit 85d2e9f only moves `StoreErrorKind` and `StoreError` into `error/store_error.rs`. The public items in `public-items.txt` and `public-surface.txt` match the rows of section "Store and stream traits, and the clock (slice A8)" and the changed `HealthReporter`, `StoreError` and erasure rows. No `#[allow]` or `#[expect]` was added, and no limit was raised.

## Findings

### 1. Once the doubling saturates, `ErrorBackoff`'s wait stops growing below `max_backoff`, where Go's keeps growing up to it

- Rust: `crates/gotoes/src/backoff/options.rs:380-386`:

      let doublings = count.saturating_sub(1);
      let factor = 1_u32.checked_shl(doublings).unwrap_or(u32::MAX);
      self.initial_backoff.saturating_mul(factor).min(self.max_backoff)

  From the 33rd consecutive error on, the factor is fixed at `u32::MAX` (2^32 - 1). The wait therefore stops at `initial_backoff x (2^32 - 1)`, even when that is below `max_backoff`.
- Go: `internal/stream/channel.go:62-67` computes `math.Min(float64(InitialBackoff) * math.Pow(2, consecutiveErrors-1), float64(MaxBackoff))`. The float product keeps doubling, and it reaches `inf` rather than stopping, so the wait always rises to `MaxBackoff`.
- How I know: the slice's own test asserts the difference. At `crates/gotoes/src/backoff/tests.rs:390`, `options(1, u64::MAX).backoff(33)` is asserted to be `u32::MAX` ms, where Go gives 2^32 ms; at count 34 Rust stays at `u32::MAX` ms and Go gives 2^33 ms.
- A case with Go's default maximum: `BackoffOptions::default().with_initial_backoff(Duration::from_nanos(1))`.
  - Go reaches 5 s at error 34 and waits 5 s from then on.
  - Rust waits 4.294967295 s from error 33 on and never reaches 5 s.
- The setters accept every non-zero `Duration`, so this input is allowed.
- These statements are therefore untrue past 32 doublings:
  - the doc at `backoff.rs:41-42` ("doubled once for each consecutive error before it (saturating), at most `max_backoff`");
  - the doc at `options.rs:377-378` ("doubled `count - 1` times, at most `max_backoff`");
  - the row at `MAPPING.md:146` ("`min(initial_backoff x 2^(count - 1), max_backoff)`, the doubling saturating").
- Fix: saturate the product, not the factor. For example, double the `Duration` with `checked_mul(2)` until it reaches `max_backoff`, or compute in `u128` nanoseconds with the shift capped. Then correct the test at `tests.rs:390`.

### 2. `EventBatch::prepare` prepares the whole batch before a store can check any event, so a store cannot report the refusal Go reports first

- Rust: `crates/gotoes/src/batch.rs:119-137`. `prepare(self, ...)` prepares every event and returns `Result<Vec<PreparedEvent>, PrepareError>`. The fields of `EventBatch` are private, and `prepare` is the only way to reach its events, so every store has to prepare the whole batch before it can check any event.
- Go: both stores check each event as soon as it is prepared, before they prepare the next one:
  - `memorystore/append.go:52-69`: after `PrepareBatchEvent(i, ...)`, the store makes the as-written form and patches the markers. It then checks for a duplicate of a stored key (`s.eventKeys`) and of an earlier key in the batch (`written`), and returns at the first failure.
  - `postgresstore/append_statement.go:94-104`: after `prepareBatchEvent(i, ...)`, the store checks for an in-batch duplicate (`keys[event.Key]`) and returns `inBatchDuplicateError` before event i+1 is prepared.
- So Go reports the first failure of any kind, in batch order. Take a batch `[A, A' (same ID as A, other payload), B (namespace "system", aggregate type "system")]`:
  - Go's two stores return the duplicate error of position 1 (`EventAlreadyExists` or `IdempotencyConflict`).
  - A store built on `EventBatch::prepare` gets `PrepareError` at position 2 (a reserved key, kind `ReservedKey`) and never sees the duplicate.
  - The kind and the position differ. The same holds for a duplicate of a stored key in the memory store.
- The row at `MAPPING.md:144` and the doc at `batch.rs:112-114` say this method is Go's loop, "stopping at the first refusal ... as Go's loop does" and "as every store does before it stores a batch". Go's loop does not stop only at preparation refusals, so both statements claim more than the code does.
- `gotoes-postgres`'s existing `prepare_batch` (`crates/gotoes-postgres/src/append/prepared.rs:54-79`) already takes `&[PreparedEvent]` that were all prepared first, so the same difference exists there today. This slice's public API makes it binding on every store.
- A form that keeps Go's order: `prepare` returns an iterator of `Result<PreparedEvent, PrepareError>` that borrows `markers`, and prepares each event when it is pulled, so a store can check each event before it prepares the next one.
- Otherwise the founder decides on the difference, and the row and doc stop saying it is Go's behaviour.

## Checked and found as the rows and Go say

- **`ErrorBackoff`'s rules** (`backoff.rs:118-181`), against `channel.go:33-90`:
  - The count goes up before the terminal check.
  - `StreamClosed` is passed on at once and ends the stream.
  - When the count is above the limit, `RetriesExceeded` replaces the error and ends the stream.
  - An event resets the count.
  - `close_on_error` ends the stream after the error waited for is passed on.
  - The wrapped stream's end ends this one.
- **`ErrorBackoff`'s traits.** The manual `Unpin` is sound: the stream and the wait are boxed, and `get_mut` moves nothing out of a pin. `Debug` shows no `S` or `C`.
- **`BackoffOptions`.** `Default` is Go's `DefaultChannelOptions()`, and the constants are 10 ms and 5 s. Refusing a zero back-off is a difference from Go; it is recorded for the founder in `TIDY.md`, "2026-12-05, slice A8", item 4.
- **`BackoffError`'s text.** `RetriesExceeded` displays Go's `max error retries exceeded`.
- **`EraseScope::new` and `EraseScopeError`.** The order and texts match `internal/store/erase.go:8-21`: owner, namespace, aggregate type, aggregate ID; `erase ... is required`.
- **`StreamState` and `StreamPosition`**, against `internal/event/event.go:73-90`. The cited Go lines for the timestamp and the snapshot sequence (`memorystore/live_stream.go:154-158`, `postgresstore/live_stream.go:178-181`, `postgresstore/snapshot_append.go:71`, `internal/stream/slice_stream.go:31-39,73-75`) say what the rows say. The two Go findings are in `TIDY.md`.
- **The trait docs**, against `gotoes.go:61-117`. The five methods and their documentation match. Go's PostgreSQL deadline is 5 s (`postgresstore/wait_for_sequence.go:13`).
- **The clock docs.** `timeprovider` is used only by `coordination` and `workflows`, as `clock.rs` says.
- **`SnapshotError` and `BackoffError` are transparent.** `Display`, `source()`, `kind` and `existing_seq` are those of the error held, as decision 43 asks.
- **Ported test names.** `TestStreamToChannel`, `TestStreamToChannelWithError`, `TestRealProvider` and `TestEventStore_GivenThePublicInterface_...` name Go tests that exist.
- **Deadlines in the tests.** The sleeps on the system clock have deadlines, with the reason given (`clock/tests.rs:12-15`).
