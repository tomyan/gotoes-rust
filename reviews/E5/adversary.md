Commit: ea76ec1476eb07844c8cb1f23cb8b963f9a82088
Verdict: capped

# Slice E5, test adversary, round 2 (the last, per the two-round cap)

Reviewed ea76ec1 in a scratch worktree, against round 1 at 76ebd53
(`git diff 76ebd53 ea76ec1`). Each wrong implementation was applied on its
own and the suite run with
`timeout 600 cargo nextest run -p gotoes-postgres --no-fail-fast`
(CARGO_BUILD_JOBS=4). The baseline is 744 tests, all passing. Paths are
relative to `crates/gotoes-postgres/src/`.

Round 1's twenty survivors were tried again. Sixteen are now caught (listed
at the end). Four still pass: round 1's items 5, 14, 15 and 18, which `TIDY.md`
"2026-12-06, slice E5" item 13 records with reasons. One new wrong
implementation in the changed code passes (item 5 below). No class (c)
variant passed.

## Surviving wrong implementations

### 1. `start` ignores the persisted watermark (round 1 item 5; class a)

```diff
--- store/start.rs  (start_reader)
-        reader.cover(persisted);
+        let _ = persisted;
```

No test failed. As `TIDY.md` item 13 says, the watermark, the buffer and every
delivery stay the same. I withdraw round 1's claim that `buffer_stats().watermark`
differs: the checkpoint row lies above the proven range, so the proof from 0
passes the missing sequences below it through the persisted bound and ends
at the same place. What changes is the work. Every `start` proves the whole
table in pages of 10,000 sequences, so starting takes time in proportion to
the table, not to what was appended since the last checkpoint. That is a
realistic input (a long-lived table) and a plausible omission, so the class
stays (a), as a cost, not a result.
Test that would refuse it: count the source's connections or the proof's
queries during `start` on a table whose checkpoint is near the tip, as Go's
`buffer_cost_test.go` does. One page should be read above the checkpoint, not
one per 10,000 rows.

### 2. No wake-up after the listener reconnects (round 1 item 14; class b)

```diff
--- listener.rs  (keep)
         connected_at = Instant::now();
-        target.wake.notify_one();
```

No test failed. A notification lost during the outage waits for the reader's
next 100 ms poll, once per reconnect. Only the delay changes.
Test that would refuse it: a listener test under paused Tokio time (the
reconnect waits `MIN_RECONNECT`, 10 s, which paused time skips). Terminate
the connection, let the reconnect happen, and assert the `Notify` fires.

### 3. Streams are woken only when a take succeeds (round 1 item 15; class b)

```diff
--- store/reader.rs  (take_rows)
         reader.end_read();
-        reader.wake_streams();
+        if taken.is_ok() { reader.wake_streams(); }
```

No test failed. It differs only when a stored row fails to scan part-way
through a take. The rows before that row are then never delivered, because
every retry fails on the same row. No row the store writes can fail to scan
(`TIDY.md` item 13).
Test that would refuse it: insert by SQL a row that `event_of_row` refuses,
above good rows, with a stream waiting. The stream delivers the good rows.

### 4. The listener connects without `listener_config` (round 1 item 18; class b)

```diff
--- listener.rs  (attempt)
-            .connect(listener_config(&target.connector))
+            .connect({ let _ = listener_config; target.connector.config().clone() })
```

No test failed. `listener/tests.rs` checks what `listener_config` returns,
but not that `attempt` uses it. Without the keep-alives and the TCP user
timeout, a half-open LISTEN connection after a silent network partition is
never detected, and the reader falls back to its poll for good, without a
warning.
Test that would refuse it: a recording implementation of the crate-private
`Connect` trait in `connector.rs` that keeps the `Config` the listener's
attempt passes, then compare that `Config` with `listener_config`'s.

### 5. New: the first poll's start is not raced with `close` (class b)

```diff
--- live_stream.rs  (next)
-        until_closed(&mut self.closed, self.table.start_live(self.bound)).await?;
+        self.table.start_live(self.bound).await?;
```

No test failed. `close_tests::given_a_stream_reading_the_table_below_the_floor_when_closed_then_its_poll_ends_at_once`
covers the other `until_closed` call (`page_below`), but nothing covers this
one. `start_live` waits on no held sequence: it is at most the boundary query
and the `LatestN` query at or below the proven bound. So the difference
appears only when that query stalls at the moment of `close`: the pool has no
free connection and no `connection_wait` is set, or the server does not
answer. The stream's poll then waits for the query instead of yielding
`StreamClosed`, which the row of `close` says a waiting stream does. Class (b):
it needs `close` to land during a stalled first poll.
Test that would refuse it: a builder pool of one connection with no
`connection_wait`, the one connection held by an open transaction, and a
`LatestN` or `LatestOfSchemaType` live stream whose first poll is waiting for
a connection. `close` makes that poll yield `Err(Error::StreamClosed)`
within a deadline.

## Passed but equivalent (not counted)

- `query_match.rs`, `Ordering::Equal => branch.matches(metadata)`: each
  boundary comes from its branch's own filter conditions, so the boundary row
  always matches its branch (as in round 1).
- `live_stream.rs` `until_closed`, `closed.wait_for(|closed| *closed)` replaced
  with `closed.changed()`. `ended()` is checked before each call, `closed`
  changes once, and no `borrow_and_update` marks it seen, so a close between
  the check and the wait is still seen.

## Class (c) variants that passed

None.

## Caught in round 2

Round 1's survivors, now refused:
- 1, the LISTEN wake ignored: `store::run::tests::given_a_notification_then_the_reader_wakes_at_once_and_without_one_at_the_poll`.
- 2, page `queued` 0: `stream_tests::given_a_row_below_the_buffer_...`.
- 3, `close` not awaiting its tasks: `close_tests::given_the_reader_waiting_on_a_held_sequence_when_closed_...`.
- 4, every failure fatal: `recovery_tests` (both tests).
- 6, one page proved: `reader_step_tests::given_more_than_a_page_of_rows_...`.
- 7, back-off not reset: `recovery_tests::given_a_refused_fill_while_running_...`.
- 8, waiting stream not woken by close: `close_tests::given_the_reader_waiting_...`.
- 9, expiry on the system clock: `settings_tests::given_a_clock_past_an_events_erasure_time_...`.
- 10 and 11, builder settings ignored: `settings_tests::given_a_builder_of_one_connection_...`.
- 12, TLS ignored: `settings_tests::given_a_tls_choice_...`.
- 13, no cover to the end of the range: `reader_step_tests::given_a_checkpoint_row_at_the_tip_...`.
- 16, spawn before the refusal: `reader_tests::given_a_close_during_the_start_...`.
- 17, prefill `>`: `reader_step_tests::given_a_newest_row_of_exactly_four_mebibytes_...`.
- 19, failure before closed, and 20, refusal dropped: `failure_tests::given_its_table_is_dropped_...`.

New code: progress ignored in the back-off, progress always assumed, `>=`
for progress, and the reset placed after the count (`recovery_tests`,
`store::run::tests`); an unrecoverable checkpoint not ending the reader
(`reader_tests::given_a_checkpoint_that_does_not_decode_...`); `page_below`
not raced with close (`close_tests`); `next_look` with a fixed sleep
(`seam_tests::given_a_sequence_never_appended_then_the_wait_ends_past_its_deadline_...`)
or without dropping missed marks (`store::read::tests`); `listen_again`
without doubling, and with no retry (`reader_tests::given_the_listener_refused_at_start_...`);
the listener's task dropped at spawn or not kept
(`close_tests::given_a_started_store_when_closed_then_its_listen_connection_closes`);
the listener's `Drop` not aborting (`listener_tests`, `reader_tests`); no
back-off after a failed start proof (`reader_tests::given_a_read_only_connection_and_a_hole_...`).
Round 1's caught variants that still apply (M1, M3, M4, M16, M17a, M31) are
still caught.

## Entries for TIDY.md

1. `reviews/E5/adversary.md` round 2 item 1, class (a), a cost and not a
   result: `start` not seeding the reader with the persisted watermark proves
   the whole table on each start. Refused by a test that counts the proof's
   queries or connections during `start` with a checkpoint near the tip (Go's
   `buffer_cost_test.go`). Already recorded in "2026-12-06, slice E5" item
   13 (5).
2. `reviews/E5/adversary.md` round 2 item 2, class (b): no wake-up after the
   listener reconnects. Refused by a listener test under paused Tokio time
   that terminates the connection and asserts the `Notify` fires after the
   reconnect. Already recorded in item 13 (14).
3. `reviews/E5/adversary.md` round 2 item 3, class (b): streams woken only
   when a take succeeds. Refused by a test with a row that fails to scan
   above good rows and a waiting stream that delivers the good rows. Already
   recorded in item 13 (15).
4. `reviews/E5/adversary.md` round 2 item 4, class (b): the listener
   connecting without `listener_config`. Refused by a recording `Connect`
   that checks the `Config` the listener's attempt passes. Already recorded
   in item 13 (18).
5. `reviews/E5/adversary.md` round 2 item 5, class (b), new: the live
   stream's first poll (`start_live`) not raced with `close`. Refused by a
   test with a builder pool of one connection held by a transaction and no
   `connection_wait`, where a `LatestN` live stream's first poll, waiting
   for a connection, yields `StreamClosed` when the store is closed.
