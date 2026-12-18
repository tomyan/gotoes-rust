Commit: 09f8049cea193b26ee1c5e96a693b2f72ea49291
Verdict: fail

Test-adversary review of slice Q2, round 1 of at most 2, against base
b68b223. Work was done in a scratch worktree at 09f8049 with its own
`CARGO_TARGET_DIR`, which has since been removed. Baseline: `cargo nextest
run --workspace --all-targets` ran 2999 tests, all of which passed, in
26.5 s. Each variant below was applied alone and the whole workspace suite
was run against it under `timeout`. Then the tree was restored.

19 wrong implementations were tried. 16 were refused and 3 passed:

- V15, class (a): the fixed-end resume drops the filters.
- V20, class (b): the live start frame's window is not checked against
  `limit`.
- V11, class (b): the start line gives `after` for a start that is not at a
  sequence when the store reports one.

## Variants that passed (class a or b)

### V15: the default resume of a `latest_n` query drops the filters (class a)

`crates/gotoes-client/src/stream/resend.rs:143`

```diff
--- a/crates/gotoes-client/src/stream/resend.rs
+++ b/crates/gotoes-client/src/stream/resend.rs
@@ -140,7 +140,7 @@ impl Resend {
                 .with_start(after.map_or(Start::Beginning, Start::AfterSeq));
             options.limit = None;
             options.to_seq = Some(last.seq);
-            return historical_body(&self.filters, &options).map(Some);
+            return historical_body(&[], &options).map(Some);
         }
```

No test caught it. The window branch builds its own request, separate from
the two branches that `resume.rs` tests with a filter. Every test in
`crates/gotoes-client/tests/client/resume_latest.rs` queries with
`Vec::new()` as the filters. The comment above
`given_a_limit_and_a_historical_read_when_cut_off_then_the_default_keeps_the_read`
says the filters are sent again, but that test checks only `body["options"]`.

Effect: take `latest_n` = 3 over one delivery's quotes, cut off after the
first event. The resumed request asks for every event from the last one
received up to the window's last sequence, with no filter. The client then
yields the quotes of other deliveries until the window's count is reached.
This is the client's default strategy, and an application that filters a
`latest_n` query will meet it on any interrupted response. It ignores an
argument and singles out no input, so it is class (a).

Test needed: in `resume_latest.rs`, a cut-off `latest_n` query with a
filter (for example `Filter::default().with_namespace("quotes")`), asserting
that the resumed body's `filters` equal the first request's, as
`resume.rs:97` does for a query without `latest_n`.

### V20: the live start frame's window is not checked against `limit` (class b)

`crates/gotoes-client/src/stream/live/start.rs:121`

```diff
--- a/crates/gotoes-client/src/stream/live/start.rs
+++ b/crates/gotoes-client/src/stream/live/start.rs
@@ -118,7 +118,7 @@ impl Live {
-        read_window(window, latest_n, asked.limit).map(Some)
+        read_window(window, latest_n, None).map(Some)
```

No test caught it. `live_window::given_latest_n_and_a_window_not_of_section_6_then_it_is_a_malformed_response`
has a single case: a count of 4 for `latest_n` = 3, with no limit. The
historical start line's table, by contrast, has the case "count 3, latest_n
5, limit 2". With this variant, a live stream accepts a start frame whose
window counts more events than its `limit`, and `LiveStart::window` returns
that count to the caller. Only a server that breaks section 7 sends such a
window. The live resume does not use the window. The variant ignores an
argument and takes no intent, so it is class (b), like `reviews/B7/adversary.md` N2.

Test needed: in `crates/gotoes-client/tests/client/live_window.rs`, a case
of a live `latest_n` = 5 stream with `limit` = 2 whose first start frame
carries a window of count 3, which must be refused as a malformed response
("above the 2").

### V11: the start line gives `after` for a start that is not at a sequence when the store reports one (class b)

`crates/gotoes-server/src/routes/query.rs:65`

```diff
--- a/crates/gotoes-server/src/routes/query.rs
+++ b/crates/gotoes-server/src/routes/query.rs
@@ -62,7 +62,7 @@ pub(crate) async fn query<S: EventStore>(
-            after: at_sequence.then(|| opened.after.map_or(0, Seq::get)),
+            after: Some(opened.after.map_or(0, Seq::get)).filter(|_| at_sequence || opened.after.is_some()),
```

No test caught it. `query_start_tests::given_each_start_then_the_start_line_says_where_the_query_starts`
runs on the memory store. For a historical `from_time`, `from_interval_ms` or
`from_latest_schema_type` read, that store reports `None`, and so does the
PostgreSQL store (position 0). The test therefore cannot tell "null because
the start is not at a sequence" from "null because the store gave none". The
variant writes `after` whenever the store reports a sequence, and section 6
(decision 78) requires null for those starts. This is the mistake that
`reviews/B7/adversary.md` V23 made in the stream route. There,
`reported_start_tests::given_a_start_at_no_sequence_then_the_frame_has_an_empty_id_whatever_the_store_reports_and_a_start_too_high_is_refused`
refuses it, and the query route has no counterpart. The server is generic
over `EventStore`, so an application's own store that reports its position
after a time start would get a wrong start line. Neither shipped store does,
so it is class (b).

Test needed: in `crates/gotoes-server/src/routes/query_start_tests.rs`, a
case on a scripted store whose `start_after` reports a sequence for a
`from_time` (and a `from_latest_schema_type`) query. The start line's
`after` must be null.

## Class (c) variants that passed

None.

## Variants the tests refused

| # | Wrong implementation | Refused by |
|---|---|---|
| V01 | `stream/window.rs:61`: `let most = limit.map_or(latest_n, \|limit\| limit.min(latest_n));` becomes `let most = limit.unwrap_or(latest_n);` (the count is checked against the limit alone when there is one) | `gotoes-client stream::window::tests::given_a_limit_and_latest_n_then_the_count_is_checked_against_the_smaller` |
| V02 | `stream/historical.rs`, `next`: the window is recorded again from every resumed response (`Ok(started) => self.resend.set_window(started.window)`), so a resumed response with no window turns the resume into a top-up | `resume_latest::given_fewer_than_n_stored_when_cut_off_then_the_default_yields_the_set_first_selected` |
| V03 | `routes/visible/held.rs`: `read_held` ignores the route's limit (the `held.len() >= limit` break removed), so a filter/map window is counted before the limit | `routes::query_start_tests::given_a_filter_map_then_the_window_counts_the_events_it_passes_within_the_limit` |
| V04 | `gotoes-memorystore/src/query.rs`: the historical window is counted from the latest n before `take(limit)` | `query_start_tests::given_latest_n_then_the_start_line_carries_the_window_of_what_is_sent`; the kit's `Window/Historical/WithALimit` on the memory store and through the client |
| V05 | `gotoes-memorystore/src/window.rs:55`: the live window drops `.take(limit)` | the kit's `Window/Live/WithALimit` (memory store, client contracts, fault tests) |
| V06 | `gotoes-postgres/src/ordered_reader/start.rs:113`: `start_before_latest_n(&query, self.selection.limit)` becomes `start_before_latest_n(&query, None)` | `historical_start_tests::given_latest_n_then_a_historical_read_reports_the_window_it_delivers`; PostgreSQL `kit_tests` and `served_kit_tests` |
| V07 | `ordered_reader/start.rs:85`: an empty window no longer sets `remaining = Some(0)` | `historical_start_tests::given_an_empty_window_when_events_are_appended_after_it_then_the_read_delivers_nothing` |
| V08 | `stream/resend.rs:136`: a cut-off before any event resumes from the beginning, not from one below the window's first sequence | `resume_latest::given_a_cut_off_before_any_event_then_the_default_asks_for_the_window` |
| V09 | `stream/live/start.rs:113`: the window is required on every start frame, a reconnect's too (`.filter(\|_\| self.start == FirstStart::Unread)` removed) | `live_window::given_latest_n_then_the_first_start_frames_window_is_kept_through_a_reconnect`, `live_window::given_a_reconnects_start_frame_with_a_window_then_it_is_not_read`, `live_limit::given_a_limit_when_a_connection_closes_then_the_reconnect_sends_what_remains` |
| V10 | `stream/resend.rs:97`: `historical_remaining` ignores the window and uses the smaller of `latest_n` and `limit` | `resume_latest::given_an_empty_window_then_the_stream_ends_without_reading_further`, `resume_latest::given_fewer_than_n_stored_when_cut_off_then_the_default_yields_the_set_first_selected` |
| V12 | `gotoes-postgres/src/store/latest_window.rs:64`: the first and last `created` columns swapped (`end(1, 4)`, `end(2, 3)`) | PostgreSQL `kit_tests` and `served_kit_tests` |
| V13 | `gotoes-memorystore/src/query.rs`: a historical read reports `after: None` for every start | `live::reported_start_tests::given_a_historical_read_then_it_reports_the_live_reads_start`, `query_start_tests::given_each_start_then_the_start_line_says_where_the_query_starts`, the kit's live-start cases |
| V16 | `gotoes-memorystore/src/window.rs:50`: the live window is taken over every stored event, not the selection (filters ignored) | `routes::stream::start_tests::given_latest_n_then_the_stream_starts_where_the_store_says`; the kit's `Window/Live/WithFilters` |
| V17 | `gotoes-postgres/src/ordered_reader/live.rs:63`: a live `LatestN` stream with no events at its bound reports no window, not an empty one | PostgreSQL `kit_tests` and `served_kit_tests` (`Window/Live/NoneStored`) |
| V18 | `stream/resend.rs:141`: the fixed-end resume keeps the query's `limit` (`options.limit = None` removed) | `resume_latest::given_a_cut_off_before_any_event_then_the_default_asks_for_the_window`, `resume_latest::given_a_limit_and_a_historical_read_when_cut_off_then_the_default_keeps_the_read` |

The diffs of the refused variants are as the table states. Each one was a
one- to four-line edit, at the file and line given, to the code at 09f8049.

## Notes

- The SQL text of the window query is tested exactly
  (`query_sql/tests.rs`). So a window query that orders `created` the same
  way for both ends, or takes the newest `limit` in place of the oldest,
  is refused there, and no variant of it was run.
- The cold review (`reviews/Q2/cold.md`) found faults in the committed code
  itself, not variants: a historical PostgreSQL window that is not bounded
  by the contiguous watermark, and a live PostgreSQL stream ended at its
  limit that refuses `start_after` and `window`. This review does not
  repeat them.
