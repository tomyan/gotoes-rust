Commit: 0c544741b3d9a940308dd5a737d0731946be0cda
Verdict: capped

# Adversary review, slice M2: the round 2 verdict re-confirmed on the merge

This is not a new round. Commit 0c54474 merges origin/main 5e22f1b (slice K1, the new crate
`gotoes-client`, and tidy-T7) into slice-M2 at ba6bb98. I reviewed that branch's code at 5f00740 (round 2, capped).

- `crates/gotoes-memorystore`: no change between 5f00740 and 0c54474
  (`git diff --stat 5f00740 0c54474 -- crates/gotoes-memorystore` is empty).
- `crates/gotoes`: the library changes are refactors that keep behaviour.
  - `non_empty`/`given` collect the same empty-string filters (`Filter::with_namespace`,
    `Origin::with_agent`, the `agent` decoder, `prepare`'s `given`).
  - `HealthState`/`HealthCondition` parse through a shared `GoName` trait over the same lists.
  - `draw_marker`/`marker_from_random_bits` lose `pub(super)`.
  - One doc comment changes.

  The other `gotoes` changes are tests. Nothing the memory store or its tests use
  (`Filter`, `matches_filters`, `Health`, `random_seq_ref_marker`, prepare) behaves differently.
- `Cargo.lock`: only adds packages, for `gotoes-client`; no existing package changes version.
- `cargo nextest run -p gotoes-memorystore` at 0c54474 passes 189 tests, as at 5f00740.
- I applied the five round 2 survivors at 0c54474, each alone. All five still pass:
  `hist_selection_sysnow`, `live_selection_sysnow`, `live_selection_new_sysnow` and
  `hist_selection_new_sysnow` (class (a)), and `next_due_system_instant` (class (b)).

The verdict and the survivors stand, as listed under "Entries for TIDY.md" at the end. TIDY.md
holds them under "2026-12-05, slice M2" item 4.

# Round 2 report at 5f00740 (history)

## Round 2 (the last), verdict capped

Base e162f16, with origin/main 3718020 merged in. Go reference `gotoesdev/gotoes` d9c89c7. The
round 1 report is kept below as history.

Method: the 63 wrong implementations of round 1 were applied again, each alone, at 5f00740, and
22 new ones were written against the new tests and the changed `start`. Each run was
`timeout 300 cargo nextest run -p gotoes-memorystore --no-fail-fast` (CARGO_BUILD_JOBS=4). The
unmodified commit passed 189 tests five runs in a row. The two race-test kills
(`waker_after_read`, `live_lifecycle_temp`) were each repeated three times and were caught every time.

## Round 1's survivors

All 13 are now refused:

| Round 1 survivor | Refused by |
|---|---|
| `latestn_short_highest` | `live::start_tests::given_fewer_events_than_the_latest_window_when_read_live_then_each_comes_and_then_a_later_one` |
| `live_latestn_all_events` | `live::start_tests` (another owner's and an expired event among the latest) |
| `wake_first_only`, `wake_last_only` | `live::race_tests::given_a_waiting_reader_when_a_batch_holds_its_event_between_two_others_then_it_is_woken` |
| `poll_system_time` | `live::start_tests` (live expiry on the store's clock) |
| `event_system_time`, `snap_system_time` | `traits::tests` (expiry on the store's clock) |
| `waker_after_read`, `waker_after_closed_check` | `live::race_tests::given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told` |
| `live_lifecycle_temp` | `live::race_tests::given_a_live_query_being_made_when_the_store_is_closed_then_its_stream_reads_stream_closed` |
| `drift_in_loop` | `lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` |
| `run_ignores_phase` | `lifecycle::tests::given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing` |
| `runtime_before_phase` | `lifecycle::tests::given_a_started_and_then_a_closed_store_when_started_outside_a_runtime_then_the_state_is_named` |

## Wrong implementations that passed in round 2

The round 1 tests check the store's clock only at the sites round 1 named. The other places that
are given the clock's time can still read the system time instead, and no test notices.

### Class (a)

1. `hist_selection_sysnow`: a historical read selects by `OffsetDateTime::now_utc()`, not
   the `now` read from the store's clock. On a store made `with_clock` (public), a historical
   read returns an event its clock says has expired, or hides one it says has not. With
   `with_clock`, M2 is the first slice to give historical reads a clock other than the system's.
   Test that would refuse it: on a `ManualClock` set far from the system time, a historical
   read leaves out an event expired on the store's clock and returns one expired only on the
   system clock.
2. `live_selection_sysnow`: the live `LatestN` window (`start_position`) is counted at the
   system time. On a `ManualClock`, an event expired on the store's clock but not the system's
   is counted among the latest `n`, so the stream starts one event late. This is what an
   author gets who makes `start_position` read the time itself instead of taking `now`.
   Test that would refuse it: live `LatestN(2)` on a `ManualClock` with an event expired on
   that clock only among the latest; the two latest visible events come.
3. `live_selection_new_sysnow` and 4. `hist_selection_new_sysnow`: the `LatestOfSchemaType`
   boundary is resolved at the system time, live and historical respectively. On a
   `ManualClock`, a boundary event that has expired on the store's clock is still taken as the
   boundary, so the read starts at an event it does not deliver and misses the earlier
   boundary. The existing test `given_the_last_boundary_expired_then_the_read_starts_from_the_boundary_before_it`
   uses the system clock.
   Test that would refuse it: that test, live and historical, on a `ManualClock` whose
   last boundary has expired on that clock only.

### Class (b)

5. `next_due_system_instant`: the loop passes `Instant::now()` to `next_due`, not
   `clock.instant()`. With `SystemClock` the two are the same. With a clock that lags real time by
   more than an interval (a manual clock in a test that runs over a minute of real time), the
   next run is scheduled by real time: whole real minutes are counted as passed, and the
   run is put off by that many minutes of the store's clock. The late-wake test passes because
   the `ManualClock` runs ahead of the system instant, never behind it.
   Test that would refuse it: a test clock whose instant starts 10 minutes behind
   `Instant::now()` (`checked_sub`); after the first run at one minute, `requested()[1]` is
   60 s, not 9 min.

### Class (c)

None.

### Passed, no result changes

- `no_abort`, `add_event_last`: as in round 1.
- `next_due_before_run`: the next due time is computed before the run, not after. The result
  differs only when a run lasts over two intervals, and then only by one extra run straight
  after, which finds nothing new to remove.
- `spawn_then_check_runtime`: `phase = Started` moved after the first `sleep`. That is still
  before the spawn, so nothing changes. The variant that sets the phase before the `sleep`
  (`phase_before_first_wait`) is caught.
- `latestn_le`: the live `LatestN` treats exactly `n` matching events as fewer than `n`. Both
  start before the first matching event.
- `wake_now_epoch`: an append wakes on acceptance at the epoch, so an event appended already
  expired wakes its readers. The wake-up is spurious, and the stream finds nothing and waits.

## Every attempt, round 2

| Attempt | Caught by |
|---|---|
| `latestn_off_by_one` | `live::contract_tests::given_a_live_latest_two_that_has_read_its_window_when_five_are_appended_then_each_comes_in_order` |
| `latestn_short_highest` | `live::start_tests::given_fewer_events_than_the_latest_window_when_read_live_then_each_comes_and_then_a_later_one` |
| `live_latestn_all_events` | `live::start_tests::given_events_the_query_leaves_out_among_the_latest_when_read_live_latest_two_then_the_two_it_selects_come` |
| `now_from_beginning` | `live::start_tests::given_appends_racing_the_making_of_a_live_read_from_now_then_none_before_it_and_every_later_one_come` |
| `online_ge` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `online_true` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `opened_at_position` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `live_no_position` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `closed_after_read` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `poll_system_time` | `live::race_tests::given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told` |
| `live_no_to_seq` | `live::start_tests::given_a_live_read_with_an_upper_bound_then_events_above_it_are_not_delivered` |
| `wake_first_only` | `live::race_tests::given_a_waiting_reader_when_a_batch_holds_its_event_between_two_others_then_it_is_woken` |
| `wake_last_only` | `live::race_tests::given_a_waiting_reader_when_a_batch_holds_its_event_between_two_others_then_it_is_woken` |
| `wake_all` | `live::tests::given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once` |
| `no_drop_unregister` | `live::tests::given_two_live_streams_when_one_is_dropped_then_only_the_other_is_registered` |
| `close_no_wake` | `live::race_tests::given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told` |
| `waker_after_read` | `live::race_tests::given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told` |
| `waker_after_closed_check` | `live::race_tests::given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told` |
| `live_lifecycle_temp` | `live::race_tests::given_a_live_query_being_made_when_the_store_is_closed_then_its_stream_reads_stream_closed` |
| `events_after_lt` | `live::tests::given_history_read_in_part_when_events_are_appended_while_it_reads_then_each_is_delivered_once_in_order` |
| `wake_before_commit` | `live::race_tests::given_a_waiting_reader_when_a_batch_holds_its_event_between_two_others_then_it_is_woken` |
| `append_system_time` | `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| `query_system_time` | `query::start_tests::given_events_outside_and_inside_an_interval_when_read_then_only_the_window_is_returned` |
| `event_system_time` | `traits::tests::given_a_store_on_its_own_clock_when_read_by_sequence_then_expiry_is_judged_on_that_clock` |
| `sel_created_gt` | `query::start_tests::given_a_start_at_an_events_creation_time_in_another_zone_when_read_then_it_and_later_events_are_returned` |
| `sel_after_ge` | `live::start_tests::given_a_live_read_after_a_sequence_not_yet_assigned_then_it_starts_once_that_sequence_is_passed` |
| `sel_expired_lt` | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |
| `sel_toseq_lt` | `query::start_tests::given_lower_and_upper_sequence_bounds_when_read_then_the_upper_bound_is_inclusive` |
| `sel_bound_no_within` | `query::latest_schema_tests::given_the_last_boundary_expired_then_the_read_starts_from_the_boundary_before_it` |
| `sel_after_nofilter` | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| `sel_created_nofilter` | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| `close_only_if_started` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| `closed_refusal_notstarted` | `lifecycle::tests::given_an_unstarted_or_a_closed_store_when_a_live_read_is_made_with_each_start_then_every_read_is_refused` |
| `start_phase_before_runtime` | `lifecycle::tests::given_a_runtime_without_its_timer_when_started_then_the_call_fails_and_the_store_is_not_started` |
| `runtime_before_phase` | `lifecycle::tests::given_a_started_and_then_a_closed_store_when_started_outside_a_runtime_then_the_state_is_named` |
| `no_abort` | none (passed) |
| `run_ignores_phase` | `lifecycle::tests::given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing` |
| `no_max1` | `lifecycle::tests::given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick` |
| `skip_late` | `lifecycle::tests::given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick` |
| `drift_in_next_due` | `lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` |
| `drift_in_loop` | `lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` |
| `interval_30s` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `interval_2m` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `erase_system_now` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `starterr_disp` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| `snap_no_expiry` | `traits::tests::given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events_they_accept` |
| `snap_system_time` | `traits::tests::given_a_store_on_its_own_clock_when_a_snapshot_is_built_then_expiry_is_judged_on_that_clock` |
| `snap_no_filters` | `traits::tests::given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events_they_accept` |
| `wait_gt` | `given_the_public_items_then_a_store_appends_reads_streams_erases_and_closes` |
| `wait_always_ok` | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `health_epoch` | `lifecycle::tests::given_a_store_before_start_while_started_and_after_close_then_its_health_is_ok_with_no_reasons` |
| `add_event_last` | none (passed) |
| `refused_once` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| `historical_online` | `traits::tests::given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends` |
| `hist_no_position` | `traits::tests::given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends` |
| `size_hint_none` | `traits::tests::given_a_historical_read_then_it_ends_after_its_last_event_and_says_so` |
| `terminated_refused` | `traits::tests::given_a_refused_read_then_every_poll_yields_the_refusal_and_the_stream_does_not_end` |
| `err_kind_notavail` | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `err_kind_streamclosed` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `err_disp_notavail` | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `err_disp_streamclosed` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `err_disp_notstarted` | `error::tests::given_each_error_then_its_text_and_kind_are_gos` |
| `err_disp_notsupported` | `error::tests::given_each_error_then_its_text_and_kind_are_gos` |
| `first_due_no_interval` | `lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` |
| `first_wait_zero` | `lifecycle::tests::given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed` |
| `first_due_two` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `next_due_before_run` | none (passed) |
| `next_due_system_instant` | none (passed) |
| `wait_full_interval` | `lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` |
| `spawn_then_check_runtime` | none (passed) |
| `latestn_le` | none (passed) |
| `latestn_wrong_now` | `live::start_tests::given_events_the_query_leaves_out_among_the_latest_when_read_live_latest_two_then_the_two_it_selects_come` |
| `live_opened_at_none` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `wake_now_epoch` | none (passed) |
| `ended_pending` | `traits::tests::given_a_historical_read_of_its_last_event_then_it_ends_and_says_so` |
| `terminated_never` | `traits::tests::given_a_historical_read_of_its_last_event_then_it_ends_and_says_so` |
| `live_size_hint` | `traits::tests::given_a_live_read_then_it_is_never_terminated_and_its_debug_names_its_position` |
| `close_keeps_registered` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `live_selection_sysnow` | none (passed) |
| `phase_before_first_wait` | `lifecycle::tests::given_a_runtime_without_its_timer_when_started_then_the_call_fails_and_the_store_is_not_started` |
| `first_due_system_instant` | `lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` |
| `sleep_system_instant` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `live_selection_new_sysnow` | none (passed) |
| `hist_selection_sysnow` | none (passed) |
| `hist_selection_new_sysnow` | none (passed) |

### Diffs of the new attempts and the survivors

#### `first_due_no_interval`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -128,3 +128,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let clock = &self.shared().clock;
-        let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
+        let first_due = clock.instant();
         let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
```

#### `first_wait_zero`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -129,3 +129,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
-        let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
+        let first_wait = clock.sleep(std::time::Duration::ZERO);
         let shared = std::sync::Arc::downgrade(self.shared());
```

#### `first_due_two`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -128,3 +128,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let clock = &self.shared().clock;
-        let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
+        let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL * 2;
         let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
```

#### `next_due_before_run`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -178,2 +178,3 @@ async fn erase_expired_every_interval<C: Clock>(
         };
+        due = next_due(due, shared.clock.instant());
         if !run_if_started(&shared) {
@@ -181,3 +182,2 @@ async fn erase_expired_every_interval<C: Clock>(
         }
-        due = next_due(due, shared.clock.instant());
         wait = shared
```

#### `next_due_system_instant`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -181,3 +181,3 @@ async fn erase_expired_every_interval<C: Clock>(
         }
-        due = next_due(due, shared.clock.instant());
+        due = next_due(due, std::time::Instant::now());
         wait = shared
```

#### `wait_full_interval`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -184,3 +184,3 @@ async fn erase_expired_every_interval<C: Clock>(
             .clock
-            .sleep(due.saturating_duration_since(shared.clock.instant()));
+            .sleep(EXPIRED_ERASURE_INTERVAL);
     }
```

#### `spawn_then_check_runtime`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -129,3 +129,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
-        let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
+        let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL); lifecycle.phase = Phase::Started;
         let shared = std::sync::Arc::downgrade(self.shared());
```

#### `latestn_le`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -118,3 +118,3 @@ fn start_position(
             let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
-            let first = selected.len().checked_sub(latest)?;
+            let first = selected.len().checked_sub(latest).filter(|f| *f > 0)?;
             let first = selected.get(first)?.metadata.seq;
```

#### `latestn_wrong_now`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -116,3 +116,3 @@ fn start_position(
         Start::LatestN(latest) => {
-            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
+            let selected: Vec<&Event> = selection.select(&state.events, time::OffsetDateTime::UNIX_EPOCH).collect();
             let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
```

#### `live_opened_at_none`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -98,3 +98,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
             position,
-            opened_at: state.highest,
+            opened_at: None,
         })
```

#### `wake_now_epoch`

```diff
diff --git a/crates/gotoes-memorystore/src/append.rs b/crates/gotoes-memorystore/src/append.rs
--- a/crates/gotoes-memorystore/src/append.rs
+++ b/crates/gotoes-memorystore/src/append.rs
@@ -74,3 +74,3 @@ impl<C: Clock> MemoryStore<C> {
             .subscribers()
-            .wake(state.events.get(first..).unwrap_or_default(), now);
+            .wake(state.events.get(first..).unwrap_or_default(), time::OffsetDateTime::UNIX_EPOCH);
         Ok(seqs)
```

#### `ended_pending`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -88,3 +88,3 @@ impl<C: Clock> Stream for QueryStream<C> {
             Inner::Live(read) => return read.poll_next(context).map(Some),
-            Inner::Ended => None,
+            Inner::Ended => return Poll::Pending,
         };
```

#### `terminated_never`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -69,3 +69,3 @@ impl<C: Clock> FusedStream for QueryStream<C> {
     fn is_terminated(&self) -> bool {
-        matches!(self.inner, Inner::Ended)
+        false
     }
```

#### `live_size_hint`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -95,3 +95,3 @@ impl<C: Clock> Stream for QueryStream<C> {
         match &self.inner {
-            Inner::Refused(_) | Inner::Live(_) => (0, None),
+            Inner::Refused(_) => (0, None), Inner::Live(_) => (0, Some(0)),
             Inner::Historical(events) => events.size_hint(),
```

#### `close_keeps_registered`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -151,3 +151,3 @@ impl Subscribers {
     pub(crate) fn close_all(&mut self) {
-        for (_, subscription) in self.registered.drain() {
+        for subscription in self.registered.values() {
             subscription.closed.store(true, Ordering::SeqCst);
```

#### `live_selection_sysnow`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -86,3 +86,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         };
-        let position = start_position(&state, &selection, &options.start, now);
+        let position = start_position(&state, &selection, &options.start, time::OffsetDateTime::now_utc());
         let subscription = Arc::new(Subscription {
```

#### `phase_before_first_wait`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -129,2 +129,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
+        lifecycle.phase = Phase::Started;
         let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
```

#### `first_due_system_instant`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -128,3 +128,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let clock = &self.shared().clock;
-        let first_due = clock.instant() + EXPIRED_ERASURE_INTERVAL;
+        let first_due = std::time::Instant::now() + EXPIRED_ERASURE_INTERVAL;
         let first_wait = clock.sleep(EXPIRED_ERASURE_INTERVAL);
```

#### `sleep_system_instant`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -184,3 +184,3 @@ async fn erase_expired_every_interval<C: Clock>(
             .clock
-            .sleep(due.saturating_duration_since(shared.clock.instant()));
+            .sleep(due.saturating_duration_since(std::time::Instant::now()));
     }
```

#### `live_selection_new_sysnow`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -82,3 +82,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let state = shared.read();
-        let selection = match Selection::new(&state, filters, &options.start, options.to_seq, now) {
+        let selection = match Selection::new(&state, filters, &options.start, options.to_seq, time::OffsetDateTime::now_utc()) {
             Ok(selection) => selection,
```

#### `hist_selection_sysnow`

```diff
diff --git a/crates/gotoes-memorystore/src/query.rs b/crates/gotoes-memorystore/src/query.rs
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
@@ -50,3 +50,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let selection = Selection::new(&state, filters, &options.start, options.to_seq, now)?;
-        let selected: Vec<&Event> = selection.select(&state.events, now).collect();
+        let selected: Vec<&Event> = selection.select(&state.events, time::OffsetDateTime::now_utc()).collect();
         let keep = match &options.start {
```

#### `hist_selection_new_sysnow`

```diff
diff --git a/crates/gotoes-memorystore/src/query.rs b/crates/gotoes-memorystore/src/query.rs
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
@@ -49,3 +49,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         refuse_uncommitted(&state, options)?;
-        let selection = Selection::new(&state, filters, &options.start, options.to_seq, now)?;
+        let selection = Selection::new(&state, filters, &options.start, options.to_seq, time::OffsetDateTime::now_utc())?;
         let selected: Vec<&Event> = selection.select(&state.events, now).collect();
```

The round 1 attempts used the same diffs as in round 1, below; they applied unchanged.

## Round 1 (history)

Commit: f6b5d70bdd7f75b72766ce6bbed9980dd39ce444, verdict: fail.

## Round 1 report

Base e162f16. Go reference `gotoesdev/gotoes` d9c89c7. Scope: `crates/gotoes-memorystore`
(`live.rs`, `stream.rs`, `selection.rs`, `lifecycle.rs`, `traits.rs`, `append.rs`,
`error.rs`, and the clock-reading parts of `query.rs` and `store.rs` that the slice changed).

Method: 63 wrong implementations, each applied alone in a worktree at the commit and run with
`timeout 300 cargo nextest run -p gotoes-memorystore --no-fail-fast` (CARGO_BUILD_JOBS=4). The
unmodified commit passes, 175 tests. 48 were caught; 15 passed. Of the 15, two are equivalent (no
result changes), and 13 are class (a) or (b). The verdict is therefore fail.

### Wrong implementations that passed

### Class (a)

1. `latestn_short_highest`: a live `LatestN(n)` stream over fewer than `n` selected events starts
   at the highest sequence, as `Now` does, and delivers none of them. Go's `cursorBeforeLatestN`
   returns 0 when `len(matching) <= n`, so every matching event comes. This is an untested branch
   (the `checked_sub` returning `None`). An application that asks for the last 10 quotes of a new
   delivery gets nothing.
   Test needed: a live `LatestN(3)` over two matching events delivers both, then a later append.
2. `live_latestn_all_events`: the live `LatestN` cut counts every stored event, not the ones the
   query selects, so with a filter, or with expired events among the last `n`, the stream starts too late
   and delivers fewer than `n`. No live `LatestN` test has a filter that leaves events out.
   Test needed: live `LatestN(2)` with a namespace filter, the last stored events alternating
   between that namespace and another; the two latest matching events come, then a later one.
   A second case: an expired event among the last `n` is not counted.
3. `wake_first_only` and 4. `wake_last_only`: an append wakes a stream only when the first (or
   last) event of the batch is one it selects. Go notifies per event. A waiting reader of
   namespace B is not woken by a batch `[A, B]` (or `[B, A]`) and waits until a later append.
   All wake tests append batches of one.
   Test needed: a reader of one namespace, polled to `Pending` with a counting waker, is woken
   by a batch whose only event it selects is in the middle (`[other, mine, other]`), and the
   event then comes.
5. `poll_system_time`: a live stream judges expiry by `OffsetDateTime::now_utc()`, not the
   store's clock. A store made `with_clock` (public) delivers an event its own clock says has
   expired, or hides one it says has not.
   Test needed: on a `ManualClock` set far from the system time, a live stream skips an event
   expired on the store's clock and delivers one that has expired only on the system clock.
6. `event_system_time`: `event_by_seq` judges expiry by the system time, not the store's clock.
   Same fault as 5.
   Test needed: on a `ManualClock`, `event_by_seq` returns `EventNotFound` for an event
   expired on the store's clock, and returns an event whose expiry is past on the system clock
   only.
7. `snap_system_time`: `append_event_from_snapshot` builds its snapshot at the system time, not
   the store's clock. Same fault as 5. The snapshot test uses the system clock, so both agree.
   Test needed: the snapshot test on a `ManualClock`, with an event expired on that clock only.
8. `waker_after_read`: `poll_next` keeps the waker only when it is about to return `Pending`,
   after the read lock is dropped. This is the usual lost wake-up: an append that commits
   between the read and the `wait_with` wakes no one, and the reader waits until the next
   matching append. A reader with a concurrent writer is what applications do.
   Test needed: the window lies between dropping the read lock and `wait_with`, and nothing
   in it calls out, so no deterministic test can open it without a hook in library code. A
   stress test refuses it with high probability: on a multi-thread runtime, a thousand rounds
   of a reader awaiting `next()` under a deadline while a writer task appends one matching
   event once the reader has returned `Pending`; every round must deliver. A correct store never
   fails it.
9. `waker_after_closed_check`: the waker is kept after the `closed` check (still under the
   read lock). Appends cannot slip in (they need the write lock), but `close` takes no state
   lock: a close between the `closed` check and `wait_with` wakes nothing, and the reader
   never sees `StreamClosed`. This is the race at shutdown, when readers are polling.
   Test needed: hold `store.write()` from an in-crate test while another thread polls a
   stream whose waker an append's wake has just taken (it blocks on `shared.read()` after the
   `closed` check); call `store.close()`; release the lock; the stream must yield
   `StreamClosed` within a deadline. A test `Clock` whose `now()` blocks the poller also works and needs no
   timing: the clock's `now()` is called between the `closed` check and the read.
10. `live_lifecycle_temp`: `live()` checks the lifecycle through a temporary guard,
   `shared.lifecycle().live_refusal()`, so the lifecycle lock is released before the stream
   registers. A `close` between the check and `register` drains the set before the stream
   joins it: the stream is never closed and polls `Pending` for ever. Writing the temporary is a
   natural edit. The code comment gives the lock order, but nothing enforces it.
   Test needed: from an in-crate test, hold `store.write()`; on another thread make a live
   query (it passes the lifecycle check and blocks on the state lock); on a third, `close()`;
   release; the new stream must yield `StreamClosed` within a deadline. In the correct code
   `close` waits for the lifecycle lock until the stream has registered. Without a hook this relies on the query
   thread reaching the state lock first. If it does not, both versions pass, so the test never fails a correct store.

### Class (b)

11. `drift_in_loop`: the loop computes the next run as `clock.instant() + INTERVAL` and does
   not call `next_due`. The unit test of `next_due` passes, but the loop no longer uses it, so
   runs drift by each wake's lateness and a late run moves every later one: not Go's ticker,
   and not "at each whole minute after start" as `start` documents. Only the instant of a run
   changes, by the wake's lateness, which no application can observe. Still a careless mistake.
   Test needed: on the `ManualClock`, advance 90 s after start (a late wake), then check
   `clock.requested()` shows the next sleep is 30 s, or that an event that becomes erasable
   at 1 m 45 s is removed after a further 30 s.
12. `run_ignores_phase`: `run_if_started` drops its phase check, so the loop relies on `abort`.
   On a multi-thread runtime a run that has woken and waits for the lifecycle lock while
   `close` holds it continues after `close` returns (abort takes effect only at the next
   `.await`), against "none starts after `close` has returned". The only effect is that events
   already hidden from reads are removed and their idempotency keys freed. That happens only when
   `close` lands on the instant of a run.
   Test needed: in-crate, on a multi-thread runtime, take the lifecycle guard, advance the
   `ManualClock` a minute so that the loop wakes and blocks on the lock, set the phase to
   `Closed` through the guard (as `close` does) and abort, release, then check that the
   expired event is still stored.
13. `runtime_before_phase`: `start` checks for a Tokio runtime before the phase, so `start`
   outside a runtime on a store already started or closed returns `NoRuntime` instead of
   `AlreadyStarted`/`Closed`. The doc lists the three errors without a precedence, but Go
   checks the state first and has no runtime condition. The error changes only for a second `start`
   called from outside a runtime.
   Test needed: start a store inside a runtime, then call `start` from a plain thread and
   expect `AlreadyStarted`; close it and expect `Closed` from the plain thread.

### Class (c)

None.

### Equivalent: passed, but no result changes

- `no_abort`: `close` does not abort the loop's task. The task wakes at its next minute, finds
  the phase `Closed` and returns; it holds only a `Weak`. Nothing an application reads changes.
  No test is needed.
- `add_event_last`: `add_event` takes the last of the sequences, not the first. The batch has
  one event, so the two are the same.

### Every attempt

| Attempt | Caught by |
|---|---|
| `latestn_off_by_one` | `live::contract_tests::given_a_live_latest_two_that_has_read_its_window_when_five_are_appended_then_each_comes_in_order` |
| `latestn_short_highest` | none (passed) |
| `live_latestn_all_events` | none (passed) |
| `now_from_beginning` | none (passed) |
| `online_ge` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `online_true` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `opened_at_position` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `live_no_position` | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `closed_after_read` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `poll_system_time` | none (passed) |
| `live_no_to_seq` | `live::start_tests::given_a_live_read_with_an_upper_bound_then_events_above_it_are_not_delivered` |
| `wake_first_only` | none (passed) |
| `wake_last_only` | none (passed) |
| `wake_all` | `live::tests::given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once` |
| `no_drop_unregister` | `live::tests::given_two_live_streams_when_one_is_dropped_then_only_the_other_is_registered` |
| `close_no_wake` | `live::tests::given_a_reader_waiting_when_the_store_is_closed_then_it_is_woken` |
| `waker_after_read` | none (passed) |
| `waker_after_closed_check` | none (passed) |
| `live_lifecycle_temp` | none (passed) |
| `events_after_lt` | `live::contract_tests::given_many_events_a_filter_leaves_out_between_matching_ones_then_the_matching_ones_come_in_order` |
| `wake_before_commit` | `live::tests::given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once` |
| `append_system_time` | `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| `query_system_time` | `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| `event_system_time` | none (passed) |
| `sel_created_gt` | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| `sel_after_ge` | `query::start_tests::given_lower_and_upper_sequence_bounds_when_read_then_the_upper_bound_is_inclusive` |
| `sel_expired_lt` | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |
| `sel_toseq_lt` | `query::latest_schema_tests::given_an_upper_bound_below_the_last_boundary_then_the_read_starts_from_the_last_boundary_within_it` |
| `sel_bound_no_within` | `query::latest_schema_tests::given_an_upper_bound_below_the_last_boundary_then_the_read_starts_from_the_last_boundary_within_it` |
| `sel_after_nofilter` | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| `sel_created_nofilter` | `query::start_tests::given_an_interval_start_and_a_filter_when_read_then_only_events_in_the_window_the_filter_accepts_are_returned` |
| `close_only_if_started` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| `closed_refusal_notstarted` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| `start_phase_before_runtime` | `lifecycle::tests::given_no_runtime_when_started_then_it_is_refused_and_the_store_is_not_started` |
| `runtime_before_phase` | none (passed) |
| `no_abort` | none (passed) |
| `run_ignores_phase` | none (passed) |
| `no_max1` | `lifecycle::tests::given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick` |
| `skip_late` | `lifecycle::tests::given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick` |
| `drift_in_next_due` | `lifecycle::tests::given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick` |
| `drift_in_loop` | none (passed) |
| `interval_30s` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `interval_2m` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `erase_system_now` | `lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` |
| `starterr_disp` | `lifecycle::tests::given_each_state_when_started_or_closed_then_go_s_transitions_hold` |
| `snap_no_expiry` | `traits::tests::given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events_they_accept` |
| `snap_system_time` | none (passed) |
| `snap_no_filters` | `traits::tests::given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events_they_accept` |
| `wait_gt` | `given_the_public_items_then_a_store_appends_reads_streams_erases_and_closes` |
| `wait_always_ok` | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `health_epoch` | `lifecycle::tests::given_a_store_before_start_while_started_and_after_close_then_its_health_is_ok_with_no_reasons` |
| `add_event_last` | none (passed) |
| `refused_once` | `lifecycle::tests::given_no_runtime_when_started_then_it_is_refused_and_the_store_is_not_started` |
| `historical_online` | `traits::tests::given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends` |
| `hist_no_position` | `traits::tests::given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends` |
| `size_hint_none` | `traits::tests::given_a_historical_read_then_it_ends_after_its_last_event_and_says_so` |
| `terminated_refused` | `traits::tests::given_a_refused_read_then_every_poll_yields_the_refusal_and_the_stream_does_not_end` |
| `err_kind_notavail` | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `err_kind_streamclosed` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `err_disp_notavail` | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` |
| `err_disp_streamclosed` | `lifecycle::tests::given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed` |
| `err_disp_notstarted` | `error::tests::given_each_error_then_its_text_and_kind_are_gos` |
| `err_disp_notsupported` | `error::tests::given_each_error_then_its_text_and_kind_are_gos` |

### Diffs

### `latestn_off_by_one`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -118,3 +118,3 @@ fn start_position(
             let first = selected.get(first)?.metadata.seq;
-            Seq::try_from(first.get() - 1).ok()
+            Some(first)
         }
```

### `latestn_short_highest`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -116,3 +116,3 @@ fn start_position(
             let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
-            let first = selected.len().checked_sub(latest)?;
+            let Some(first) = selected.len().checked_sub(latest) else { return state.highest; };
             let first = selected.get(first)?.metadata.seq;
```

### `live_latestn_all_events`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -114,3 +114,3 @@ fn start_position(
         Start::LatestN(latest) => {
-            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
+            let selected: Vec<&Event> = state.events.iter().collect();
             let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
```

### `now_from_beginning`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -112,3 +112,3 @@ fn start_position(
     match start {
-        Start::Now => state.highest,
+        Start::Now => None,
         Start::LatestN(latest) => {
```

### `online_ge`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -210,3 +210,3 @@ impl<C: Clock> LiveRead<C> {
         let state = StreamState::default()
-            .with_online(Some(seq) > self.opened_at)
+            .with_online(Some(seq) >= self.opened_at)
             .with_position(StreamPosition::default().with_seq(seq));
```

### `online_true`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -210,3 +210,3 @@ impl<C: Clock> LiveRead<C> {
         let state = StreamState::default()
-            .with_online(Some(seq) > self.opened_at)
+            .with_online(true)
             .with_position(StreamPosition::default().with_seq(seq));
```

### `opened_at_position`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -96,3 +96,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
             position,
-            opened_at: state.highest,
+            opened_at: position,
         })
```

### `live_no_position`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -211,3 +211,3 @@ impl<C: Clock> LiveRead<C> {
             .with_online(Some(seq) > self.opened_at)
-            .with_position(StreamPosition::default().with_seq(seq));
+            ;
         Poll::Ready(Ok(StreamEvent {
```

### `closed_after_read`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -195,5 +195,2 @@ impl<C: Clock> LiveRead<C> {
         self.subscription.wait_with(context.waker());
-        if self.subscription.closed.load(Ordering::SeqCst) {
-            return Poll::Ready(Err(Error::StreamClosed));
-        }
         let now = self.shared.clock.now();
@@ -205,2 +202,3 @@ impl<C: Clock> LiveRead<C> {
         let Some(event) = next else {
+            if self.subscription.closed.load(Ordering::SeqCst) { return Poll::Ready(Err(Error::StreamClosed)); }
             return Poll::Pending;
```

### `poll_system_time`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -198,3 +198,3 @@ impl<C: Clock> LiveRead<C> {
         }
-        let now = self.shared.clock.now();
+        let now = time::OffsetDateTime::now_utc();
         let state = self.shared.read();
```

### `live_no_to_seq`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -80,3 +80,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let state = shared.read();
-        let selection = match Selection::new(&state, filters, &options.start, options.to_seq, now) {
+        let selection = match Selection::new(&state, filters, &options.start, None, now) {
             Ok(selection) => selection,
```

### `wake_first_only`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -137,5 +137,3 @@ impl Subscribers {
         for subscription in self.registered.values() {
-            if appended
-                .iter()
-                .any(|event| subscription.selection.accepts(event, now))
+            if appended.first().is_some_and(|event| subscription.selection.accepts(event, now))
             {
```

### `wake_last_only`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -137,5 +137,3 @@ impl Subscribers {
         for subscription in self.registered.values() {
-            if appended
-                .iter()
-                .any(|event| subscription.selection.accepts(event, now))
+            if appended.last().is_some_and(|event| subscription.selection.accepts(event, now))
             {
```

### `wake_all`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -137,5 +137,3 @@ impl Subscribers {
         for subscription in self.registered.values() {
-            if appended
-                .iter()
-                .any(|event| subscription.selection.accepts(event, now))
+            if !appended.is_empty()
             {
```

### `no_drop_unregister`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -231,3 +231,3 @@ impl<C> Drop for LiveRead<C> {
     fn drop(&mut self) {
-        self.shared.subscribers().registered.remove(&self.id);
+        let _ = self.id;
     }
```

### `close_no_wake`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -151,3 +151,2 @@ impl Subscribers {
             subscription.closed.store(true, Ordering::SeqCst);
-            subscription.wake();
         }
```

### `waker_after_read`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -194,3 +194,2 @@ impl<C: Clock> LiveRead<C> {
         // append after them wakes this poll's task.
-        self.subscription.wait_with(context.waker());
         if self.subscription.closed.load(Ordering::SeqCst) {
@@ -205,2 +204,4 @@ impl<C: Clock> LiveRead<C> {
         let Some(event) = next else {
+            drop(state);
+            self.subscription.wait_with(context.waker());
             return Poll::Pending;
```

### `waker_after_closed_check`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -194,3 +194,2 @@ impl<C: Clock> LiveRead<C> {
         // append after them wakes this poll's task.
-        self.subscription.wait_with(context.waker());
         if self.subscription.closed.load(Ordering::SeqCst) {
@@ -205,2 +204,3 @@ impl<C: Clock> LiveRead<C> {
         let Some(event) = next else {
+            self.subscription.wait_with(context.waker());
             return Poll::Pending;
```

### `live_lifecycle_temp`

```diff
diff --git a/crates/gotoes-memorystore/src/live.rs b/crates/gotoes-memorystore/src/live.rs
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -75,4 +75,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         // Lock order, everywhere: lifecycle, state, subscribers.
-        let lifecycle = shared.lifecycle();
-        if let Err(refusal) = lifecycle.live_refusal() {
+        if let Err(refusal) = shared.lifecycle().live_refusal() {
             return QueryStream::refused(refusal);
```

### `events_after_lt`

```diff
diff --git a/crates/gotoes-memorystore/src/store.rs b/crates/gotoes-memorystore/src/store.rs
--- a/crates/gotoes-memorystore/src/store.rs
+++ b/crates/gotoes-memorystore/src/store.rs
@@ -114,3 +114,3 @@ impl State {
             .events
-            .partition_point(|event| Some(event.metadata.seq) <= after);
+            .partition_point(|event| Some(event.metadata.seq) < after);
         self.events.get(start..).unwrap_or_default()
```

### `wake_before_commit`

```diff
diff --git a/crates/gotoes-memorystore/src/append.rs b/crates/gotoes-memorystore/src/append.rs
--- a/crates/gotoes-memorystore/src/append.rs
+++ b/crates/gotoes-memorystore/src/append.rs
@@ -71,6 +71,4 @@ impl<C: Clock> MemoryStore<C> {
         let first = state.events.len();
+        shared.subscribers().wake(state.events.get(first..).unwrap_or_default(), now);
         let seqs = commit(&mut state, accepted);
-        shared
-            .subscribers()
-            .wake(state.events.get(first..).unwrap_or_default(), now);
         Ok(seqs)
```

### `append_system_time`

```diff
diff --git a/crates/gotoes-memorystore/src/append.rs b/crates/gotoes-memorystore/src/append.rs
--- a/crates/gotoes-memorystore/src/append.rs
+++ b/crates/gotoes-memorystore/src/append.rs
@@ -63,3 +63,3 @@ impl<C: Clock> MemoryStore<C> {
         let mut state = shared.write();
-        let now = shared.clock.now();
+        let now = time::OffsetDateTime::now_utc();
         let mut accepting = Batch::new(&state, now);
```

### `query_system_time`

```diff
diff --git a/crates/gotoes-memorystore/src/query.rs b/crates/gotoes-memorystore/src/query.rs
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
@@ -23,3 +23,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
     pub(crate) fn query(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
-        let now = self.shared().clock.now();
+        let now = time::OffsetDateTime::now_utc();
         let options = options.resolve_time_start(now);
```

### `event_system_time`

```diff
diff --git a/crates/gotoes-memorystore/src/query.rs b/crates/gotoes-memorystore/src/query.rs
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
@@ -62,3 +62,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
     pub(crate) fn event(&self, seq: Seq) -> Result<Event, Error> {
-        let now = self.shared().clock.now();
+        let now = time::OffsetDateTime::now_utc();
         let state = self.read();
```

### `sel_created_gt`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -90,3 +90,3 @@ impl Selection {
             Rule::CreatedFrom(from) => {
-                metadata.created >= *from && matches_filters(metadata, &self.filters)
+                metadata.created > *from && matches_filters(metadata, &self.filters)
             }
```

### `sel_after_ge`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -88,3 +88,3 @@ impl Selection {
             Rule::Filters => matches_filters(metadata, &self.filters),
-            Rule::After(after) => metadata.seq > *after && matches_filters(metadata, &self.filters),
+            Rule::After(after) => metadata.seq >= *after && matches_filters(metadata, &self.filters),
             Rule::CreatedFrom(from) => {
```

### `sel_expired_lt`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -120,3 +120,3 @@ pub(crate) fn expired(event: &Event, now: OffsetDateTime) -> bool {
         .and_then(|erasure| erasure.expires_at)
-        .is_some_and(|expires_at| expires_at <= now)
+        .is_some_and(|expires_at| expires_at < now)
 }
```

### `sel_toseq_lt`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -109,3 +109,3 @@ impl Selection {
 pub(crate) fn within(event: &Event, to_seq: Option<Seq>, now: OffsetDateTime) -> bool {
-    !expired(event, now) && to_seq.is_none_or(|to_seq| event.metadata.seq <= to_seq)
+    !expired(event, now) && to_seq.is_none_or(|to_seq| event.metadata.seq < to_seq)
 }
```

### `sel_bound_no_within`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -82,3 +82,3 @@ impl Selection {
     pub(crate) fn accepts(&self, event: &Event, now: OffsetDateTime) -> bool {
-        if !within(event, self.to_seq, now) {
+        if !matches!(self.rule, Rule::Boundaries(_)) && !within(event, self.to_seq, now) {
             return false;
```

### `sel_after_nofilter`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -88,3 +88,3 @@ impl Selection {
             Rule::Filters => matches_filters(metadata, &self.filters),
-            Rule::After(after) => metadata.seq > *after && matches_filters(metadata, &self.filters),
+            Rule::After(after) => metadata.seq > *after,
             Rule::CreatedFrom(from) => {
```

### `sel_created_nofilter`

```diff
diff --git a/crates/gotoes-memorystore/src/selection.rs b/crates/gotoes-memorystore/src/selection.rs
--- a/crates/gotoes-memorystore/src/selection.rs
+++ b/crates/gotoes-memorystore/src/selection.rs
@@ -90,3 +90,3 @@ impl Selection {
             Rule::CreatedFrom(from) => {
-                metadata.created >= *from && matches_filters(metadata, &self.filters)
+                metadata.created >= *from
             }
```

### `close_only_if_started`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -143,3 +143,3 @@ impl<C> MemoryStore<C> {
         let mut lifecycle = shared.lifecycle();
-        lifecycle.phase = Phase::Closed;
+        if lifecycle.phase == Phase::Started { lifecycle.phase = Phase::Closed; }
         if let Some(erasure) = lifecycle.erasure.take() {
```

### `closed_refusal_notstarted`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -94,3 +94,3 @@ impl Lifecycle {
             Phase::Started => Ok(()),
-            Phase::Closed => Err(Error::StoreClosed),
+            Phase::Closed => Err(Error::StoreNotStarted),
         }
```

### `start_phase_before_runtime`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -122,2 +122,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         }
+        lifecycle.phase = Phase::Started;
         let runtime = Handle::try_current().map_err(|_| StartError::NoRuntime)?;
```

### `runtime_before_phase`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -117,2 +117,3 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let mut lifecycle = self.shared().lifecycle();
+        let runtime = Handle::try_current().map_err(|_| StartError::NoRuntime)?;
         match lifecycle.phase {
@@ -122,3 +123,2 @@ impl<C: Clock + 'static> MemoryStore<C> {
         }
-        let runtime = Handle::try_current().map_err(|_| StartError::NoRuntime)?;
         let started = self.shared().clock.instant();
```

### `no_abort`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -145,3 +145,3 @@ impl<C> MemoryStore<C> {
         if let Some(erasure) = lifecycle.erasure.take() {
-            erasure.abort();
+            let _ = erasure;
         }
```

### `run_ignores_phase`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -194,3 +194,3 @@ fn run_if_started<C: Clock>(shared: &Shared<C>) -> bool {
     let lifecycle = shared.lifecycle();
-    if lifecycle.phase != Phase::Started {
+    if false {
         return false;
```

### `no_max1`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -187,3 +187,3 @@ fn next_due(due: Instant, now: Instant) -> Instant {
         now.saturating_duration_since(due).as_nanos() / EXPIRED_ERASURE_INTERVAL.as_nanos();
-    let passed = u32::try_from(passed.max(1)).unwrap_or(u32::MAX);
+    let passed = u32::try_from(passed).unwrap_or(u32::MAX);
     due + EXPIRED_ERASURE_INTERVAL.saturating_mul(passed)
```

### `skip_late`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -187,3 +187,3 @@ fn next_due(due: Instant, now: Instant) -> Instant {
         now.saturating_duration_since(due).as_nanos() / EXPIRED_ERASURE_INTERVAL.as_nanos();
-    let passed = u32::try_from(passed.max(1)).unwrap_or(u32::MAX);
+    let passed = u32::try_from(passed + 1).unwrap_or(u32::MAX);
     due + EXPIRED_ERASURE_INTERVAL.saturating_mul(passed)
```

### `drift_in_next_due`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -188,3 +188,3 @@ fn next_due(due: Instant, now: Instant) -> Instant {
     let passed = u32::try_from(passed.max(1)).unwrap_or(u32::MAX);
-    due + EXPIRED_ERASURE_INTERVAL.saturating_mul(passed)
+    now + EXPIRED_ERASURE_INTERVAL
 }
```

### `drift_in_loop`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -164,3 +164,3 @@ async fn erase_expired_every_interval<C: Clock>(shared: Weak<Shared<C>>, started
         let Some(sleep) = shared.upgrade().map(|shared| {
-            due = next_due(due, shared.clock.instant());
+            due = shared.clock.instant() + EXPIRED_ERASURE_INTERVAL;
             shared
```

### `interval_30s`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -22,3 +22,3 @@ mod tests;
 /// Go: `store.ExpiredErasureInterval`, which its comment says was chosen.
-const EXPIRED_ERASURE_INTERVAL: Duration = Duration::from_mins(1);
+const EXPIRED_ERASURE_INTERVAL: Duration = Duration::from_secs(30);
 
```

### `interval_2m`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -22,3 +22,3 @@ mod tests;
 /// Go: `store.ExpiredErasureInterval`, which its comment says was chosen.
-const EXPIRED_ERASURE_INTERVAL: Duration = Duration::from_mins(1);
+const EXPIRED_ERASURE_INTERVAL: Duration = Duration::from_mins(2);
 
```

### `erase_system_now`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -197,3 +197,3 @@ fn run_if_started<C: Clock>(shared: &Shared<C>) -> bool {
     }
-    crate::erasure::erase_expired_at(&mut shared.write(), shared.clock.now());
+    crate::erasure::erase_expired_at(&mut shared.write(), time::OffsetDateTime::now_utc());
     true
```

### `starterr_disp`

```diff
diff --git a/crates/gotoes-memorystore/src/lifecycle.rs b/crates/gotoes-memorystore/src/lifecycle.rs
--- a/crates/gotoes-memorystore/src/lifecycle.rs
+++ b/crates/gotoes-memorystore/src/lifecycle.rs
@@ -77,3 +77,3 @@ impl fmt::Display for StartError {
             Self::AlreadyStarted => "memorystore: store already started",
-            Self::Closed => "memorystore: store closed; a closed store cannot be started",
+            Self::Closed => "memorystore: store closed",
             Self::NoRuntime => {
```

### `snap_no_expiry`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -157,3 +157,3 @@ impl<C: Clock> MemoryStore<C> {
     fn snapshot(&self, filters: Vec<Filter>) -> Vec<Event> {
-        let now = self.shared().clock.now();
+        let now = time::OffsetDateTime::UNIX_EPOCH;
         let selection = Selection::filters_only(filters);
```

### `snap_system_time`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -157,3 +157,3 @@ impl<C: Clock> MemoryStore<C> {
     fn snapshot(&self, filters: Vec<Filter>) -> Vec<Event> {
-        let now = self.shared().clock.now();
+        let now = time::OffsetDateTime::now_utc();
         let selection = Selection::filters_only(filters);
```

### `snap_no_filters`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -158,3 +158,3 @@ impl<C: Clock> MemoryStore<C> {
         let now = self.shared().clock.now();
-        let selection = Selection::filters_only(filters);
+        let selection = Selection::filters_only(Vec::new());
         let state = self.read();
```

### `wait_gt`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -115,3 +115,3 @@ impl<C: Clock + 'static> EventStore for MemoryStore<C> {
     async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
-        if self.read().highest >= Some(seq) {
+        if self.read().highest > Some(seq) {
             Ok(())
```

### `wait_always_ok`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -115,3 +115,3 @@ impl<C: Clock + 'static> EventStore for MemoryStore<C> {
     async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
-        if self.read().highest >= Some(seq) {
+        if true {
             Ok(())
```

### `health_epoch`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -185,3 +185,3 @@ impl<C: Clock> HealthReporter for MemoryStore<C> {
     fn health(&self) -> Health {
-        Health::new(HealthState::Ok, Vec::new(), datetime!(0001-01-01 00:00 UTC))
+        Health::new(HealthState::Ok, Vec::new(), time::OffsetDateTime::UNIX_EPOCH)
     }
```

### `add_event_last`

```diff
diff --git a/crates/gotoes-memorystore/src/traits.rs b/crates/gotoes-memorystore/src/traits.rs
--- a/crates/gotoes-memorystore/src/traits.rs
+++ b/crates/gotoes-memorystore/src/traits.rs
@@ -41,3 +41,3 @@ impl<C: Clock + 'static> EventStore for MemoryStore<C> {
         // cannot follow, and is read as no sequence left to give.
-        seqs.into_iter().next().ok_or(Error::SequencesExhausted)
+        seqs.into_iter().last().ok_or(Error::SequencesExhausted)
     }
```

### `refused_once`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -79,3 +79,3 @@ impl<C: Clock> Stream for QueryStream<C> {
         let item = match inner {
-            Inner::Refused(refusal) => Some(Err(refusal.clone())),
+            Inner::Refused(refusal) => { let r = refusal.clone(); *inner = Inner::Ended; Some(Err(r)) }
             Inner::Historical(events) => {
```

### `historical_online`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -107,3 +107,3 @@ fn offline(event: Event) -> StreamEvent {
         event,
-        state: StreamState::default().with_position(position),
+        state: StreamState::default().with_online(true).with_position(position),
     }
```

### `hist_no_position`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -107,3 +107,3 @@ fn offline(event: Event) -> StreamEvent {
         event,
-        state: StreamState::default().with_position(position),
+        state: { let _ = position; StreamState::default() },
     }
```

### `size_hint_none`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -96,3 +96,3 @@ impl<C: Clock> Stream for QueryStream<C> {
             Inner::Refused(_) | Inner::Live(_) => (0, None),
-            Inner::Historical(events) => events.size_hint(),
+            Inner::Historical(_) => (0, None),
             Inner::Ended => (0, Some(0)),
```

### `terminated_refused`

```diff
diff --git a/crates/gotoes-memorystore/src/stream.rs b/crates/gotoes-memorystore/src/stream.rs
--- a/crates/gotoes-memorystore/src/stream.rs
+++ b/crates/gotoes-memorystore/src/stream.rs
@@ -69,3 +69,3 @@ impl<C: Clock> FusedStream for QueryStream<C> {
     fn is_terminated(&self) -> bool {
-        matches!(self.inner, Inner::Ended)
+        matches!(self.inner, Inner::Ended | Inner::Refused(_))
     }
```

### `err_kind_notavail`

```diff
diff --git a/crates/gotoes-memorystore/src/error.rs b/crates/gotoes-memorystore/src/error.rs
--- a/crates/gotoes-memorystore/src/error.rs
+++ b/crates/gotoes-memorystore/src/error.rs
@@ -203,5 +203,4 @@ impl StoreError for Error {
             Self::NotSupported { .. } => StoreErrorKind::NotSupported,
-            Self::PatchedData { .. }
-            | Self::SequenceNotAvailable { .. }
-            | Self::SequencesExhausted => StoreErrorKind::Other,
+            Self::SequenceNotAvailable { .. } => StoreErrorKind::SequenceNotCommitted,
+            Self::PatchedData { .. } | Self::SequencesExhausted => StoreErrorKind::Other,
         }
```

### `err_kind_streamclosed`

```diff
diff --git a/crates/gotoes-memorystore/src/error.rs b/crates/gotoes-memorystore/src/error.rs
--- a/crates/gotoes-memorystore/src/error.rs
+++ b/crates/gotoes-memorystore/src/error.rs
@@ -201,3 +201,3 @@ impl StoreError for Error {
             Self::StoreClosed => StoreErrorKind::StoreClosed,
-            Self::StreamClosed => StoreErrorKind::StreamClosed,
+            Self::StreamClosed => StoreErrorKind::StoreClosed,
             Self::NotSupported { .. } => StoreErrorKind::NotSupported,
```

### `err_disp_notavail`

```diff
diff --git a/crates/gotoes-memorystore/src/error.rs b/crates/gotoes-memorystore/src/error.rs
--- a/crates/gotoes-memorystore/src/error.rs
+++ b/crates/gotoes-memorystore/src/error.rs
@@ -160,3 +160,3 @@ impl fmt::Display for Error {
             Self::SequenceNotAvailable { seq } => {
-                write!(formatter, "sequence {seq} not yet available")
+                write!(formatter, "sequence {seq} not available")
             }
```

### `err_disp_streamclosed`

```diff
diff --git a/crates/gotoes-memorystore/src/error.rs b/crates/gotoes-memorystore/src/error.rs
--- a/crates/gotoes-memorystore/src/error.rs
+++ b/crates/gotoes-memorystore/src/error.rs
@@ -164,3 +164,3 @@ impl fmt::Display for Error {
             Self::StoreClosed => formatter.write_str("store closed"),
-            Self::StreamClosed => formatter.write_str("stream closed"),
+            Self::StreamClosed => formatter.write_str("store closed"),
             Self::NotSupported { operation } => write!(formatter, "{operation} is not supported"),
```

### `err_disp_notstarted`

```diff
diff --git a/crates/gotoes-memorystore/src/error.rs b/crates/gotoes-memorystore/src/error.rs
--- a/crates/gotoes-memorystore/src/error.rs
+++ b/crates/gotoes-memorystore/src/error.rs
@@ -162,3 +162,3 @@ impl fmt::Display for Error {
             }
-            Self::StoreNotStarted => formatter.write_str("store not started"),
+            Self::StoreNotStarted => formatter.write_str("store not yet started"),
             Self::StoreClosed => formatter.write_str("store closed"),
```

### `err_disp_notsupported`

```diff
diff --git a/crates/gotoes-memorystore/src/error.rs b/crates/gotoes-memorystore/src/error.rs
--- a/crates/gotoes-memorystore/src/error.rs
+++ b/crates/gotoes-memorystore/src/error.rs
@@ -165,3 +165,3 @@ impl fmt::Display for Error {
             Self::StreamClosed => formatter.write_str("stream closed"),
-            Self::NotSupported { operation } => write!(formatter, "{operation} is not supported"),
+            Self::NotSupported { operation } => write!(formatter, "not supported"),
         }
```


# Entries for TIDY.md

1. `reviews/M2/adversary.md`, class (a): `hist_selection_sysnow`. A historical read can judge
   expiry by the system time and not the store's clock. Test that would refuse it: a
   historical read on a `ManualClock` set far from the system time leaves out an event
   expired on that clock and returns one expired only on the system clock.
2. `reviews/M2/adversary.md`, class (a): `live_selection_sysnow`. The live `LatestN` window
   can be counted at the system time. Test that would refuse it: live `LatestN(2)` on a
   `ManualClock` with an event expired on that clock only among the latest; the two latest
   visible events come.
3. `reviews/M2/adversary.md`, class (a): `live_selection_new_sysnow`. A live
   `LatestOfSchemaType` boundary can be resolved at the system time. Test that would refuse
   it: a live read on a `ManualClock` whose last boundary event has expired on that clock
   only starts from the boundary before it.
4. `reviews/M2/adversary.md`, class (a): `hist_selection_new_sysnow`. The same fault as 3,
   for the historical read. Test that would refuse it:
   `given_the_last_boundary_expired_then_the_read_starts_from_the_boundary_before_it` on a
   `ManualClock` whose boundary has expired on that clock only.
5. `reviews/M2/adversary.md`, class (b): `next_due_system_instant`. The erasure loop can
   schedule by `Instant::now()` and not `clock.instant()`. Test that would refuse it: a test
   clock whose instant starts 10 minutes behind `Instant::now()`; after the first run the next
   requested sleep is 60 s.
