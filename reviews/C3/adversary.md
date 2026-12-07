Commit: a55275fe237283c5dc9e095b0e7b3833541d246a
Verdict: pass

# Adversary review, slice C3, round 2

Reviewed a55275f against round 1's commit 54fea90 (base 2da75c8; Go
reference d9c89c7). I applied each variant in a scratch worktree and ran
it with `cargo nextest run -p gotoes-server --no-fail-fast`, or with
`-p gotoes-dev-server` for the dev server. Before any variant, all 445
tests across gotoes-server, gotoes-authorise and gotoes-dev-server pass.

No variant of class (a) or (b) passed. Four variants passed. None of
them fails the slice: one is refused by the gate's lint, two change no
result for any input, and one is a bound beyond every size the tests use.
They are listed under "Variants that passed".

## Round 1 survivors, checked again

| # | Variant (round 1) | Now caught by |
|---|---|---|
| 1 | a store error closes the stream as `StreamEnded` | `close_reason_tests::given_the_stores_stream_errs_then_the_connection_closes_as_stream_error` |
| 2 | the end of the store's stream closes as `StreamError` | `close_reason_tests::given_the_stores_stream_ends_then_the_connection_closes_as_stream_ended` |
| 3 | an unwritable event closes as `StreamError` | `close_reason_tests::given_an_event_that_cannot_be_written_then_the_connection_closes_as_marshal_error` |
| 4 | `Server::changed` sets `observer: None` | `close_reason_tests::given_an_observer_when_the_other_settings_are_given_after_it_then_it_is_kept` |
| 5 | `Drop` puts the write timeout ahead of the maximum duration | `close_reason_tests::given_a_write_timeout_after_the_maximum_duration_then_the_connection_closes_as_maximum_duration` |
| 6 | the newest kept event is taken as the first one kept | `stream::authorised_tests::given_a_filter_map_that_keeps_two_events_when_starting_from_now_then_the_start_frame_is_the_newer` |
| 7 | `record` without the `retain` | `write_timeout::tests::given_records_when_one_is_made_then_those_older_than_the_kept_time_are_removed` |
| 8 | `retain` with the comparison inverted | the test of 7, and `given_records_when_taking_then_only_the_tasks_own_young_record_is_found_and_only_once` |
| 9 | the dev server without the write-timeout listener | refused by the gate, not by a test: see variant A below |
| 10 | `poll_shutdown` without the deadline | `write_timeout::tests::given_a_shutdown_that_cannot_complete_then_it_fails_with_timed_out_once_the_timeout_passes` (killed by its 10 s timeout) |
| 11 | `Visible` keeps its store stream after a filter/map error | still passes; no result changes (variant C below) |

## New variants against the changed code, all refused

| Variant | Caught by |
|---|---|
| `Drop` calls `take_timed_out()` only in the `WriteTimeout` branch (as in round 1) | `close_reason_tests::given_a_write_timeout_after_the_maximum_duration_...` (`!left`) |
| `retain` keeps a record exactly `KEPT_FOR` old (`<=`) | `given_records_when_one_is_made_then_those_older_than_the_kept_time_are_removed` |
| `take` without the age check | `given_records_when_taking_then_only_the_tasks_own_young_record_is_found_and_only_once` |
| `take` accepts a record exactly `KEPT_FOR` old (`<=`) | same |
| `newest` without the `all_read` stop | `stream::authorised_tests::given_a_filter_map_that_keeps_nothing_when_starting_from_now_then_the_reads_stop_once_all_is_read` |
| a heartbeat not reported to the observer (after the `hand` to `sent` change) | `hardening_tests::given_an_observer_when_an_event_a_heartbeat_and_the_lifetime_pass_then_each_is_observed_in_order` |

## Variants that passed

### A. The dev server does not call `listen`: refused by the gate, not by a test

```diff
     report(&format!("gotoes-dev-server: listening on http://{bound}"));
-    let listener = listen(&server, listener);
     match axum::serve(listener, server.into_router()).await {
```

The dev server's 10 tests pass. With the call gone, `listen` is used only
by its test, so `cargo clippy --workspace --all-targets -- -D warnings`
reports "function `listen` is never used", and `scripts/check` refuses
the commit. To pass the gate, the variant would also need `listen`
marked `expect(dead_code)`, or used in some other way while `main`
serves the plain listener. That takes intent, so the variant is class
(c). A test that would refuse it would have to start the binary and
check that a client that stops reading is disconnected, which means
waiting out the 10 s default write timeout.

### B. Without an observer, `Drop` leaves the record — no result changes

```diff
-        let timed_out = take_timed_out();
         if self.observing.is_none() {
             return;
         }
+        let timed_out = take_timed_out();
```

No test caught it. A record left behind is removed by the next `record`
once it is `KEPT_FOR` old. `take` ignores a record of that age, so no
result changes for any input, and the list stays bounded. Test that
would refuse it: drop a stream response that has no observer in a task
that has just timed out a write, then assert that `take_timed_out()` in
that task returns `false`.

### C. `Visible` keeps its store stream after a filter/map error — no result changes

```diff
             Err(error) => {
-                self.events = None;
```

This is round 1's variant 11, unchanged. Every user of `Visible` stops
polling at the first error and drops the stream, so no response or
observation changes. Test that would refuse it: in `visible/tests.rs`,
poll once more after the error and assert `None`, and that the store
stream has been dropped.

### D. `newest` doubles with `saturating_mul` — bound beyond every size the tests use

```diff
-        let Some(doubled) = count.checked_mul(twice) else {
-            return Ok(None);
-        };
-        count = doubled;
+        count = count.saturating_mul(twice);
```

No test caught it. The two versions differ only when the newest 2^31
events are all left out. The slice gives up and returns `None`. The
variant reads `u32::MAX` events, and loops for ever only if the store
holds at least `u32::MAX` events. The tests cover a range of sizes (reads
of 1, 2, 4 and 8, and the stop once all is read), so by the founder's
rule of 2026-11-29 this does not fail the slice. Test that would refuse
it: none practical; it would need a store that reports more than 2^31
events.

## Class (c) variants that passed

- A (above). Refused by the gate's `-D warnings`. Getting past the gate
  takes a deliberate `expect(dead_code)` on `listen`. A test would have
  to wait out the 10 s default write timeout against the binary.
