Commit: 4121d0a8760f6dc9dc00dcb3b39f1b15ae8f4d7c
Verdict: capped

# Test-adversary review, slice R1, round 2

Base d7b0ab9. Worked in a worktree of 4121d0a with its own target
directory (`CARGO_BUILD_JOBS=2`). Baseline: `cargo nextest run -p
gotoes-memorystore -p gotoes-server -p gotoes-client -p gotoes-postgres -p
gotoes-testkit`, 2108 passed (PostgreSQL through the nextest setup
script). Each attempt below was applied alone, run with `cargo nextest run
--no-fail-fast` on the crates named, then reverted.

All nine round-1 survivors are now refused. Of fifteen new wrong
implementations, one passed: N1, class (a).

## Round-1 survivors, run again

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

## Wrong implementations that passed

### N1. PostgreSQL: an empty live `LatestN` reports the highest sequence assigned at the first poll, not the open's bound (class a)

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

## Wrong implementations that were caught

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

## Class (c) variants that passed

None were attempted. One point for the founder, not run: in the kit case
`latest_of_schema_type`, the one-filter-with-a-namespace case uses the
namespace `domain`, which every event in the case has. A store that
reported one below the latest event of the type in the whole table, and not
one below the filter's own boundary, would pass that case. Writing it would
take a second boundary query next to the one the selection already makes,
which is a deliberate edit. A case whose namespace (or aggregate) filter
leaves out the latest event of the type would refuse it.

## Entries for TIDY.md

- `reviews/R1/adversary.md` N1, class (a): PostgreSQL's live `LatestN`
  stream that matches nothing could report the highest sequence assigned
  at its first poll in place of the open's bound, and no test refuses it.
  Test needed: in `database_tests::live_tests::reported_start_tests`, an
  empty live `LatestN` stream opened with an append held above the
  reader's watermark reports the watermark at the open, then delivers the
  held event (the probe in N1). Alternatively, a kit case in which a
  matching event is appended after the open and before `start_after`.
