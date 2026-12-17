Commit: 8a4c457beb5e8dd86ad74edb3d6e948293c4df30
Verdict: fail

Test-adversary review, round 1, of slice Q1 (founder decision 87: `QueryOptions::limit`, the wire option `limit`, the stores' limit, the server routes' limit counted after a read scope's filter/map, the client's resume of a cut-off historical query and its live reconnect with what remains of the limit, and the kit's limit cases). Reviewed: the slice's net change, `git diff 878a09d^2 8a4c457`.

Method: a scratch worktree at 8a4c457 under the session scratch directory, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. Each wrong implementation was applied alone and run against the whole suite, `cargo nextest run --workspace --all-targets --no-fail-fast`, under `timeout` (PostgreSQL tests included, started by nextest's setup script). The unchanged commit passes: 2914 tests passed. One earlier run had a timing failure in `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`, which is not in this slice and passed when run again. For survivors C and S2, a test written in the scratch worktree passed on 8a4c457 and failed on the wrong implementation. That shows the survivor changes behaviour and that the needed test can be written. The worktree has been removed. The original tree has uncommitted edits by the author to files this report names. They were not reviewed, since this review is of 8a4c457.

Five wrong implementations passed. Four are class (a) and one is class (b), so the verdict is fail.

## Survivors (fail the slice)

### H. The client's resume ignores `latest_n` when a `limit` is also set: class (a)

`crates/gotoes-client/src/stream/resend.rs`:

```diff
         let most = match (latest, limit) {
-            (Some(latest), Some(limit)) => Some(latest.min(limit)),
+            (Some(_latest), Some(limit)) => Some(limit),
             (latest, limit) => latest.or(limit),
         };
```

(`Some(latest.max(limit))` has the same gap.) Caught by: none; 2914 passed. `given_latest_n_and_a_smaller_limit_when_cut_off_then_the_resume_asks_for_the_smaller_less_received` tests only a `limit` below `latest_n`, where "the limit wins" gives the right answer. `given_a_response_cut_off_before_any_event_then_the_request_is_sent_as_it_was` has `latest_n` 2 below `limit` 4, but it is cut off before any event, so `historical_remaining` is never asked. Take a query with `latest_n` 3 and `limit` 10 that is cut off after one event. The correct resume sends `since_sequence` and `limit` 2, but this one sends `limit` 9. When events are appended before the resume, which a live store does, the stream yields up to 10 events for a query of the latest 3. That breaks the n − r rule in the MAPPING row and decision 87. Plausible: "the limit overrides" is easy to write without meaning to.
Test needed: in `crates/gotoes-client/tests/client/resume.rs`, a query with `latest_n` below `limit` (e.g. `LatestN(3)`, `limit` 10), cut off after one event, asserting that the resume sends `{"since_sequence": <last>, "limit": 2}`.

### B. The memory store's live read counts errors against the limit: class (a)

`crates/gotoes-memorystore/src/live.rs`:

```diff
         self.poll_event(context).map(|item| {
-            if item.is_ok() {
+            {
                 self.remaining = self.remaining.map(|remaining| remaining.saturating_sub(1));
             }
```

Caught by: none; 2914 passed. `given_a_live_read_with_a_limit_when_the_store_closes_first_then_it_is_closed` reads one event and then polls once after the close, with a limit of 9, so the count never reaches 0. With this change, a closed store's live stream with limit n yields `StreamClosed` only until n items in all have been yielded, and then ends (`None`, `is_terminated` true). The MAPPING row ("before then, a closed store's stream yields `Error::StreamClosed` as before") and the `QueryStream` docs ("yields `Error::StreamClosed` on every poll"; "An error does not end the stream") say otherwise. A consumer that reads through errors sees an end in place of the close. Dropping the `is_ok()` guard is an easy slip.
Test needed: in `crates/gotoes-memorystore/src/limit_tests.rs`, a live read with limit 2: yield one event, close the store, poll three times, and assert `StreamClosed` each time and `!is_terminated()`.

### C. The PostgreSQL live stream ends when the table's count reaches the limit, with events of the page still to deliver: class (a)

`crates/gotoes-postgres/src/live_stream.rs`:

```diff
     pub(crate) fn at_limit(&self) -> bool {
-        self.page.is_empty() && self.table.at_limit()
+        self.table.at_limit()
     }
```

Caught by: none; 2914 passed. `given_rows_below_the_buffer_when_streamed_with_a_limit_then_table_and_buffer_count_together` writes 5 rows of 1 MiB. With debug output added in the scratch worktree, the buffer's floor was `Seq(1)`, so every table page held one row (`[1]`) and no page ever held an event still to deliver. Take a live query from `Beginning` with limit n ≥ 2 over a table with n or more rows below the buffer's floor (a long history). The page read counts all n, the first is delivered, and the next poll ends the stream, so it yields 1 event of n. Confirmed with a scratch test: 8 rows of 3 MiB, live from `Beginning`, limit 3, expecting sequences 1 to 3 and then the end. It passes on 8a4c457 and fails with this change (one event, then the end).
Test needed: in `crates/gotoes-postgres/src/database_tests/live_tests/limit_tests.rs`, rows large enough that two or more are below the buffer's floor (e.g. `append_rows(8, 3 << 20)`), a live read from `Beginning` with a limit of 2 or more, asserting each of the first `limit` sequences and then the end.

### S2. The server's filter/map count ends the stream only when one more visible event arrives: class (a)

`crates/gotoes-server/src/routes/visible.rs`:

```diff
         let this = Pin::into_inner(self);
-        if this.remaining == Some(0) {
-            // The limit is reached: the store's stream is dropped.
-            this.events = None;
-            return Poll::Ready(None);
-        }
         let polled = this.poll_visible(context);
         if let Poll::Ready(Some(Ok(_))) = &polled {
+            if this.remaining == Some(0) {
+                this.events = None;
+                return Poll::Ready(None);
+            }
             this.remaining = this.remaining.map(|remaining| remaining.saturating_sub(1));
         }
```

Caught by: none; 2914 passed. `given_a_filter_map_when_streamed_with_a_limit_then_it_counts_the_events_sent` stores four quotes, drops the second, and has a limit of 2. Event 4 is stored after the limit's last event (3), so "end when the next visible event comes" ends at once. With nothing visible after the limit's last event, the stream route sends no `gotoes.stream_end` until another event that passes the filter/map is appended, which may never happen, and the client's live stream waits with it. This is the usual lazy way to write "refuse the event beyond the limit". Confirmed with a scratch test: three quotes, the second dropped, limit 2, expecting frames 1 and 3 and then `gotoes.stream_end` within 2 s. It passes on 8a4c457 and fails with this change. (The other order, S1 below, polls first and then checks, and behaves the same as the original.)
Test needed: in `crates/gotoes-server/src/routes/limit_tests.rs`, the stream route under a filter/map where the limit's last visible event is the last stored event (e.g. three quotes, the second dropped, limit 2), asserting `gotoes.stream_end` after frame 3 with no further append.

### D2. The PostgreSQL historical read's batch is not held to 100 under a limit: class (b)

`crates/gotoes-postgres/src/ordered_reader.rs`:

```diff
     fn batch_size(&self) -> usize {
         self.remaining
             .and_then(|remaining| usize::try_from(remaining).ok())
-            .map_or(READ_BATCH_SIZE, |remaining| remaining.min(READ_BATCH_SIZE))
+            .unwrap_or(READ_BATCH_SIZE)
     }
```

Caught by: none; 2914 passed. Every limit the tests use, 1 to 1000 over 250 events, gives the same events, since the tests check only which events are read and not the SQL's `LIMIT`. The row says each batch reads `LIMIT` the smaller of 100 (Go's `readBatchSize`) and what remains. With this change a query with limit L reads up to L rows in one statement and holds them all in memory: with a large limit on a large table (an export), millions of rows in one read in place of 100 at a time. It changes no results, only the size of each read, so it is class (b). Leaving out the `min` is an easy slip, and it goes against an explicit claim of the row, so it is listed here and not under (c).
Test needed: a unit test of the reader's batch size (`OrderedReader::batch_size`, or the `(sql, args)` that `ReadQuery::batched` makes for it) showing `LIMIT 100` for a remaining limit above 100 and the remainder below it; or, in `read_tests/limit_tests.rs`, a count of the statements a read of 250 events with limit 250 makes (3, not 1).

## Class (c) survivors

None.

## Wrong implementations the tests refused

- **A.** Memory live read: the limit is checked after polling for the next event, so the stream ends only when one more event arrives:

  ```diff
  -        if self.remaining == Some(0) {
  -            return Poll::Ready(None);
  -        }
  +        let remaining = self.remaining;
           self.poll_event(context).map(|item| {
  +            if remaining == Some(0) {
  +                return None;
  +            }
  ```

  Caught by `gotoes-memorystore limit_tests::given_a_live_read_with_a_limit_then_it_ends_after_stored_and_appended_events` and `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count`.
- **J.** Client resume: a repeated event is accepted (`seq < last` in place of `seq <= last` in `Historical::yielded`). Caught by `gotoes-client::client resume::given_a_resumed_response_that_repeats_an_event_then_it_is_a_response_error`.
- **K.** Client resume: the wait is not reset to 100 ms after an event (`self.delay = FIRST_WAIT;` removed from `Historical::yielded`). Caught by `resume::given_each_resume_yields_an_event_then_the_waits_and_the_deadline_start_again`.
- **AA.** Client resume: the retry deadline is not restarted after an event (`self.interrupted = None;` removed from `Historical::yielded`). Caught by `resume::given_each_resume_yields_an_event_then_the_waits_and_the_deadline_start_again`.

## Behaves the same as the original

- **S1.** In `Visible::poll_next`, the store is polled before the `remaining == Some(0)` check, not after. Once the count is 0 it still returns `None` on the same poll, whatever the store gave. The only difference is one extra poll of the store's stream before it is dropped, which nothing sees. 2914 passed. Not counted as a survivor.

## Areas tried with nothing found

The wire option and its refusals (`limit_tests.rs` in gotoes-protocol covers 0, −1, `i64::MIN`, `u32::MAX`, `u32::MAX` + 1, `i64::MAX`, every start, `into_live`, and refusal order). The memory store's historical order of `LatestN` and then the limit. The PostgreSQL historical count over batch boundaries (limits 99 to 251 over 250 events). The server asking the store with the limit when there is no filter/map, and with none when there is one. The stream route's resume by `Last-Event-ID` keeping the limit. The client's live reconnect sending what remains, and ending without a reconnect once the limit is reached.
