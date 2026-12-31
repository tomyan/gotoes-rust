Commit: 42f9ce3c6d2b8e4cd1cd7b7f1c5a3b87390ede74
Verdict: capped

# Test-adversary review of slice T24, round 2

Base `2025617`, commit `42f9ce3`. Round 1 reviewed `81f5183` and found one
survivor, S1 (class b). The fix is `9e25c1c`. `20d6db1` changes only a doc
comment and `MAPPING.md`, and `42f9ce3` changes only `TIDY.md`.

Each attempt was made in a scratch worktree at `42f9ce3` with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`. Each run used
`cargo nextest run --no-fail-fast` on the packages the change reaches,
under a 590 s timeout. Before the attempts, `gotoes-testkit` was run once
unchanged: 335 tests, all passed. The worktree has been removed.

## S1 and its variants: now refused

| # | Wrong implementation | Refused by |
|---|---|---|
| K1 | S1 as round 1 gave it: each stream's poll result overwrites one variable, so the last stream's result wins | `contract::support_tests::given_the_first_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it` |
| K2 | `.enumerate().skip(N - 1)`: only the last stream is polled | the same test |
| K3 | `.enumerate().take(1)`: only the first stream is polled | `contract::support_tests::given_the_second_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it` |
| K4 | the first `Ready` is returned, but the loop stops at the first `Pending`, so later streams are not polled | the same second-stream test |
| K5 | the panic always names `reasons[0]` | the same second-stream test |

## Survivors

Six wrong implementations passed every test. Four are class (a) and two are
class (b).

### R2-1 (class a): `nothing_more_from_any` checks without waiting

`crates/gotoes-testkit/src/contract/support.rs`. This version polls each
stream once and fails only on an item that is already ready. It does not
wait one `WINDOW`. Its doc says "within one [`WINDOW`]", and `nothing_more`,
next to it, waits:

```diff
-    let read = poll_fn(|context| {
-        for (index, events) in streams.iter_mut().enumerate() {
-            if let Poll::Ready(item) = events.as_mut().poll_next(context) {
-                return Poll::Ready((index, item));
-            }
+    let mut context = Context::from_waker(std::task::Waker::noop());
+    let mut read = None;
+    for (index, events) in streams.iter_mut().enumerate() {
+        if let Poll::Ready(item) = events.as_mut().poll_next(&mut context) {
+            read = Some((index, item));
+            break;
         }
-        Poll::Pending
-    });
-    if let Ok((index, item)) = tokio::time::timeout(WINDOW, read).await {
+    }
+    if let Some((index, item)) = read {
```

`cargo nextest run -p gotoes-testkit -p gotoes-memorystore`: 522 passed.
I also tried a version that polls once and then returns `Pending` for
ever. It passes as well.

Why it is class (a): a store that sends an extra event a moment late passes
`latest_schema::resumed::live_too`. The PostgreSQL store sends live events
through a reader that polls, so its events arrive late in this sense. The
kit's tests do not see the gap because every test appends the event before
it calls the helper, and the memory store sends events at once. The
mistake is forgetting the wait. Nothing in the code is aimed at the tests.

Test that would refuse it: in `crates/gotoes-testkit/src/contract/support_tests.rs`,
`given_the_second_stream_yields_an_event_within_the_window_then_nothing_more_from_any_fails_naming_it`.
It is `two_streams()`, then a spawned task that sleeps well under `WINDOW`
(for example 100 ms of 300 ms) and then appends `b-1` of `scope-b`, then
`nothing_more_from_any([&mut a, &mut b], ["a yielded more", "b yielded more"])`,
with `#[should_panic(expected = r#"b yielded more: the stream yielded Some(Ok("b-1"))"#)]`.

### R2-2 (class a): `live_too` checks only the stream opened again

`crates/gotoes-testkit/src/contract/latest_schema/resumed.rs`:

```diff
-    nothing_more_from_any::<S, 2>(
-        [&mut kept, &mut reopened],
-        [
-            "the kept stream delivered no more",
-            "the stream opened again delivered no more",
-        ],
+    nothing_more_from_any::<S, 1>(
+        [&mut reopened],
+        ["the stream opened again delivered no more"],
     )
```

`cargo nextest run -p gotoes-testkit -p gotoes-memorystore`: 522 passed.

### R2-3 (class a): `live_too` checks only the kept stream

The same change with `[&mut kept]` and `"the kept stream delivered no more"`
in place of the reopened stream and its reason: 522 passed.

R2-2 and R2-3 are each one stream left out of the array. This can happen
without intent, for example by thinking `delivers` already checked that
stream. Before this slice, `delivers_only` checked each stream on its own.
With either change, the kit passes a store that sends an extra event, or
ends early, on the stream that is left out.

Round 1 found that removing the whole call (k2) is refused by
`fault_tests::latest_schema_tests::resumed_each_case_runs_boundary_accepted_by_a_filter`.
That test uses `Fault::StopAfter(4)`, which ends every stream, so a check
of either stream alone still refuses it.

Tests that would refuse them: two `refused_by!` cases in
`crates/gotoes-testkit/src/contract/fault_tests/latest_schema_tests.rs`,
each on `resumed::each_case` and
`"Given two carriers' filters and the latest requested quote accepted by one"`.
Each needs a fault that reaches only one of the two streams:
- for R2-2, a fault that ends, or adds an event to, only live streams from
  a `LatestOfSchemaType` start (the kept stream). An example name is
  `resumed_each_case_runs_boundary_accepted_by_a_filter_on_the_kept_stream`.
- for R2-3, a fault that reaches only live streams from an `AfterSeq`
  start (the stream opened again). An example name is
  `resumed_each_case_runs_boundary_accepted_by_a_filter_on_the_stream_opened_again`.

### R2-4 (class a): `ScriptedStream` does not pass on the poll's context

`crates/gotoes-testkit/src/scripted.rs`:

```diff
-    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Polled<E> {
-        (self.poll)(context)
+    fn poll_next(mut self: Pin<&mut Self>, _context: &mut Context<'_>) -> Polled<E> {
+        (self.poll)(&mut Context::from_waker(std::task::Waker::noop()))
     }
```

`cargo nextest run -p gotoes-testkit -p gotoes-server -p gotoes-projection`:
761 passed. Every function given to `polled_by` today ignores its context
(`move |_| ...`), and `scripted/tests.rs` polls with a no-op waker.

Why it is class (a): this ignores an argument. It does not single out an
input, hide behind a check no test reaches, or use a test's values. It
breaks an application that uses the public `ScriptedStream::polled_by` as
its doc describes ("given the poll's context"). A stand-in whose function
returns `Pending`, keeps `context.waker()`, and wakes it later is never
woken, so its test hangs until its deadline.

Test that would refuse it: in `crates/gotoes-testkit/src/scripted/tests.rs`,
`given_a_function_then_it_is_given_the_context_of_each_poll`. It polls a
`polled_by` stream with a counting waker. The function calls
`context.waker().wake_by_ref()`, or checks
`context.waker().will_wake(&expected)`, and the test then asserts that the
counting waker was woken.

### R2-5 (class b): `is_erasable` adds the margin to the expiry

`crates/gotoes/src/event.rs`:

```diff
     pub fn is_erasable(&self, now: OffsetDateTime) -> bool {
-        let before = crate::expired_erasure::erasable_before(now);
         self.erasure
             .as_ref()
             .and_then(|erasure| erasure.expires_at)
-            .is_some_and(|expires_at| expires_at < before)
+            .is_some_and(|expires_at| expires_at + crate::expired_erasure::MARGIN < now)
     }
```

`cargo nextest run -p gotoes -p gotoes-memorystore`: 725 passed. This is
the same as the slice's rule except near the end of the years
`OffsetDateTime` holds. For an expiry within five minutes of
`9999-12-31T23:59:59.999999999Z`, `+` overflows and panics. The memory
store's erasure run then panics on any such event. Such an expiry is
outside realistic use, so this is class (b), not class (a).

### R2-6 (class b): `is_erasable` subtracts the margin from `now` itself

```diff
-        let before = crate::expired_erasure::erasable_before(now);
+        let before = now - crate::expired_erasure::MARGIN;
```

725 passed. This panics for a `now` within five minutes of the earliest
time `OffsetDateTime` holds. No clock reads such a time, but
`is_erasable` is public, and its doc defines it through `erasable_before`,
which the slice keeps exact at both ends of the range with tests. Both
R2-5 and R2-6 are an easy way to write the rule: they leave out the helper
the slice made for it.

Test that would refuse both (checked: it passes at `42f9ce3` and fails on
each of them with a panic): in `crates/gotoes/src/store/expired_erasure/tests.rs`,

```rust
#[test]
fn given_expiries_and_clocks_at_the_ends_of_the_years_held_then_is_erasable_follows_the_bound() {
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("in range");

    assert!(!expiring_at(latest()).is_erasable(now));
    assert!(expiring_at(latest() - Duration::minutes(6)).is_erasable(latest()));
    assert!(!expiring_at(earliest()).is_erasable(earliest() + Duration::minutes(1)));
}
```

## Attempts refused, round 2

| # | Wrong implementation | Refused by |
|---|---|---|
| K9 | `support::case` writes `Live` whatever the delivery | eight tests, among them `fault_tests::resolved_start_tests::latest_n_with_matches_refuses_a_wrong_start` and `fault_tests::window_tests::the_suite_runs_each_delivery` |
| K10 | `support::count` ignores its value and returns 1 | seven tests, among them `fault_tests::limit_tests::each_start_refuses_a_limit_above_by_one`, `fault_tests::window_tests::the_suite_runs_each_delivery` and `gotoes-memorystore::contracts given_the_tests_of_every_store_then_the_store_keeps_them` |
| E5 | `erasable_before` gives the earliest time for every result out of range (the sign test dropped) | `store::expired_erasure::tests::given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time` |
| P3 | PostgreSQL `matches_query` uses `is_erasable` in place of `is_expired` | `query_match::tests::given_a_row_that_expires_at_now_then_it_is_not_selected` |
| C9 | client `fields::digits` without the digits-only test | `stream::frame::tests::given_ids_then_only_decimal_integers_from_0_to_2_to_the_53_less_1_are_read` |
| C10 | client `fields::up_to_max_sequence` without the `MAX_SEQUENCE` bound | that test, and `query_start_line::given_an_after_that_is_not_null_or_a_sequence_then_it_is_a_malformed_response` and `query_start_line::given_latest_n_and_window_ends_not_of_section_6_then_it_is_a_malformed_response` |

Not counted as attempts:
- Dropping the `starts_with('"')` test from client `fields::time` (C12)
  passes, but it changes nothing. `ErasureConfig` reads `expires_at`
  through `rfc3339::option`, which refuses a number or any other JSON
  value that is not a string, and reads `null` as `None` either way. The
  code is moved from `window.rs` unchanged.
- Dropping the digits-only test from `integer` alone changes nothing
  either. `RawValue` holds valid JSON only, and `u64::from_str` refuses
  `-`, `.` and `e`.

## Class (c) variants

None passed.

# Round 1: commit `81f5183`, verdict fail

Base `2025617`, commit `81f5183`. Go reference `8fb72a1`
(`internal/store/erase_expired.go`, `memorystore/erase_expired.go`).

Each attempt was made in a scratch worktree with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`. Each run used
`cargo nextest run` on the packages the change reaches, under a timeout.
Before the attempts the whole workspace was run once at `81f5183`, with
PostgreSQL: 3368 tests, all passed. The worktree has been removed.

### Survivor

#### S1 (class b): `nothing_more_from_any` keeps only the last stream's poll

`crates/gotoes-testkit/src/contract/support.rs`. Here the loop gives every
stream's poll result to one variable, so the last stream's result
replaces the earlier ones. When an earlier stream yields an item, that
item is read and then dropped, and the helper passes. This is an easy
mistake to make when writing a "poll each, return any" loop:

```diff
     let read = poll_fn(|context| {
+        let mut polled = Poll::Pending;
         for (index, events) in streams.iter_mut().enumerate() {
-            if let Poll::Ready(item) = events.as_mut().poll_next(context) {
-                return Poll::Ready((index, item));
-            }
+            polled = events.as_mut().poll_next(context).map(|item| (index, item));
         }
-        Poll::Pending
+        polled
     });
```

`cargo nextest run -p gotoes-testkit`: 334 passed. A more deliberate form,
`.enumerate().skip(N - 1)` (only the last stream is polled), also passes
for the same reason.

Effect: in `latest_schema::resumed::live_too`, an extra event or an early
end on the kept stream (the first of the two) is no longer refused, as
long as the stream opened again stays quiet. Before this slice,
`delivers_only` checked each stream on its own. So this is behaviour the
slice wrote whose new test does not hold it.

The gap is in tests this slice wrote. `support_tests.rs` has a case where
nothing is yielded and a case where only the second stream yields. It has
no case where the first stream yields and the second does not.

Test that would refuse it: in `crates/gotoes-testkit/src/contract/support_tests.rs`,
`given_the_first_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it`.
It is `two_streams()`, then append `a-1` of `scope-a`, then
`nothing_more_from_any([&mut a, &mut b], ["a yielded more", "b yielded more"])`,
with `#[should_panic(expected = r#"a yielded more: the stream yielded Some(Ok("a-1"))"#)]`.

### Attempts refused

| # | Wrong implementation | Refused by |
|---|---|---|
| a1 | `is_erasable`: `expires_at <= before` | `expired_erasure::tests::given_an_expiry_then_the_event_is_erasable_only_once_more_than_the_margin_has_passed` |
| a2 | `is_erasable`: compares with `now`, ignoring the margin | same, and `given_an_expiry_within_the_margin_then_the_event_is_expired_and_not_erasable` |
| a3 | `erasable_before` subtracts `INTERVAL` in place of `MARGIN` | ten tests in `gotoes::store::expired_erasure::tests` |
| m1 | memory store `erase_expired_at` uses `is_expired` in place of `is_erasable` | `erasure::expired_tests::given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept` and two more |
| m2 | memory store first run after `MARGIN` in place of `INTERVAL` | five `lifecycle::tests` |
| m3 | memory store `next_due` divides by `MARGIN` | `lifecycle::tests::given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick` |
| p1 | PostgreSQL erasure loop ticks every `MARGIN` | four `database_tests::live_tests::erasure_tests::loop_tests` |
| p2 | PostgreSQL failed run retries in `MARGIN` | three `erasure_tests` (`run_failure_tests`, `loop_tests`) |
| s1 | `Started::of` gives no time for a `Time` start | `forwarding::start_time_tests::given_a_stream_from_a_time_then_it_passes_on_the_start_time` and the query-start and resolved-start contract tests |
| s2 | memory store live read passes `Start::Beginning` to `Started::of` | `query_start_keeps_the_memory_store`, `resolved_start_keeps_the_memory_store` and four more |
| s3 | `Started::of` gives no window | `forwarding_store::given_a_latest_n_query_then_the_forwarded_stream_gives_the_stores_window` and the all-stores contract tests |
| c1 | client `below(seq)` returns `seq` | `resume_latest::given_a_cut_off_before_any_event_then_the_default_asks_for_the_window` and one more |
| c2 | `historical_remaining` ignores the limit when `latest_n` is set | `resume_latest::given_a_limit_below_latest_n_with_top_up_to_n_then_the_resume_asks_for_the_limit_less_received` |
| c3 | `smaller_of` takes the larger | six client tests, among them `stream::window::tests::given_a_limit_and_latest_n_then_the_count_is_checked_against_the_smaller` |
| c4 | `fields::up_to_max_sequence` uses `<` (refuses `MAX_SEQUENCE`; reaches `parse_id`) | `stream::frame::tests::given_ids_then_only_decimal_integers_from_0_to_2_to_the_53_less_1_are_read` and `query_start_line::given_blank_lines_and_fields_not_defined_then_the_start_line_is_read_leniently` |
| c6 | `historical_remaining` gives `None` with a limit and no `latest_n` | three `resume` tests |
| c7 | `fields::field` does not treat `null` as absent | three client window tests |
| c8 | `historical_remaining` takes the limit over `latest_n` | two `resume_latest` tests |
| k2 | `live_too` without its `nothing_more_from_any` call | `latest_schema_tests::resumed_each_case_runs_boundary_accepted_by_a_filter` |
| k4 | `resumed::each_case` leaves out `one_filter_refusing_the_boundary` | `latest_schema_tests::resumed_each_case_runs_one_filter_refusing_the_boundary` |
| k5 | `nothing_more_from_any` ignores the end of a stream (`Ready(None)`) | `latest_schema_tests::resumed_each_case_runs_boundary_accepted_by_a_filter` |
| k6 | `resumed::start_of` ignores its `Shape` (always the two carriers' filters) | `latest_schema_tests::one_filter_refusing_the_boundary_refuses_a_start_above`, `latest_schema_type_keeps_the_memory_store` and `gotoes-memorystore::contracts given_the_latest_schema_type_contract_then_the_store_keeps_it` |
| k7 | `support::case` ignores `suite` (writes `Window/…`, as the old copy in `window.rs` did) | four `resolved_start_tests` |

Not counted as attempts:
- Putting the `one_filter_refusing_the_boundary` request back to
  `carrier_b`'s `b-requested` passes every test. That edit only changes
  test data, and on its own it makes no store or kit result wrong. The
  wrong implementation it would let through is k6, and k6 is refused at
  this commit.
- Making `support::case`'s delivery test `!= Historical` does not compile.
  `Delivery` is matched exhaustively, so that variant cannot be written.
- `ScriptedStream`: changing its order, its end, an answer or its `Debug`
  is refused by `scripted/tests.rs`, which checks each of them exactly. A
  copy-paste mix-up between the `with_` methods does not compile, because
  the three answers have different types.
- The changes in `gotoes-server` `routes/query.rs`, `window.rs` and
  `visible.rs`, `gotoes-postgres` `postgres_store/stream.rs`, and the
  `latest_n_window` rename touch only documentation, imports or a name.
  There was nothing in them to attack.

### Class (c) variants

None passed.

# Entries for TIDY.md

- `reviews/T24/adversary.md` R2-1, class (a): `nothing_more_from_any`
  (`crates/gotoes-testkit/src/contract/support.rs`) passes when it polls
  each stream once without waiting `WINDOW`. Test that would refuse it:
  `support_tests::given_the_second_stream_yields_an_event_within_the_window_then_nothing_more_from_any_fails_naming_it`,
  where an event is appended by a spawned task after a delay well under
  `WINDOW`.
- `reviews/T24/adversary.md` R2-2, class (a): `resumed::live_too` passes
  when its `nothing_more_from_any` checks only the stream opened again.
  Test that would refuse it: a `refused_by!` case on `resumed::each_case`
  "...accepted by one" with a fault that reaches only live streams from a
  `LatestOfSchemaType` start (the kept stream), in
  `fault_tests/latest_schema_tests.rs`.
- `reviews/T24/adversary.md` R2-3, class (a): `resumed::live_too` passes
  when its `nothing_more_from_any` checks only the kept stream. Test that
  would refuse it: the same kind of case, with a fault that reaches only
  live streams from an `AfterSeq` start (the stream opened again).
- `reviews/T24/adversary.md` R2-4, class (a): `ScriptedStream::poll_next`
  (`crates/gotoes-testkit/src/scripted.rs`) passes when it gives the
  function a no-op context in place of the poll's. Test that would refuse
  it: `scripted::tests::given_a_function_then_it_is_given_the_context_of_each_poll`,
  which checks that the function's `context.waker()` wakes the poller's
  waker.
- `reviews/T24/adversary.md` R2-5, class (b): `EventMetadata::is_erasable`
  (`crates/gotoes/src/event.rs`) passes as
  `expires_at + MARGIN < now`, which panics for an expiry within the
  margin of the latest time held. Test that would refuse it:
  `expired_erasure::tests::given_expiries_and_clocks_at_the_ends_of_the_years_held_then_is_erasable_follows_the_bound`.
- `reviews/T24/adversary.md` R2-6, class (b): `EventMetadata::is_erasable`
  passes with `now - MARGIN` in place of `erasable_before(now)`, which
  panics for a `now` within the margin of the earliest time held. Test
  that would refuse it: the same test as R2-5.
