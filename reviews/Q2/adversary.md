Commit: 440909b35c1b6f64765cf9762d804c74091125b5
Verdict: capped

Test-adversary review of slice Q2, round 2 of 2 (the last round), against
base b68b223. Round 1 reviewed 09f8049. This round's work was done in a
scratch worktree at 440909b with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=2`. The worktree has since been removed. Baseline:
`cargo nextest run --workspace --all-targets` ran 3004 tests, all of which
passed, in 31.5 s. Each variant was applied alone and the whole workspace
suite was run against it under `timeout` with `--no-fail-fast`. Then the
tree was restored.

The three round-1 survivors are now refused. 20 new wrong implementations
were tried against the code changed since round 1. 16 were refused, 3
passed in class (b), and one passed that I class (a) only for its effect
on checkpoints (N4). A further variant (N16) turned out to be equivalent
and is listed under Notes.

- N4, class (a): the `LatestN` start's advance does not anchor, so it
  records no checkpoint.
- K6, class (b): the kit checks only whether a start is reported, not its
  value.
- K2, class (b): the kit checks the start of a historical window only.
- K1, class (b): the kit does not check the start when the window is
  empty.

## Round-1 survivors

| # | Round-1 variant, applied again | Refused by |
|---|---|---|
| V15 | `stream/resend.rs`: the fixed-end resume sends `historical_body(&[], &options)` | `gotoes-client::client resume_latest::given_filters_when_cut_off_then_the_default_resume_sends_them_again` |
| V20 | `stream/live/start.rs`: `read_window(window, latest_n, None)` | `gotoes-client::client live_window::given_latest_n_and_a_limit_then_a_window_above_the_limit_is_a_malformed_response` |
| V11 | `routes/query.rs`: `after` written whenever the store reports a sequence | `gotoes-server routes::query_start_tests::given_a_start_with_no_sequence_then_the_start_line_has_no_after_whatever_the_store_reports` |

## Variants that passed (class a or b)

### N4: the `LatestN` start's advance does not anchor the read (class a)

`crates/gotoes-postgres/src/ordered_reader/start.rs:55`

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
@@ -52,7 +52,6 @@ impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
     async fn latest_n_start(&mut self) -> Result<i64, Error> {
-        self.anchored = true;
         while self.advance().await? == super::AfterAdvance::Again {}
```

No test caught it. `advance` records a checkpoint only when `anchored` is
set (`record_if_anchored`). `anchored` is false until `start` sets it after
`latest_n_start` returns. Without this line, therefore, the advance over
every visible sequence records no checkpoint. After the advance, the
watermark is already at the top of the table, so the batches that follow
do not move it, and they record nothing either. A historical `latest_n`
read over a table thousands of rows above the persisted watermark then
leaves no checkpoint. I confirmed this with a temporary test, removed with
the worktree: on a new table holding 3000 rows, one `LatestN(2)` read wrote
a checkpoint at 440909b and wrote none with the variant.

Effect: no event, window or start changes. What changes is the durable
checkpoint. A new store on that table, and every other reader, scans the
contiguity check from the older persisted watermark (the cost that
`watermark_read_tests` bounds for other reads). An erased row above the
old watermark is no longer known to be below a checkpoint. The commit's
own doc comment says the advance holds for the whole table "as its batches
would", and batches record checkpoints, so recording one is behaviour the
slice adds. Go's `LatestN` read, which starts above the persisted watermark
and so is not anchored, records none either. Dropping one line is a
careless mistake, and the input (any historical `latest_n` read on a busy
table) is realistic, so I class it (a). Its effect is on checkpoints and
read cost, not on results returned.

Test needed: in
`crates/gotoes-postgres/src/database_tests/read_tests/watermark_read_tests.rs`,
`bulk_insert(&table, 3000)`, read with `Start::LatestN(2)` to the end, and
assert that `checkpoint_watermarks(&table)` is not empty. Better, assert
that it holds a checkpoint at or above 3000 minus `CHECKPOINT_INTERVAL`.

### K6: the kit checks only whether a start is reported (class b)

`crates/gotoes-testkit/src/contract/window.rs:114`

```diff
--- a/crates/gotoes-testkit/src/contract/window.rs
+++ b/crates/gotoes-testkit/src/contract/window.rs
@@ -111,7 +111,7 @@ where
-    assert_eq!(start, before_first, "the start of the window {window:?}");
+    assert_eq!(start.is_some(), before_first.is_some(), "the start of the window {window:?}");
```

No test caught it. Only `fault_tests::all_stores_runs_each_case` tests the
start check, with two faults. `StartAboveByOne` fails `FewerThanN`, where
the right start is none and the fault reports `Some(1)`. `StartAlwaysNone`
fails `MoreThanN`, where the fault reports none. Both faults change whether
a start is present, so a check that compares only presence still refuses
both. With the variant, a store whose `LatestN` start is present but wrong
(off by one, or the reader's position) passes every window case. For a
live `LatestN` stream, the window case is the kit's only check of the start
(`live_start.rs` leaves `LatestN` to each store). The two shipped stores
have their own tests. Only an application's own `EventStore`, tested with
the kit, would get a wrong pass. So it is class (b), as round 1's V11 was.

Test needed: in
`crates/gotoes-testkit/src/contract/fault_tests/window_tests.rs`,
`fails_in(Fault::StartAboveByOne, |f| Box::pin(window::more_than_n(f, Delivery::default())), "Window/Historical/MoreThanN")`
and the same with `Delivery::Live` and `"Window/Live/MoreThanN"`. I checked
this pair against K6 in the worktree: it refuses K6 and passes at 440909b.

### K2: the kit checks the start of a historical window only (class b)

`crates/gotoes-testkit/src/contract/window.rs:84`

```diff
--- a/crates/gotoes-testkit/src/contract/window.rs
+++ b/crates/gotoes-testkit/src/contract/window.rs
@@ -81,7 +81,7 @@ async fn window_and_events<S: EventStore>(
-    let window = reported_window(&mut stream).await;
+    let window = if historical { reported_window(&mut stream).await } else { tokio::time::timeout(DEADLINE, stream.window()).await.expect("window").expect("window") };
```

No test caught it. Every fault that exercises the start check fails first
in a `Window/Historical/...` case, so nothing shows that the live cases
check the start. The live start of a `LatestN` stream is what the cold
review found broken in the PostgreSQL store (ended at its limit). The kit's
check is the only contract test of it. Class (b), for the same reason as
K6.

Test needed: the `Delivery::Live` half of the K6 test above
(`Window/Live/MoreThanN` under `StartAboveByOne`). I checked it against K2:
it refuses K2.

### K1: the kit does not check the start of an empty window (class b)

`crates/gotoes-testkit/src/contract/window.rs:114`

```diff
--- a/crates/gotoes-testkit/src/contract/window.rs
+++ b/crates/gotoes-testkit/src/contract/window.rs
@@ -111,7 +111,9 @@ where
-    assert_eq!(start, before_first, "the start of the window {window:?}");
+    if window.and_then(|window| window.first()).is_some() {
+        assert_eq!(start, before_first, "the start of the window {window:?}");
+    }
```

No test caught it. The doc comment of `window_and_events` says the start
must be none for an empty window. The variant skips the check there, so a
store that reports a sequence for `latest_n` on a store holding nothing
passes `NoneStored`. No fault test runs `NoneStored` under a start fault.
Class (b): only an application's own store that reports a start with no
events would get a wrong pass.

Test needed: in `fault_tests/window_tests.rs`,
`fails_in(Fault::StartAboveByOne, |f| Box::pin(window::none_stored(f, Delivery::default())), "Window/Historical/NoneStored")`
and its `Delivery::Live` counterpart. `StartAboveByOne` reports `Some(1)`
for no start. I checked it against K1 (and K2): it refuses both and passes
at 440909b.

## Class (c) variants that passed

None.

## Variants the tests refused

| # | Wrong implementation | Refused by |
|---|---|---|
| N1 | `ordered_reader/start.rs:38`: the `LatestN` branch is never taken (`if false && matches!(...)`), so the window is selected from the table as it stands, not bounded by the watermark (round 1's code) | `read_tests::historical_start_tests::given_an_append_held_below_the_newest_then_the_window_waits_for_it_and_holds_what_is_delivered` |
| N2 | `ordered_reader/start.rs:56`: one advance in place of the loop (`self.advance().await?;`) | the same test |
| N3 | `ordered_reader/start.rs:56`: no advance; the window is bounded by the persisted watermark | PostgreSQL `kit_tests` (14 tests failed) |
| N5 | `ordered_reader/start.rs:44-45`: `anchored` computed after the watermark is raised to the start, so it is always true | `read_tests::watermark_read_tests::given_a_read_starting_above_a_held_sequence_when_it_reads_far_then_it_records_no_checkpoint` |
| N6 | `ordered_reader/start.rs:45`: the watermark is not raised to the start | `read_tests::seam_tests::given_a_start_above_the_upper_bound_then_the_read_ends_without_reading`, `live_tests::erasure_tests::health_tests::given_a_store_read_only_at_start_when_a_historical_reads_fill_that_does_not_wait_is_accepted_then_the_store_is_ok`, one more |
| N7 | `ordered_reader/start.rs:62`: an empty table gives no window (`self.window = Some(StartWindow::Empty)` removed) | PostgreSQL `kit_tests` and `served_kit_tests` (`NoneStored`) |
| N8 | `ordered_reader/start.rs:57`: the bound is one below the watermark | `historical_start_tests::given_latest_n_then_a_historical_read_reports_the_window_it_delivers` and 10 others |
| N15 | `ordered_reader/start.rs:58`: the window is selected with `to_seq` replaced by the watermark and not restored, not lowered to it | `read_tests::basic_tests::given_a_start_after_a_sequence_or_at_the_latest_n_then_the_read_begins_where_go_begins_it` |
| N9 | `store_stream.rs:188`: the ended live stream's start is not kept (`self.known = stream.started();` removed) | `live_tests::reported_start_tests::given_a_stream_ended_at_its_limit_then_it_still_reports_its_start_and_window` |
| N12 | `store_stream.rs:188`: the ended stream keeps its start but not its window | the same test |
| N11 | `live_stream/start.rs`, `started`: a resolved start is taken from `self.table.position()` (where the stream has read to), not from the resolution | the same test, and `reported_start_tests::given_a_stream_that_has_delivered_then_it_still_reports_its_start` |
| N10 | `live_stream/start.rs`, `started`: the `Now` and `AfterSeq` arms dropped, so every start waits for its resolution | `reported_start_tests::given_a_reader_not_ready_then_now_and_after_seq_report_at_once_and_latest_n_waits` |
| N13 | `live_stream/start.rs`, `start`: the early return of `started()` removed, so every start resolves | the same test |
| K4 | `contract/window.rs:114`: `assert!(start <= before_first)` | `contract::fault_tests::all_stores_runs_each_case` |
| K7 | `contract/window.rs:114`: the start fetched but not compared | `contract::fault_tests::all_stores_runs_each_case` |

## Notes

- N16, `ordered_reader/start.rs:57`, `Seq::try_from(self.watermark.max(1))`
  (an empty-table start selects the latest N at or below 1), passed. It
  is equivalent: a watermark of 0 means sequence 1 has no visible row,
  so the selection is empty and the window is `Empty` with start 0, as
  in the commit. It is not counted.
- The client and server source did not change since round 1, apart from
  test files. Round 1's refused variants of that code were not run again.

## Entries for TIDY.md

- `reviews/Q2/adversary.md` N4, class (a): the historical `LatestN` start
  in `crates/gotoes-postgres/src/ordered_reader/start.rs` records no
  checkpoint when `self.anchored = true` is dropped. Test needed: in
  `database_tests/read_tests/watermark_read_tests.rs`, a `LatestN(2)` read
  over 3000 bulk-inserted rows leaves a checkpoint
  (`checkpoint_watermarks` not empty).
- `reviews/Q2/adversary.md` K6, class (b): the kit's window cases
  (`crates/gotoes-testkit/src/contract/window.rs`) refuse a start that is
  present but wrong only if the check compares the value. Test needed:
  in `contract/fault_tests/window_tests.rs`, `Window/Historical/MoreThanN`
  and `Window/Live/MoreThanN` fail under `Fault::StartAboveByOne`.
- `reviews/Q2/adversary.md` K2, class (b): the kit's live window cases
  need not check the start. Test needed: the `Window/Live/MoreThanN` case
  under `Fault::StartAboveByOne`, as for K6.
- `reviews/Q2/adversary.md` K1, class (b): the kit's `NoneStored` cases
  need not check the start. Test needed: in
  `contract/fault_tests/window_tests.rs`, `Window/Historical/NoneStored`
  and `Window/Live/NoneStored` fail under `Fault::StartAboveByOne`.
