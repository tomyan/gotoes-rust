Commit: 912c5d91a6bf63e80f7ae2f558f803b1fd7d9bb1
Verdict: fail

# Cold review, slice TK1

Reviewed `git diff c4c2ae5 912c5d9` (base 760c806 plus the factory commit
c4c2ae5 already on main). Go reference: `/home/user/gotoes` at d9c89c7,
`timeprovider/` and `internal/testutil/`. Kit paths below are under
`crates/gotoes-testkit/src/`.

`scripts/check full` (CARGO_BUILD_JOBS=4) at 912c5d9: exit 0, "full gate
passed".

## The four points of `reviews/TK1/rows.md`

1. The `TIDY.md` entry "2026-12-05, slice TK1" exists. Items 1, 2 and 3 put
   the builder contradiction, the unseeded markers and the stand-in deferral
   to the founder. Resolved.
2. `with_start_instant` on a clone: `clock.rs:87-92` says that the start
   instant belongs to the handle and to clones made from it later, and that
   clones made earlier keep their own. Resolved.
3. `rt-multi-thread`: `Cargo.toml` asks for `rt` and `time` only, and
   `TIDY.md` item 5 says so. The `MAPPING.md` row was not updated (finding 7).
4. A single-thread runtime is refused by an `assert!` that names the reason,
   inside the named racing case (`contract/start_position.rs:130-134`).
   `tests/memory_store.rs:86-90` checks it with `should_panic`. It is not a
   skip. Resolved.

The first fidelity review's finding (time erasure matched the sequence as a
substring) is resolved: `contract/appends.rs:66-72` matches a whole number.

## Findings

### 1. The sequence-reference cases compare stored JSON as text; Go compares values (behaviour)

- `contract/seq_ref.rs:127-131` (`shown`) and `:147-148` (`embedded`) require
  the stored data to be the exact text `{"ref":{"batch_index":N}}` and
  `{"batch_index":N,"note":"second"}`.
- `contract/seq_ref_random.rs:47` and `:127-128` read `floats` as a
  `RawValue` and require its text to equal `serde_json::to_string` of the
  written floats.
- Go compares decoded values: `require.Equal(t, want(seqs[0]), stored.Data)`
  (`seq_ref_encoding_contract.go:149`) and
  `require.Equal(t, want.Floats, got.Floats, ...)` (`seq_ref_random.go:95`).
- Both PostgreSQL stores keep `data` as `jsonb` (Go
  `postgresstore/schema.sql:20`; Rust
  `crates/gotoes-postgres/src/schema/tests.rs:22`, and the append statement
  casts to `::jsonb`). `jsonb` prints `{"ref": {"batch_index": 5}}`, with
  spaces, and prints numbers in its own form. So three cases that Go's
  PostgreSQL store passes will fail in phase E step 9, on formatting alone.
- Fix: compare `serde_json::Value`s for the shown and embedded cases, and
  `f64`s for the floats (Go's comparison), or record the stricter check as a
  decision for the founder.

### 2. The snapshot-append case's 2 s bound holds only if the store's append yields (behaviour; a wait without a deadline)

- `contract/appends.rs:203-213` awaits `store.add_event` under
  `tokio::time::timeout`, inline, inside the builder's future.
- Go starts the append on its own goroutine (`callWithin`,
  `snapshot_append_contract.go:124-127`, `:145-156`). The bound then holds
  however the append waits.
- In Rust, suppose a store's `add_event` blocks its thread on a synchronous
  lock that the snapshot append holds. That is the very fault the case
  exists to catch. The timeout is then never polled, and the case hangs
  with no deadline.
- Fix: spawn the append, as the racing case spawns its writer, and await the
  `JoinHandle` under the bound.

### 3. The lifecycle case gives the second read after a close 1 s; Go gives 5 s (behaviour decided by the port)

- `contract/lifecycle_close.rs:249-253` reads the second refusal within
  `WAKE` (1 s).
- Go's "Given a live stream blocked in Next, when the store is closed ..."
  bounds only the blocked read by `closeWakeBound`. It reads the next one
  with `requireEndedWithin`, which allows `deliveryDeadline`, 5 s
  (`store_lifecycle_cases.go:66-67`, `:161-166`).
- So a store that Go's contract passes can fail here.
- The `MAPPING.md` Deadlines paragraph gives 1 s only "for a read that a
  store's close must wake". The second read is not a woken read.

### 4. The lifecycle suite runs seven live selectors; its row says Go's six (public row and statement)

- `contract/lifecycle.rs:45-56` adds `Start::Interval(1 h)` to Go's six
  (`store_lifecycle_contract.go:46-57`). So the refusal cases run 14 times,
  where Go runs them 12 times.
- The `MAPPING.md` row `testutil.RunStoreLifecycleContract` says "with Go's
  six live selectors".
- Either the row or the code is wrong. Adding a selector Go does not check
  is a decision for the row, not one for the code to make silently.

### 5. The racing case drops Go's start handshake and the writer's error (behaviour; failure swallowed)

- `contract/start_race.rs:270-274` spawns the writer and opens the stream
  straight away. Go waits on `writerStarted` before it opens the stream
  (`start_position_contract.go:103-110`).
- Without that wait, on a busy runtime the writer often has not started
  when the stream opens. The race then mostly does not happen.
- The writer's result is reduced to `is_ok()`, and a panic in the task to
  `unwrap_or(false)`. A failure therefore reads "the racing append failed",
  with no error.
- Go's `require.NoError(t, <-writerDone)` (line 113) prints the error.

### 6. "A started store delivers" checks the sequence only; Go checks ID and sequence (behaviour, weaker)

- `contract/lifecycle.rs:129-141` (`append_and_read` / `next_at`) compares
  `metadata.seq` only.
- Go's case uses `requireNext(t, stream, "first", first)`
  (`store_lifecycle_cases.go:30-38`), which also requires the ID
  (`stream_ordering_contract.go:117-125`).
- So a store that delivers the right sequence with the wrong metadata passes
  here and fails Go.

### 7. The "new dependencies" row differs from `Cargo.toml` (public row)

- `MAPPING.md`, area T, "new dependencies" says: normal `tokio` with `time`,
  `rt` and `rt-multi-thread`; development `tokio` with `macros`.
- `crates/gotoes-testkit/Cargo.toml` has normal `tokio` with `rt` and
  `time`, and development `tokio` with `macros`, `rt-multi-thread`, `sync`
  and `time`.
- The code is what `TIDY.md` item 5 says and what the rows review asked
  for. The approved row still says otherwise and must be corrected.

### 8. `HAS_BUFFER` plus `buffered` is a flag that gates a method (idiom; input accepted without being recognised)

- `factory.rs:318-337`.
- Suppose a factory overrides `buffered` but leaves `HAS_BUFFER` at its
  default, `false`. The suites never call `buffered`, and
  `since_at_the_boundary` takes the middle of the appended sequences, not
  the buffer's edge (`contract/behind.rs:238-241`). The suite still passes,
  but no longer tests the buffer boundary, and nothing reports that.
- Both members have defaults, so the two can disagree without any error.
- A store without a buffer and one with a buffer could instead be told
  apart by the type: a sub-trait `BufferedFactory: StoreFactory`, as
  `LifecycleFactory` already is, or a single method returning an enum. Then
  the two-member mismatch could not be written.
- The row is approved, but item 4 asks for this to be reported.

### 9. `ManualClock::set` keeps Go's name for a method that only moves forward (idiom; name)

- `clock.rs:123-131`: a `time` at or before the clock's time is ignored
  silently.
- `set` says the clock takes the time it is given.
- The method is `advance` to an absolute time. `advance_to` says what it
  does and needs no doc note to explain why an earlier time does nothing.

### 10. A long sleep makes the clock panic (behaviour)

- `clock.rs:193`: `shared.elapsed + duration` panics on overflow. So, once
  the clock has been moved at all, `sleep(Duration::MAX)` panics inside the
  clock.
- `gotoes`'s back-off can ask for `Duration::MAX`
  (`crates/gotoes/src/backoff/tests.rs:100-122`).
- Go's `Mock.After` and `NewTimer` (`timeprovider/provider.go`) do not
  panic on a long duration.
- A saturating add, a sleep that never ends, would keep such a test
  running, not failing inside the kit.

### 11. `buffered` is awaited without a deadline (a wait without a deadline)

- `contract/behind.rs:106` (`fallen_behind`) and `:242` (`boundary`) await
  `factory.buffered(store)` with no timeout.
- `buffered_to` (`:87-98`) and `caught_up` (`support.rs:192-198`) are
  bounded. Go's `Buffered` is a synchronous call.
- CLAUDE.md: every wait has a deadline.

## Checked with no finding

- The `ManualClock` and `ManualSleep` behaviour against `timeprovider.Mock`
  (Advance fires every due sleep; Set never goes back; a sleep of zero never
  pends; drop is Stop).
- The ports of `TestVirtualProvider`, the pending-timers table and the
  concurrency test.
- The start-position, latest-schema-type, time-erasure, reserved-key,
  behind-consumer and stream-ordering cases case by case against Go.
- The case names.
- The memory store's factories in both runners.
- The moved `gotoes` clock and back-off tests: same names and assertions,
  `requested` renamed to `requested_sleeps`.
- The four `gotoes-memorystore` tests restored in 387d85a ("store closed",
  "stream closed", the subscriber list, and the "closed store cannot be
  started" text).
- `public-items.txt` against the area T rows.
- The one `#[expect]` (crate-level `expect_used` and `panic`; the reason
  holds for test support) and the `cast_precision_loss` expect in
  `seq_ref_random.rs:110-113` (Go's float64 conversion).
