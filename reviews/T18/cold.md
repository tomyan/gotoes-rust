Commit: e4e955110522318bebe57fd283fa3bd3b31c4d92
Verdict: fail

Cold review of slice T18, `47f3c5b..e4e9551` (19 commits), against Go `d9c89c7`.

Gate: `scripts/check full` at e4e9551 exited 0 (format, structure, lints, tests, doc tests, docs, dependencies).

The code does what Go does. I found no behaviour that differs from Go and no public item that changed. The three findings are statements that are no longer true. Two are in `MAPPING.md`, about the listener that this slice moved onto the store's clock. One is in a new doc comment.

## Findings

1. **`MAPPING.md:913` still says the listener's attempt deadline is on Tokio's timer.** The listener's row says "the whole attempt (TCP connect, handshake and `LISTEN` reply) by 20 s with `tokio::time::timeout`". Since 7bf8bb3, `crates/gotoes-postgres/src/listener.rs:211-217` uses a `biased` `tokio::select!` against `target.clock.sleep(ATTEMPT_DEADLINE)`, which waits on the store's clock. The row also says the reconnect waits come 10 s after the previous connect, doubling to a minute. It does not say that these waits are now on the store's clock (`listener/keep.rs:33-40`, `:56`). A store on a `ManualClock` now waits on that clock, and the row does not say so. The slice records this only in `TIDY.md` ("2026-12-10, slice T18" item 1); it did not update the row. This is the slice's one behaviour change, so the record of the item should describe it.

2. **`MAPPING.md:941` says `listener_deadline_live_test.go` is not ported.** The row says the file "waits on the listener's 10 s deadline on wall time, longer than nextest gives a test, and is not ported (`TIDY.md` "2026-12-09, slice E8" item 4)". Slice T18 ports it as `crates/gotoes-postgres/src/database_tests/live_tests/listener_deadline_tests.rs`, and `TIDY.md` marks E8 item 4 as done. The row now says something false.

3. **The new doc comment of `locked` (`crates/gotoes-postgres/src/sync.rs:5-8`) is false for one lock of the crate.** It says: "Every lock of the crate is held to change or read values with no `await` and no call out while it is held, so a lock poisoned by a panic elsewhere holds values as they were left". At `crates/gotoes-postgres/src/handler.rs:68-69`, `locked(&callback)` is held while the application's handler is called (`handler(value)`). That is a call out while the lock is held. A panic in the handler is expected and caught (`handler.rs:58`, founder decision 72). That panic poisons this same lock while it is held, not "elsewhere". The handler's `FnMut` state may then be partly changed, and the next call uses it as it stands. The behaviour is the same as before the slice: `handler.rs` already used `unwrap_or_else(PoisonError::into_inner)`. What is wrong is the general statement that 42e9342 added. It should name the handler's lock as the exception, or not claim that every lock has this property.

## Checked and found to hold

- **The listener on the store's clock (7bf8bb3).**
  - The reconnect after a loss sleeps `MIN_RECONNECT - lasted` on the store's clock, measured from `clock.instant()` at the connect. This is the same rule as lib/pq's `nextReconnect` (Go `notification_listener.go:12-21`). It is also the same as the earlier `sleep_until(connected_at + MIN_RECONNECT)` on `SystemClock`.
  - The back-off doubles on the clock up to `MAX_RECONNECT`.
  - The deadline's sleep is created when the `select!` is built, so the deadline counts from the start of the attempt, as `tokio::time::timeout` did.
  - `listen_again` now takes its clock from the `Target`. The waits are the same.
- **The six Go tests.** I checked each one against `listener_deadline_live_test.go`.
  - Go's test 2 only bounds `Close` from above (`listenerCloseBound`), and a `close` that returns at once meets that bound.
  - Go's test 3 asserts `accepted+1` after `Close`, which the port also asserts.
  - The stalled-handshake case maps to `reconnect_tests.rs:240`.
  - The warning text "no reply within 20s", where Go has "10s", is the existing listener row's two-window deadline. It is not new in this slice.
- **The core's `EraserStore` (a0bd95a).** `Store` is crate-private (`lib.rs:99`). `Self::erase_aggregate_events` resolves to the inherent method, so the refusal comes first and there is no recursion.
- **Rules written once (3056967).**
  - `go_age` matches both copies it replaces.
  - The `PRIMARY` texts are unchanged.
  - `ON_ENDPOINT {PRIMARY}` is the same as the old `ON_PRIMARY`.
  - `FailedAdvance { progressed: false }` is what `run` built before.
- **The checkpoint and filter SQL (7df5d69).**
  - The checkpoint SQL constants are `system`, `system`, `watermark` and `contiguous`, so the text is unchanged.
  - The `query_sql` branches are unchanged for both the bounded case and the case with no boundaries.
- **The log record moved into the tests (86affbc, 338a637).**
  - No library code is left only for tests.
  - The `MAPPING.md` row notes at 610 and 972 say where the record now is.
  - No `dead_code` expectation is left in `lib.rs`.
- **The test helpers (58d9438).**
  - `SteppingClock` reproduces the three clocks it replaces: the same first reading, the same step, and the sleeps recorded.
  - `nothing_within` is the same as the reads it replaces.
  - `insert_gap_marker` adds `ON CONFLICT` to `watermark_tests`' copy only. This is recorded in T18 item 4.
- **The kit.**
  - `streamed` stops reading when its writer fails, and the failure messages and their order are the same as before.
  - `read_events`' panic text change is recorded in T18 item 5.
  - The nw1 test refuses a `next_within` that waits 100 ms or twice its deadline: an item due 1 ms after the deadline is read, and the test then panics.
  - The paused clock makes the other `next_within` tests exact.
  - The two served suites are back, and the start-position suite stays out.
- **Commit kinds.** The `refactor:` commits change only `use` lines in test files (`FACTORY.md` line 59). The `test:` commits touch only test files. The `tidy:` commit changes only comment lines. The `docs:` commit touches only `TIDY.md`.
- **Public items.** None changed: no public declaration differs in the diff, and the kit's exports are unchanged.

## Findings

1. `MAPPING.md:913` still says the listener's whole attempt is bounded "with `tokio::time::timeout`". It does not say that the attempt deadline and the reconnect waits are now on the store's clock (`listener.rs:211-217`, `listener/keep.rs:33-40`, `:56`).
2. `MAPPING.md:941` still says `listener_deadline_live_test.go` "is not ported". It is ported in `live_tests/listener_deadline_tests.rs`.
3. `crates/gotoes-postgres/src/sync.rs:5-8` says every lock is held with "no call out while it is held". `handler.rs:68-69` holds the callback's lock while it calls the application's handler, whose panic poisons that lock.
