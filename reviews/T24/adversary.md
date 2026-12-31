Commit: 81f5183615e29c202cdd17bdded2f1ae576e5587
Verdict: fail

# Test-adversary review of slice T24, round 1

Base `2025617`, commit `81f5183`. Go reference `8fb72a1`
(`internal/store/erase_expired.go`, `memorystore/erase_expired.go`).

Each attempt was made in a scratch worktree with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`. Each run used
`cargo nextest run` on the packages the change reaches, under a timeout.
Before the attempts the whole workspace was run once at `81f5183`, with
PostgreSQL: 3368 tests, all passed. The worktree has been removed.

## Survivor

### S1 (class b): `nothing_more_from_any` keeps only the last stream's poll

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

## Attempts refused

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

## Class (c) variants

None passed.
