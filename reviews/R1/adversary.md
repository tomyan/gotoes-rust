Commit: dc5b3bbec12edafcf3c929df4d7f8c44e0ac0853
Verdict: capped

# Test-adversary review, slice R1, round 3 (confirm pass; the cap applies)

Reviewed `git diff 4121d0a dc5b3bb`: the new PostgreSQL test
`database_tests::live_tests::reported_start_tests::given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`,
and the memory store's `start::starts`, which now gives both the reported
start and the live position (`crates/gotoes-memorystore/src/start.rs`,
`live.rs`, `query.rs`).

Worked in a detached worktree of dc5b3bb with its own target directory
(`CARGO_BUILD_JOBS=2`), every command under `timeout`. Baseline: `cargo
nextest run -p gotoes-memorystore -p gotoes-server -p gotoes-client -p
gotoes-postgres -p gotoes-testkit`, 2109 passed (PostgreSQL through the
nextest setup script). Each memory-store attempt was applied alone and run
with `cargo nextest run --no-fail-fast -p gotoes-memorystore -p
gotoes-testkit -p gotoes-client -p gotoes-server` (1112 tests), then
reverted.

Result: N1 is refused. Of twelve wrong implementations of `starts`, four
passed: M1, M1b, M1c and M2. All four give a `LatestN` live stream the
position one below its reported start (or `state.highest`) where Go's
cursor gives none. M1 is the code as it was at 4121d0a. They change no
event delivered while the store's clock only moves forward. They change
what is delivered when the clock moves back past an event's expiry, and
they change the stream's `Debug` output (`live_after`) for ordinary
inputs. Class (b). The verdict is `capped`.

## Which position is right is open

I judged M1 and M2 against dc5b3bb, which takes Go's cursor as the
position. The cold review of the same commit (`reviews/R1/cold.md`, third
round, finding 1, not yet committed when I wrote this) uses the same
clock-goes-back case to show that Go's position breaks
`QueryStart::start_after` ("every event the stream delivers is above it").
It says Go leaves this open, and it asks the founder to choose between the
reported start as the position on both stores and Go's position with the
exception documented. If the founder chooses the reported start, M1 is the
intended code and dc5b3bb's behaviour is what a test must refuse. Either
way, at dc5b3bb no test fixes the position in this case, so a change in
either direction passes. The test needed below is the same case, with its
expected events following the founder's choice. While I worked,
uncommitted changes appeared in the original working tree (not mine)
that add such a test to `live/start_tests.rs` for the reported-start
rule. I did not review them.

## N1, run again

N1 (round 2, below) applied to `crates/gotoes-postgres/src/ordered_reader/live.rs`
at dc5b3bb, `cargo nextest run -p gotoes-postgres --no-fail-fast`: 996
passed, 1 failed. Refused by
`database_tests::live_tests::reported_start_tests::given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`
(`left: Some(Seq(2)), right: Some(Seq(1))`). `highest_assigned` reads the
identity sequence, which counts the held append, so the test does not
need the later append my round-2 probe made.

## Wrong implementations of `starts` that passed

The diffs are against `crates/gotoes-memorystore/src/start.rs` at dc5b3bb.

### M1. The live `LatestN` position is the reported start (class b)

1112 passed. No test caught it.

```diff
-                return reported(state.highest);
+                return Starts { reported: state.highest, position: state.highest };
...
-                position: below.filter(|_| more),
+                position: below,
```

This is the behaviour at 4121d0a, which the cold confirm pass found
(`reviews/R1/cold.md` finding 1) and which dc5b3bb set out to undo. No
test was added with the fix, so putting the old code back passes.

M1b (only the empty window: `position: state.highest`) and M1c (only the
window of `n` or fewer: `position: below`) are each half of M1. Each
passed, 1112 tests.

### M2. "More than `n`" counted as "`n` or more" (class b)

1112 passed. No test caught it.

```diff
-            let more = usize::try_from(n.get()).is_ok_and(|n| selected.len() > n);
+            let more = usize::try_from(n.get()).is_ok_and(|n| selected.len() >= n);
```

When exactly `n` events are selected, the position is one below the first
of them, where Go's `cursorBeforeLatestN` (`len(matching) <= n`) gives
none.

### What goes wrong, and why the tests miss it

A live stream reads from its position the events its selection accepts
at each poll (`live.rs`, `poll_event`). While the clock only moves forward,
no event at or below the M1/M2 position can be accepted later: it was not
selected at the open, and expiry only hides events. So delivery is the same
and every test passes. Two things differ:

1. A store whose clock moves back past an event's expiry. An event expired
   at the open becomes visible again. Go's cursor (0) delivers it; M1 and
   M2 skip it. I confirmed this with probe tests, not committed, in
   `live/start_tests.rs`. They use a `Clock` whose `now` can be set back,
   because `ManualClock` only moves forward:

   ```rust
   // t0 = ManualClock::DEFAULT_START; BackClock: Arc<Mutex<OffsetDateTime>>
   append_expiring(&store, "early", quote_received("acme", "1"), t0 + Duration::from_secs(1));
   *clock.0.lock().expect("lock") = t0 + Duration::from_secs(2);
   append(&store, "kept");                       // omitted for the empty window
   let mut stream = live_from(&store, Vec::new(), Start::LatestN(NonZeroU32::new(5).expect("n")));
   *clock.0.lock().expect("lock") = t0;
   assert_eq!(next_ids(&mut stream, 1).await, ["early"]);
   ```

   At dc5b3bb all three cases pass: n = 5 with one selected, n = 5 with
   none selected, and n = 1 with one selected. Under M1 the first gives
   `["kept"]` and the second times out at `next_within`'s deadline. Under
   M2 the third gives `["kept"]`.
2. `Debug`. `QueryStream`'s `Debug` writes the live position (MAPPING.md:
   "a live position"). Before the first event, a `LatestN` stream that
   selected `n` or fewer writes `QueryStream { live_after: None }` at
   dc5b3bb. Under M1 it writes `QueryStream { live_after: Some(Seq(1)) }`
   in the probes above, and under M2 it does so for exactly `n`. The only
   `Debug` test (`traits::tests::given_a_live_read_then_it_is_never_terminated_and_its_debug_names_its_position`)
   uses `Start::Beginning`.

Class (b), not (a): the only change to the events delivered needs the
store's clock to move back past an event's expiry while the stream is
open. The `Debug` text changes for ordinary inputs, but it is diagnostic
output, not a result an application reads. Not (c): M1 is the earlier code
as an author wrote it, and M2 is a one-character boundary slip.

Test needed: in `live/start_tests.rs`, live `LatestN` streams that select
none, fewer than `n` and exactly `n` events, on a clock set back past the
expiry of an event below the window. Under dc5b3bb's rule (Go's cursor)
each delivers that event first (the probes above). Under the reported-start
rule none delivers it. Or, more cheaply, though it pins only the position: the
`Debug` of such streams before their first event is
`QueryStream { live_after: None }`, and with more than `n` selected it is
`Some` of one below the first of the window.

## Wrong implementations of `starts` that were caught

| Variant | Diff | Refused by (first two) |
|---|---|---|
| M3 | `LatestN` position always `None` | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count`, `live::start_tests::given_events_the_query_leaves_out_among_the_latest_when_read_live_latest_two_then_the_two_it_selects_come`, and ten more |
| M4 | `Now` position `None` | `limit_tests::given_a_live_read_from_now_with_a_limit_then_it_counts_appended_events_only`, `live::reported_start_tests::given_a_stream_from_now_then_it_reports_the_highest_sequence_before_and_after_delivering` |
| M5 | `below.filter(\|_\| !more)` | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_…`, `contract::fault_tests::query_start_tests::query_start_keeps_the_memory_store` |
| M6 | reported start also filtered by `more` (N6 again) | `the_memory_store_keeps_the_query_start_contract`, `routes::stream::start_tests::given_latest_n_then_the_stream_starts_where_the_store_says`; 9 failed |
| M7 | empty window reports `None` | `live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`, `resolved_start_keeps_the_memory_store`; 9 failed |
| M8 | position the first of the window, not one below | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_…`, `live::start_tests::given_events_the_query_leaves_out_among_the_latest_…` |
| M9 | reported start the first of the window, not one below | `the_memory_store_keeps_the_query_start_contract`, `resolved_start_keeps_the_memory_store` |
| M10 | `selected.len() > n + 1` | `query_start_keeps_the_memory_store`, `the_memory_store_keeps_the_query_start_contract` |

## Class (c) variants that passed

None in this round. The round-2 point still stands, as TIDY.md item 12
records: the kit's one-filter namespace case uses a namespace every event
of the case has.

## Round 2, at 4121d0a (kept as written then)

Base d7b0ab9. Worked in a worktree of 4121d0a with its own target
directory (`CARGO_BUILD_JOBS=2`). Baseline: `cargo nextest run -p
gotoes-memorystore -p gotoes-server -p gotoes-client -p gotoes-postgres -p
gotoes-testkit`, 2108 passed (PostgreSQL through the nextest setup
script). Each attempt below was applied alone, run with `cargo nextest run
--no-fail-fast` on the crates named, then reverted.

All nine round-1 survivors are now refused. Of fifteen new wrong
implementations, one passed: N1, class (a).

### Round-1 survivors, run again

| Variant | Crates run | Refused by |
|---|---|---|
| S1 (server: one filter with empty schema types not resumable) | server, client | `routes::query_start_tests::given_a_read_scope_that_narrows_the_filters_then_the_start_is_judged_on_what_it_leaves`; client `suites::given_the_tests_of_every_store_then_the_client_keeps_them` |
| P1 (PostgreSQL: the same in `boundary_start`) | postgres, server | `database_tests::kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`, `served_kit_tests::…served_store_keeps_them` |
| M1 (memory: one filter holding the type and another not resumable) | memorystore, testkit | `resolved_start_keeps_the_memory_store`, `the_memory_store_keeps_the_query_start_contract` and four more |
| M1 in the server and PostgreSQL together | postgres, server | `kit_tests` and `served_kit_tests` as for P1 |
| M1 in the server only | server, client | client `suites::given_the_tests_of_every_store_then_the_client_keeps_them` |
| S2 (server: resumability judged on the request's filters), query route only | server, client | `query_start_tests::given_a_read_scope_that_narrows_the_filters_then_the_start_is_judged_on_what_it_leaves` |
| S2, stream route only | server, client | the same test |
| C1 (client: `from_time` optional on the first start) | client | `resolved_start::given_a_historical_query_from_an_interval_whose_start_line_has_no_from_time_then_it_is_a_malformed_response`, `resolved_start::given_a_live_stream_from_a_time_whose_first_start_frame_has_no_from_time_then_it_is_a_malformed_response` |
| C2 (client: historical `after: 0` resent as asked) | client | `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence` |
| P2 (PostgreSQL: empty historical `LatestN` reports the watermark) | postgres, server | `read_tests::historical_start_tests::given_latest_n_selecting_nothing_then_a_historical_read_reports_the_highest_sequence_assigned` |
| S3 (server: year-0 clamp removed) | server, client | `start_time_tests::given_the_longest_interval_or_a_time_in_1900_then_each_route_writes_its_start_time`, `start_time_tests::given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0` |
| S4 (server: clamp at 1970) | server, client | the same two tests |

### Wrong implementations that passed

#### N1. PostgreSQL: an empty live `LatestN` reports the highest sequence assigned at the first poll, not the open's bound (class a)

Crate run: gotoes-postgres. 996 passed. No test caught it.

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/live.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
@@ -66,7 +66,9 @@ impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
         self.started_after = match (&self.selection.start, bound, self.window) {
-            (Start::LatestN(_), Some(bound), Some(gotoes::StartWindow::Empty)) => bound.get(),
+            (Start::LatestN(_), Some(_), Some(gotoes::StartWindow::Empty)) => {
+                self.store.highest_assigned().await?.map_or(0, Seq::get)
+            }
             (Start::LatestOfSchemaType(_), _, _) => self.boundary_start(),
             _ => position,
         };
```

This is an easy mistake to make: the historical read's `reported` in
`ordered_reader/start.rs` reports `highest_assigned()` for an empty window,
and the TIDY item and MAPPING row both say "the highest sequence, as `Now`
reports it". Copying the historical rule into the live path gives this
edit.

What goes wrong: the highest sequence assigned at the first poll can be
above the open's bound. It is above the bound when an append is held open
in a transaction, or when an event was appended between the open and the
first poll. The live stream still delivers a matching event in that gap,
but a client that reopens after the reported start before the first event
(the decision 94 reopen) skips it. I confirmed this with a probe test (not
committed) in `database_tests::live_tests::reported_start_tests`:

```rust
let table = LiveTable::started().await;
table.append("before").await;
table.reader_at(1).await;
let held = hold(&table.table, "held", "delivery-9").await;
table.append("newest").await;
let filters = vec![Filter::default().with_aggregate_ids(["delivery-9"])];
let mut stream = table.stream(filters, latest(1)).await;
assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
held.commit().await;
assert_eq!(id_of(&mut stream).await, "held");
```

It passes at 4121d0a. With N1 it fails: `left: Some(Seq(3)), right:
Some(Seq(1))`. The stream reports 3 and then delivers `held` at sequence 2.
A reopen after 3 would never deliver it. Why the tests miss it: the kit's
`reopened_from_the_latest_n` asks for the start before `between` appends,
so the highest sequence and the bound are equal there. The PostgreSQL live
tests of `LatestN` all have a window with events in it.

Test needed: the probe above, added to `reported_start_tests.rs`: an empty
live `LatestN` stream opened with an append held above the reader's
watermark reports the watermark at the open (the bound), and then delivers
the held event. A kit case would also do: a live `LatestN` stream that
matches nothing, with a matching event appended after the open and before
the first call to `start_after`, expects the highest sequence before that
append.

### Wrong implementations that were caught

- **N7.** Client: a historical query records only the window, not the
  start (`set_started` replaced by the old `set_window` in
  `historical.rs`). Refused by
  `resolved_start::given_a_historical_query_from_an_interval_cut_off_before_its_first_event_then_it_resumes_from_the_reported_time`
  and `…from_a_schema_type_cut_off…`.
- **N8.** Client: a live stream never records its first start for the
  resend (the `set_started` call removed from `live/start.rs`). Refused by
  `resolved_start::given_a_live_stream_from_an_interval_closed_before_its_first_event_…`
  and `…from_a_time_closed_before_its_first_event_…`.
- **N9.** Client: `Asked::at_time` true for `Time` only, not `Interval`.
  Refused by five tests, among them
  `resolved_start::given_a_historical_query_from_an_interval_whose_start_line_has_no_from_time_…`
  and the client's contract suite.
- **N10.** Client: the resend uses `from_time` for an `Interval` start
  only. Refused by
  `resolved_start::given_a_live_stream_from_a_time_closed_before_its_first_event_then_it_is_opened_again_from_the_reported_time`.
- **N20.** Client: `at_sequence` false for a start line with `after: 0`
  (`after.is_some_and(|after| after > 0)`). Refused by
  `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_…`.
- **N6.** Memory store: a `LatestN` stream reports `None` when it selects
  `n` or fewer, the start Go's `cursorBeforeLatestN` gives. Refused by
  `live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`,
  `resolved_start_keeps_the_memory_store` and five more.
- **N37.** Memory store (refactored `window.rs`): the live window ignores
  the limit (`latest` in place of `delivered` in `live_window`). Refused by
  `the_memory_store_keeps_the_tests_of_every_store_on_one_thread`,
  `all_stores_keeps_the_memory_store` and two more.
- **N31.** PostgreSQL (refactored `ordered_reader/live.rs`): a live
  `LatestOfSchemaType` stream resolves its boundaries without lowering
  `to_seq` to the bound (`resolve_boundaries` and `resolve_start` in place
  of `start_below`). Refused by
  `start_rule_tests::given_a_held_sequence_below_the_latest_row_of_a_type_…`,
  `kit_tests::given_the_start_position_contract_then_the_store_keeps_it`
  and four more.
- **N32.** PostgreSQL (refactored `start_below`): `to_seq` is not restored
  after the start below the bound. Refused by thirteen tests, among them
  `stream_tests::given_a_live_latest_n_stream_when_an_event_comes_after_the_open_then_it_delivers_the_last_n_and_the_new_one`.
- **N51.** Server: `time_json` without the conversion to UTC, so a
  `from_time` sent with an offset is written back with it. Refused by
  `start_time_tests::given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0`
  and `window::tests::given_a_window_of_events_then_its_ends_are_written_in_utc_in_the_protocols_order`.

### Class (c) variants that passed

None were attempted. One point for the founder, not run: in the kit case
`latest_of_schema_type`, the one-filter-with-a-namespace case uses the
namespace `domain`, which every event in the case has. A store that
reported one below the latest event of the type in the whole table, and not
one below the filter's own boundary, would pass that case. Writing it would
take a second boundary query next to the one the selection already makes,
which is a deliberate edit. A case whose namespace (or aggregate) filter
leaves out the latest event of the type would refuse it.

### Entries for TIDY.md at round 2 (N1, refused in round 3)

- `reviews/R1/adversary.md` N1, class (a): PostgreSQL's live `LatestN`
  stream that matches nothing could report the highest sequence assigned
  at its first poll in place of the open's bound, and no test refuses it.
  Test needed: in `database_tests::live_tests::reported_start_tests`, an
  empty live `LatestN` stream opened with an append held above the
  reader's watermark reports the watermark at the open, then delivers the
  held event (the probe in N1). Alternatively, a kit case in which a
  matching event is appended after the open and before `start_after`.

## Entries for TIDY.md

- `reviews/R1/adversary.md` M1 (with its halves M1b and M1c), class (b):
  the memory store's live `LatestN` position could be one below the
  reported start (or `state.highest` for an empty window), as at 4121d0a,
  where Go's `cursorBeforeLatestN` gives none, and no test refuses it.
  Delivery differs only when the store's clock moves back past an event's
  expiry; `Debug` (`live_after`) differs for ordinary inputs. Test needed:
  in `crates/gotoes-memorystore/src/live/start_tests.rs`, live `LatestN`
  streams that select none and fewer than `n` events, on a clock set back
  past the expiry of an event below the window, deliver that event first
  under Go's cursor (dc5b3bb), or do not deliver it under the
  reported-start rule (whichever the founder chooses, `reviews/R1/cold.md`
  third round, finding 1); or a `Debug` check of such streams before their
  first event.
- `reviews/R1/adversary.md` M2, class (b): `starts` could count "more
  than `n` selected" as `selected.len() >= n`, giving a window of exactly
  `n` a position where Go gives none, and no test refuses it. Test needed:
  the case above with exactly `n` selected (n = 1, one event), by delivery
  on a clock set back or by `Debug`.
