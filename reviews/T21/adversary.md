Commit: d9f47b2f43440ae5064ec497c5948af757acf1fb
Verdict: capped

# Test adversary, slice T21, round 2 (the last)

The mutants were run on 46d11b6. d9f47b2 merges origin/main into
slice-T21: two docs commits (PLAN.md decision 87). `git diff 46d11b6
d9f47b2 -- crates golden` is empty, so no code or test changed, and the
findings below hold for d9f47b2.

Base 7311281 (origin/main). Round 1 reviewed 7f03090. 46d11b6 answers its
survivors with new tests in `src/forwarding/tests.rs`, new faults in
`contract/faulty_tests.rs`, `faulty_stream_tests.rs` and
`faulty_store_tests.rs`, new tests in
`contract/fault_tests/live_start_tests.rs`, and a `caught_up` wait in the live
start suite's `with_two`. Every attempt was built in a scratch worktree of
46d11b6 with its own `CARGO_TARGET_DIR`. It was run with
`cargo nextest run --no-fail-fast`: on `gotoes-testkit`, `gotoes-server` and
`gotoes-dev-server` for the forwarding store, and on `gotoes-testkit` for the
live start suite. A suite that checks less can only make the memory store and
PostgreSQL runs pass more. Before any mutation, those three packages passed:
618 of 618.

Every round-1 survivor is now caught. Five new variants passed: two close
variants of round 1's F6 and L2, and one in the `caught_up` wait the commit
adds.

## Round-1 survivors, retried

| Id | Wrong implementation | Caught by |
|---|---|---|
| F1 | `event_by_seq` recorded at first poll | `given_calls_not_polled_then_each_is_recorded` |
| F2 | `query_events` recorded at first poll | `given_calls_not_polled_then_each_is_recorded` |
| F3 | `add_event_batch` recorded at first poll | `given_calls_not_polled_then_each_is_recorded` |
| F6 | `called_within` uses a fixed 5 s, not `within` | `given_too_few_calls_then_called_within_fails_at_its_deadline` |
| F15 | held query sent to the store before its hold (plain swap of the two lines) | `given_a_held_query_then_it_is_sent_to_the_store_after_its_hold` |
| L1 | after-a-sequence without 5 | `after_a_sequence_refuses_a_start_clamped_to_the_newest`, `live_start_runs_each_case` |
| L2 | no-sequence case with `Beginning` only | `starts_with_no_sequence_refuses_a_start_by_time`, `live_start_runs_each_case` |
| L3 | not-started without the text comparison | `not_started_refuses_a_start_with_another_text` |
| L4 | not-started without the second stream | `not_started_refuses_a_refusal_that_is_not_polled` and 2 more |
| L5 | historical without the `NOT_LIVE` text | `historical_refuses_another_text`, `live_start_runs_each_case` |
| L6 | suite does not run `historical` | `live_start_runs_each_case` |
| L7 | suite does not run `starts_with_no_sequence` | `live_start_runs_each_case` |
| L11 | `start_of` without its 5 s deadline | `from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline` (nextest timeout) |
| L12 | after-a-sequence `if let Ok` | `after_a_sequence_refuses_a_refused_start` |
| L13 | no-sequence `if let Ok` | `starts_with_no_sequence_refuses_a_refused_start` |
| L14 | from-now `if let Ok` | `from_now_on_an_empty_store_refuses_a_refused_start` |

## New attempts

| Id | Wrong implementation | Caught by | Class |
|---|---|---|---|
| F6b | `called_within` uses a fixed 1 s, not `within` | none | (a) |
| F6c | `called_within` uses a fixed 300 ms, not `within` | none | (a) |
| L2b | no-sequence case drops `Interval` and `LatestOfSchemaType` | none | (a) |
| L2c | no-sequence case drops `LatestOfSchemaType` | none | (a) |
| L15 | `with_two` drops the new `caught_up` wait | none | (a) |
| L16 | historical drops the `NotSupported` kind check, keeping the text | `historical_refuses_another_kind` | - |
| L17 | not-started drops the `StoreNotStarted` kind check | `not_started_refuses_another_kind` | - |
| L18 | historical drops its delivery check | `historical_refuses_no_delivery` | - |

### F6b, F6c: `called_within` ignores `within`, with a constant below 2 s

```diff
-        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
+        let reached = tokio::time::timeout(Duration::from_secs(1), receiver.wait_for(|calls| made(calls) >= count));
```

(F6c is the same with `Duration::from_millis(300)`.) Caught by: none. The new
`given_too_few_calls_then_called_within_fails_at_its_deadline` bounds only
how late a failing wait may end (2 s). Every caller in the workspace has its
call arrive within milliseconds, so a fixed timeout anywhere between about
150 ms and 2 s passes. (Below that,
`given_calls_made_later_then_called_within_returns_once_the_count_is_reached`
fails, since its second call comes after 100 ms.) Class (a). This is round 1's
mistake, an ignored argument, and choosing it does not need the test's values:
1 s and 300 ms are round numbers that the kit already uses for
`CLOSE_WAKE_BOUND` and the contract `WINDOW`. It changes the result for a
caller whose call arrives after the constant but within its `within`, which
then fails. It also changes it for a caller whose `within` is shorter than the
constant, which then fails late. Test needed: a case on Tokio's paused clock
(`#[tokio::test(start_paused = true)]`; the kit's dev-dependency already has
`test-util`). It should assert two things:
- a call made after a 4 s sleep satisfies `called_within(.., 1, 5 s)`;
- a failing `called_within(.., 1, 3 s)` panics when `tokio::time::Instant`
  shows 3 s, not earlier and not later.

### L2b, L2c: the no-sequence case without some of its starts

```diff
             let starts = [
                 Start::Beginning,
                 Start::Time(datetime!(2000-01-01 0:00 UTC)),
-                Start::Interval(Duration::from_mins(1)),
-                Start::LatestOfSchemaType(<Tail as gotoes::Payload>::SCHEMA_TYPE.to_owned()),
             ];
```

(L2c drops only the `LatestOfSchemaType` line.) Caught by: none.
`Fault::StartByTimeAtOne` is wrong for `Time`, `Interval` and
`LatestOfSchemaType` at once, so the case needs only one of the three to fail
under it. Class (a): the row names four starts, and leaving entries out of
such a list is a common careless mistake. A store that reports, for
`LatestOfSchemaType`, the sequence before the event the start resolves to
would pass. That is a natural reading of "start after", and it changes the
start frame. Test needed: one fault per start, for example
`StartByIntervalAtOne` and `StartBySchemaTypeAtOne`, each wrong only for its
own start. Each needs a
`refused!(.., live_start::starts_with_no_sequence)` (and `StartByTimeAtOne`
narrowed to `Time` alone).

### L15: `with_two` without the `caught_up` wait

```diff
     for id in ["first", "second"] {
         append(&store, tail(id)).await;
     }
-    caught_up(factory, &store).await;
     store
```

Caught by: none. The commit adds the wait, so that "a start that reports no
sequence must not report the reader's position", but no test needs it. Class
(a): removing the line, or leaving it out as round 1 did, is a plausible
mistake. Without it, the suite only sometimes refuses a store with a lagging
reader that reports the reader's position for `Beginning`, `Time` and the
other no-sequence starts, depending on whether the reader has caught up. That
is a realistic bug in the PostgreSQL store. Test needed:
`refused!(starts_with_no_sequence_waits_for_the_reader: Plain(Fault::CaughtUpPanics), live_start::starts_with_no_sequence)`,
as `live_latest_window_waits_for_the_reader` does for the start position
suite. A fault whose start reports the reader's position while the reader
lags would be stronger.

## Class (c) variants that passed

None.

## Entries for TIDY.md

1. `reviews/T21/adversary.md` F6b/F6c, class (a):
   `ForwardingStore::called_within` passes with a fixed timeout of between
   about 150 ms and 2 s in place of `within`. Needed: a paused-clock test in
   `crates/gotoes-testkit/src/forwarding/tests.rs`. A call made after 4 s
   satisfies a 5 s wait, and a failing 3 s wait panics at 3 s of Tokio time.
2. `reviews/T21/adversary.md` L2b/L2c, class (a): `assert_live_start`'s
   no-sequence case passes without `Interval` or `LatestOfSchemaType`, since
   `Fault::StartByTimeAtOne` breaks all three starts at once. Needed: one
   fault per start (`Time`, `Interval`, `LatestOfSchemaType`), each refused
   by `live_start::starts_with_no_sequence` in
   `crates/gotoes-testkit/src/contract/fault_tests/live_start_tests.rs`.
3. `reviews/T21/adversary.md` L15, class (a): the live start suite's
   `with_two` passes without its `caught_up` wait. Needed:
   `refused!(starts_with_no_sequence_waits_for_the_reader: Plain(Fault::CaughtUpPanics), live_start::starts_with_no_sequence)`
   in `crates/gotoes-testkit/src/contract/fault_tests/live_start_tests.rs`.
