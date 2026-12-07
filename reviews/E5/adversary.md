Commit: e02d5a9ac6a79aec7d7746bcc774264a2a862ed7
Verdict: capped

# Slice E5, test adversary, confirm pass after round 2

Updated at e02d5a9, which merges main at 742b75e (slice C3, other crates)
into slice-E5. `git diff 250f48b e02d5a9 -- crates/gotoes-postgres Cargo.lock`
is empty, so the findings carry over unchanged. Before that, at 250f48b,
main (1b3a1fb) was merged into slice-E5. Between
b88bc76 and 250f48b no file under `crates/` changed
(`git diff --stat b88bc76 250f48b -- crates` is empty). Outside the review
files and `TIDY.md`, only `Cargo.lock` (serde_json 1.0.154 to 1.0.157) and
`PLAN.md` changed. None of the code or tests below differ, so the findings
of the pass at b88bc76 stand unchanged and no new search was made. The rest
of this report is that pass.

This is a confirm pass at b88bc76, not a new round of search. The round 2
report (capped, at ea76ec1) is committed at 3a131ee. I checked the answer to
round 2's item 5, and the `spawn_reader` change in `store/run.rs` (the
`LISTEN` task aborted when the reader fails), in a scratch worktree at
b88bc76. Each wrong implementation was applied on its own and the suite run
with `timeout 600 cargo nextest run -p gotoes-postgres --no-fail-fast`
(CARGO_BUILD_JOBS=4). The baseline is 745 tests, all passing. Paths are
relative to `crates/gotoes-postgres/src/`.

## Checked and refused

- Round 2's item 5, `until_closed` removed around `start_live` in
  `live_stream.rs`, is refused by
  `close_tests::given_a_first_poll_waiting_for_a_connection_when_closed_then_it_ends_at_once`.
- `spawn_reader` not aborting the `LISTEN` task when `run` ends is refused by
  `failure_tests::given_its_table_is_dropped_then_every_live_poll_and_every_later_live_query_yield_the_readers_error`.
- `spawn_reader` aborting the `LISTEN` task before `run`, not after it, is
  refused by
  `failure_tests::given_the_listener_connection_is_terminated_then_a_warning_names_it_and_the_streams_still_deliver`,
  `close_tests::given_a_started_store_when_closed_then_its_listen_connection_closes`
  and
  `reader_tests::given_the_listener_refused_at_start_when_its_server_comes_up_then_it_opens_on_the_reader_back_off`.

## Surviving wrong implementations

### 1. `start` ignores the persisted watermark (round 2 item 1; class a, a cost)

```diff
--- store/start.rs  (start_reader)
-        reader.cover(persisted);
+        let _ = persisted;
```

Still passes. Results stay the same; every `start` proves the whole table.
`TIDY.md` "2026-12-06, slice E5" item 13 (5) records it.

### 2. No wake-up after the listener reconnects (round 2 item 2; class b)

```diff
--- listener.rs  (keep)
         connected_at = Instant::now();
-        target.wake.notify_one();
```

Still passes. `TIDY.md` item 13 (14) records it.

### 3. Streams woken only when a take succeeds (round 2 item 3; class b)

```diff
--- store/reader.rs  (take_rows)
-        reader.wake_streams();
+        if taken.is_ok() { reader.wake_streams(); }
```

Still passes. `TIDY.md` item 13 (15) records it.

### 4. The listener connects without `listener_config` (round 2 item 4; class b)

```diff
--- listener.rs  (attempt)
-            .connect(listener_config(&target.connector))
+            .connect({ let _ = listener_config; target.connector.config().clone() })
```

Still passes. `TIDY.md` item 13 (18) records it.

### 5. New: a failed reader stops an opened `LISTEN` connection but not the retry task (class b)

```diff
--- store/run.rs  (spawn_reader)
         let Waking { wake, listener } = waking;
+        let had_listener = listener.is_some();
 ...
-        let stop_listening = listening.as_ref().map(JoinHandle::abort_handle);
+        let stop_listening = listening.as_ref().filter(|_| had_listener).map(JoinHandle::abort_handle);
```

No test failed. The variant is what an author writes who puts the abort
handle only in the arm where the listener opened at start. When the LISTEN
connection was refused at start and the reader then fails for good, the
`listen_again` task keeps opening and holding a LISTEN connection for a
reader that has stopped, until `close`. The failure test opens its listener
at start, so it covers only the other arm. Class (b): it needs a listener
refused at start and an unrecoverable reader failure afterwards.
Test that would refuse it: start with the LISTEN connection refused (as
`lifecycle_tests::given_the_listener_is_refused_when_started_...` does), drop
the table so the reader fails, then let the listener's server come up. No
LISTEN connection is open past the retry's back-off (or `pg_stat_activity`
shows none for the table's channel).

## Class (c) variants that passed

None.

## Entries for TIDY.md

1. `reviews/E5/adversary.md` item 1, class (a), a cost and not a result:
   `start` not seeding the reader with the persisted watermark. Refused by a
   test that counts the proof's queries or connections during `start` with a
   checkpoint near the tip (Go's `buffer_cost_test.go`). Already recorded in
   "2026-12-06, slice E5" item 13 (5).
2. `reviews/E5/adversary.md` item 2, class (b): no wake-up after the
   listener reconnects. Refused by a listener test under paused Tokio time
   that asserts the `Notify` fires after the reconnect. Already recorded in
   item 13 (14).
3. `reviews/E5/adversary.md` item 3, class (b): streams woken only when a
   take succeeds. Refused by a test with a row that fails to scan above good
   rows and a waiting stream that delivers the good rows. Already recorded
   in item 13 (15).
4. `reviews/E5/adversary.md` item 4, class (b): the listener connecting
   without `listener_config`. Refused by a recording `Connect` that checks
   the `Config` the listener's attempt passes. Already recorded in item 13
   (18).
5. `reviews/E5/adversary.md` item 5, class (b), new: when the reader fails,
   `spawn_reader` stops the LISTEN task only if the listener opened at start,
   so the `listen_again` retry task outlives a failed reader. Refused by a
   test that starts with the LISTEN connection refused, fails the reader by
   dropping the table, brings the listener's server up, and finds no LISTEN
   connection open past the retry's back-off.
