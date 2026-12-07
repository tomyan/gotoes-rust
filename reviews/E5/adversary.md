Commit: 76ebd5342b10106884e9dd716812c2ddd8714c5a
Verdict: fail

# Slice E5, test adversary, round 1

Reviewed `git diff origin/main...76ebd53`, crate `crates/gotoes-postgres`, in a
scratch worktree at 76ebd53. Each wrong implementation below was applied on
its own and the suite run with
`timeout 600 cargo nextest run -p gotoes-postgres --no-fail-fast`
(CARGO_BUILD_JOBS=4); the baseline is 724 tests, all passing. Paths are
relative to `crates/gotoes-postgres/src/`.

Twenty wrong implementations passed: thirteen of class (a), seven of class
(b). Three more that passed change nothing observable and are not counted
(section "Passed but equivalent"). Twenty-nine were caught (last section).

## Surviving wrong implementations

### 1. The reader ignores the LISTEN wake-up (class a)

```diff
--- store/run.rs  (wait_for_wake_up)
     let listener = tokio::select! {
-        () = wake.notified() => None,
         () = tokio::time::sleep(LIVE_POLL_INTERVAL) => None,
```

No test failed. The listener still runs and signals the `Notify`, which
`listener_tests::..._then_the_reader_is_woken` checks, but nothing checks that
the run loop reacts to it. Every live delivery then waits for the 100 ms poll,
as if LISTEN had failed. An author can easily leave out this arm, and it
switches off the slice's LISTEN wake-up for every application.
Test needed: a unit test of `wait_for_wake_up` under paused Tokio time: after
`wake.notify_one()` it returns with the clock not advanced. Or a database
test: with the listener open, an append reaches a waiting `Start::Now` stream
well inside `LIVE_POLL_INTERVAL`, measured on a paused or manual clock so that
the test does not depend on timing.

### 2. Events read from the table report `queued` 0 (class a)

```diff
--- live_stream.rs  (step, BelowFloor)
-                    self.page_queued = read.queued;
+                    self.page_queued = 0;
```

No test failed. The row says that an event read from the table has "`queued`
the buffer's entries above it" (Go: `s.tablePage, s.tableQueued = page,
read.queued`). An application that shows the catch-up backlog from
`StreamState::queued` sees 0 for the whole catch-up.
Test needed: in
`live_tests::stream_tests::given_a_row_below_the_buffer_when_streamed_from_the_beginning_then_it_is_read_offline_and_the_rest_online`,
assert the offline events' `queued` (the buffer's entry count at the read).

### 3. `close` does not wait for the reader's tasks (class a)

```diff
--- store/lifecycle.rs  (PostgresStore::close)
     for task in self.parts.shared.live.close() {
-        let _ = task.await;
+        drop(task);
     }
```

No test failed. The approved row of `close` says it "waits for the task to
have ended". With this change the aborted task, and the pooled connection it
holds (in a gap fill waiting on a held transaction, say), is dropped only
later, after `close` has returned. An application that closes and then drops
the table or shuts its pool down still finds the reader's connection held.
Test needed: on a current-thread runtime, start a store whose source counts
the connections it has out, hold the sequence above the watermark so that the
reader's fill holds a connection, call `close`, and assert straight away,
without yielding, that no connection is still out.

### 4. Every failed advance ends the reader (class a)

```diff
--- store/run.rs  (advance)
-        if is_unrecoverable_read(&failure) {
+        if true {
             reader.fail(&self.parts.table_name, failure);
```

No test failed. The row of `sharedReader` says "a recoverable one is tried
again after Go's back-off ... while streams wait". With this change one
dropped connection or refused fill stops every live stream for good. The
tests check the unrecoverable path (`failure_tests::given_its_table_is_dropped...`)
and the recoverable path only at `start` (M40, M32), never in the running
reader.
Test needed: a started store whose running reader meets a recoverable failure
(a read-only role or `default_transaction_read_only` with a held hole above
the watermark, or a terminated reader connection), then recovers. The open
stream delivers the next event and no stream yields an error.

### 5. `start` ignores the persisted watermark (class a)

```diff
--- store/start.rs  (start_reader)
-        reader.cover(persisted);
+        let _ = persisted;
```

No test failed. The proof then starts from 0 on every start. Results stay
equal, because `pass_or_fill` passes erased sequences at or below the
persisted watermark, but `start` reads the whole table in pages of 10,000
sequences. With a large table that takes minutes, and `buffer_stats().watermark`
after `start` is the highest row present, not the checkpoint.
Test needed: a table with a checkpoint at sequence N and only rows 1..k (k < N;
the rest erased, so missing): after `start`, `buffer_stats().watermark` is
`Some(N)`. Or count the proof's queries and check it began above the
checkpoint.

### 6. `start` proves one page only (class a)

```diff
--- store/reader.rs  (prove_to_tip)
-            if reached == from {
-                return Ok(());
-            }
+            let _ = reached;
+            return Ok(());
```

No test failed. With more than 10,000 unproven sequences above the checkpoint
(`WATERMARK_PAGE_SIZE`), as on a first start against an existing table,
`start` returns with the watermark 10,000 short of the tip, and the prefill
covers only that first page. A `Start::Now` stream opened right after `start`
takes its bound from that watermark and delivers events that were committed
before it was opened.
Test needed: start on 10,001 or more rows with no checkpoint (insert them with
`generate_series`). After `start`, `buffer_stats().watermark` is the tip and
the prefill holds the newest rows.

### 7. The read back-off is not reset after a success (class a)

```diff
--- store/run.rs  (advance)
     let Err(failure) = self.advance_to_tip(reader).await else {
-        *reads = Problem::default();
         return ControlFlow::Continue(true);
```

No test failed. Each later, unrelated recoverable failure then waits longer,
up to a minute, for the life of the store. Go's `readerProblem` counts from
the first failure of a run of failures.
Test needed: two runs of recoverable failures separated by a successful
advance. The first retry of the second run comes after 1 s, not 2 s.

### 8. `close` does not wake a stream that is waiting (class a)

```diff
--- live_stream.rs  (next)
                     tokio::select! {
                         _ = self.moved.changed() => {}
-                        _ = self.closed.changed() => {}
                     }
```

No test failed. A task blocked in `stream.next()` when `close` is called
waits for ever: the reader is aborted, so `moved` never changes again. The row
says "a stream waiting is woken". Every close test polls the stream after
`close` returns (`lifecycle_tests::..._streams_end`,
`reader_tests::..._when_it_is_dropped_then_its_streams_end`), so none has a
stream already waiting.
Test needed: spawn a task that polls a `Start::Now` stream until it waits,
then call `close`. The task gets `Err(Error::StreamClosed)` within a deadline.

### 9. Live expiry is judged on the system time, not the store clock (class a)

```diff
--- ordered_reader/live.rs  (OrderedReader::now)
-        self.store.timestamp().wall
+        time::OffsetDateTime::now_utc()
```

No test failed. The row says "Expiry is judged at the store clock's `now()`
when the stream reaches the row". Go's `time.Now()` invites exactly this
port. An application that runs its store on a `ManualClock`, in its own
tests or under `gotoes_testkit`, gets live streams that judge expiry by
another clock than its historical reads.
Test needed: a store on a manual clock, an event whose erasure expires after
the system time but before the clock's time (or the reverse). A live stream
from the beginning does not deliver it (or does).

### 10. `PostgresStoreBuilder::max_connections` is ignored (class a)

```diff
--- store/construct.rs  (build)
-            pool = pool.max_size(max.get());
+            let _ = max;
```

No test failed. A public, approved setting does nothing, and the pool opens
deadpool's default of twice the logical processors.
Test needed: `builder(...).max_connections(1).connection_wait(short)`. Hold
the one connection (an append blocked on a lock, or a fill on a held
sequence); a second operation fails with the pool's timeout.

### 11. `PostgresStoreBuilder::connection_wait` is ignored (class a)

```diff
--- store/construct.rs  (build)
-            .wait_timeout(self.connection_wait);
+            .wait_timeout(None);
```

No test failed. Operations wait without limit instead of failing after the
wait the application set. The test of item 10 refuses this too.

### 12. The LISTEN connection and cancel requests ignore the TLS choice (class a)

```diff
--- store/construct.rs  (from_source)
-            parts: StoreParts::new(source, Connector::new(config, tls), table_name),
+            parts: StoreParts::new(source, { drop(tls); Connector::new(config, tokio_postgres::NoTls) }, table_name),
```

No test failed: every test uses `NoTls`. Decision 57 says that the TLS choice
applies to the LISTEN connection and to each cancel request. On a server that
requires TLS, the listener never connects (a warning, then polling only) and
no dropped append is cancelled.
Test needed: a `MakeTlsConnect` wrapper around `NoTls` that counts its
`make_tls_connect` calls. After `start` it has been used for the LISTEN
connection, and after a dropped append it has been used for the cancel.

### 13. A take does not raise the watermark to the end of its range (class a)

```diff
--- store/reader.rs  (take_rows_read)
-        reader.cover(Seq::try_from(to).ok());
+        let _ = to;
         Ok(())
```

No test failed. When the proven range ends in internal rows, the watermark
stays at the last event taken. This happens after every checkpoint, which the
reader writes itself, and after a gap marker at the tip. `advance_to_tip` then
proves the same range again, takes nothing and loops: `reached > from` holds
on every pass. The reader spins against the database without a pause, and
`buffer_stats().watermark` lags the tip. Streams still deliver, which is why
no test fails.
Test needed: after the reader has written a checkpoint (or filled a gap) at
the tip, `buffer_stats().watermark` equals that row's sequence, and the reader
makes no further queries while idle (count the source's connections over two
poll intervals).

### 14. No wake-up after the listener reconnects (class b)

```diff
--- listener.rs  (keep)
         connected_at = Instant::now();
-        target.wake.notify_one();
```

No test failed. A notification lost during the outage is picked up only by
the next 100 ms poll. Only the delay changes, once per reconnect. Go does the
same thing through lib/pq's nil notification.
Test needed: in
`listener_tests::given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open`,
assert that the `Notify` fires once the listener has reconnected.

### 15. Streams are woken only when a take succeeds (class b)

```diff
--- store/reader.rs  (take_rows)
         reader.end_read();
-        reader.wake_streams();
+        if taken.is_ok() { reader.wake_streams(); }
```

No test failed. If a row fails to scan part-way through a take, the rows
before it are in the buffer and under the watermark, but no stream is woken.
Every retry fails on the same row, so those rows are never delivered. The doc
comment says "whether or not the read failed". Class (b): it needs a stored
row that `event_of_row` refuses.
Test needed: a row that fails to scan, inserted by SQL above good rows, with
a stream waiting. The stream delivers the good rows.

### 16. A refused `start` still spawns its tasks (class b)

```diff
--- store/lifecycle.rs  (Live::install)
-        startable_in(&stage)?;
-        locked(&self.tasks).extend(spawn());
+        locked(&self.tasks).extend(spawn());
+        startable_in(&stage)?;
```

No test failed. A `start` refused because `close` came during it, or because
a concurrent `start` won, leaves a reader task (and possibly a listener-retry
task) running. After a `close` nothing aborts it until the store is dropped,
and it polls the database every 100 ms. The comment of
`reader_tests::given_a_close_during_the_start_when_the_start_ends_then_it_is_refused_as_closed`
says "the start leaves nothing running", but the test does not assert it.
Test needed: in that test, after the refusal, the source gives out no
connection over two poll intervals (a counting source).

### 17. The prefill's byte limit is compared with `>` (class b)

```diff
--- store/reader.rs  (read_newest)
-            if bytes >= PREFILL_BYTES {
+            if bytes > PREFILL_BYTES {
```

No test failed. `given_five_rows_of_one_megabyte_...` stores more than 1 MiB
per row, so four rows exceed 4 MiB whichever comparison is used. When the
payloads come to exactly 4 MiB, the prefill takes one row more than Go does.
Test needed: rows whose stored payloads total exactly `PREFILL_BYTES`. The
prefill stops at them and sets the floor just below the oldest.

### 18. The listener connects without its timeouts and keep-alives (class b)

```diff
--- listener.rs  (attempt)
-            .connect(listener_config(&target.connector))
+            .connect({ let _ = listener_config; target.connector.config().clone() })
```

No test failed. After a silent network partition, a half-open LISTEN
connection is never detected. The listener is then dead for good, and the
reader falls back to the 100 ms poll without any warning.
Test needed: a recording `Connect` (the crate-private trait in
`connector.rs`) that keeps the `Config` it was given. The listener's attempt
passes keep-alives on, idle 30 s, interval 10 s, 3 retries, and a connect
timeout and TCP user timeout of 10 s.

### 19. A failed reader's error is put before `StreamClosed` (class b)

```diff
--- live_stream.rs  (ended)
-        if *self.closed.borrow() {
-            return Some(Error::StreamClosed);
-        }
-        self.failure.clone().or_else(|| self.shared.failed()).map(Error::Read)
+        if let Some(f) = self.failure.clone().or_else(|| self.shared.failed()) {
+            return Some(Error::Read(f));
+        }
+        (*self.closed.borrow()).then_some(Error::StreamClosed)
```

No test failed. After an unrecoverable reader failure and then `close`, open
streams keep yielding the reader's error instead of `StreamClosed` ("closed
first", as Go's gate). A consumer that reads through `gotoes::ErrorBackoff`,
which stops at `StreamClosed`, never stops. It needs an unrecoverable failure
followed by `close`.
Test needed: in
`failure_tests::given_its_table_is_dropped_then_every_live_poll_and_every_later_live_query_yield_the_readers_error`,
call `close` at the end and assert that the open stream yields
`Err(Error::StreamClosed)`.

### 20. A live query is not refused when the reader has failed (class b)

```diff
--- store/traits.rs  (live)
-        if let Some(failure) = reader.failed() {
-            return QueryStream::refused(Refusal::Read(failure));
-        }
```

No test failed. Before `close`, the stream's first poll yields the same error
through `ended()`, so nothing differs there. After `close`, a query made after
the failure yields `StreamClosed` instead of the reader's error, which Go's
`liveRefusal` stream keeps returning. A query made after an unrecoverable
failure and polled after `close` is outside realistic use.
Test needed: the test of item 19 can also open a live query after the failure
and, after `close`, assert that it still yields the reader's error.

## Passed but equivalent (not counted)

- `query_match.rs`, `Ordering::Equal => true` changed to
  `Ordering::Equal => branch.matches(metadata)`. Each boundary comes from the
  branch's own filter conditions (Go `resolveLatestSchemaBoundaries`), so the
  boundary row always matches its branch.
- `live_stream.rs`, the line `self.failure = Some(failure.clone());` removed
  from `deliver`. `event_of` cannot fail on bytes that `event_of_row` has
  already parsed from `jsonb`, so no input reaches the line.
- `live_stream.rs`, `self.moved.borrow_and_update();` removed.
  `watch::Receiver::changed` marks the value seen when it returns, so the
  change costs at most one extra read of the buffer.

## Class (c) variants that passed

None.

## Caught (for the record)

Listener never wakes on a notification (M1, `listener_tests::..._reader_is_woken`);
table events marked online (M3); buffer `queued` 0 (M4); `upper` ignoring
`to_seq` (M5); prefill ignoring the byte limit (M7); fill never waits (M8) or
always waits (M9); drop does not close (M12); no listen retry after a start
failure (M13); `fail` naming watermark 0 (M15); never checkpointing (M16);
advance failures never fatal (M17a); no every-row branch (M23); boundary of
branch 0 for every branch (M24); count limit not setting the floor (M25);
`start` after `close` allowed (M28); no doubling of the reconnect wait (M30);
checkpoint retried at once (M31); bound read at first poll (M21); no back-off
after a failed start proof (M32); `LatestN`/`LatestOfSchemaType` ignoring the
bound (M37); listener ignoring connection errors (M38); reconnect without
`MIN_RECONNECT` (M39); every proof failure failing `start` (M40);
`with_buffer_bytes` ignored (M55); listener drop not aborting (M57); lapse
stages swapped (M58); no warning when the listener is refused at start (M73);
prefill floor at the oldest row, not below it (M80).
