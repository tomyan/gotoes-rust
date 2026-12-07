Commit: fcc11be9ac6c69becf3459e3a10b07db41cabb4e
Verdict: capped

# Test adversary, slice T12, round 2 (the last round)

Confirm at fcc11be (no new round): `git diff --stat 709fa09 fcc11be` lists
only `PLAN.md`, `TIDY.md` and `reviews/T12/` (`adversary.md`, `cold.md`,
`fidelity.md`), from the merge of main 63c571c that adds decisions 65 and
66. No code or test changed, so the attempts and results below, made at
709fa09, hold at fcc11be. `TIDY.md`, "2026-12-06, slice T12" item 7, names
`reviews/T12/adversary.md` for K1, class (a), with the test that would
refuse it. The verdict stays `capped`.

Scope: the code changed since round 1 (`git diff 5f16a45 709fa09 -- crates`):
gotoes-server's `src/frame.rs` (`start_frame`, `error_frame`,
`STREAM_END_FRAME`, moved from `routes/stream/frames.rs`), `src/one_line.rs`
(moved to the crate root), `src/routes/filter_limits.rs` (moved from
`routes/query.rs`, now used by both the query and the stream route);
gotoes's `go_seq` in `src/error.rs` and `src/error/write_types.rs`
(`go_types.rs` renamed); gotoes-testkit's `lifecycle_close.rs` (now naming
`CLOSE_WAKE_BOUND`) and the D6 fault change (`Fault::LiveFromNow` in
`faulty_store_tests.rs` and `faulty_stream_tests.rs`). The test-support
`serve_router` in gotoes-server's `tests/support/serve.rs` was read; it is
test code with no behaviour of the crate to weaken.

Method: worktree at 709fa09. Baseline: `cargo nextest run --workspace`
ran 2179 tests and all passed. Each variant was applied on its own and the
packages it affects were run with `cargo nextest run --no-fail-fast -p ...`
under `timeout 590`, with `CARGO_BUILD_JOBS=4`. The worktree was reset after
each run.

## D6 check

D6, `delivered_while_started` opening its stream before it stores the first
event:

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -116,8 +116,8 @@ pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
             let store = factory.unstarted(ManualClock::default()).await;
             started(factory, &store).await;
             // Go's order: the first event is stored before the stream opens.
-            let first = append(&store, ordering("first", "a")).await;
             let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
+            let first = append(&store, ordering("first", "a")).await;
             next_is::<F::Store>(&mut events, "first", first).await;
```

Refused by:
- `gotoes-testkit` `contract::fault_tests::delivered_while_started_reads_what_was_stored_before_the_open`
  (the gotoes-testkit and gotoes-memorystore run took 4.6 s in all; the
  case fails at once on the ended stream, not at its deadline).

Note, not a survivor: the fault applies only when event 1 is already stored
when the query opens (`self.inner.event_by_seq(crate::seq(1)).await.is_ok()`).
That guard is what lets the test tell the two orders apart. Without it,
the fault ends every live query from the beginning, and D6 is no longer
refused (the run with both edits passed, 330 of 330). Removing only the
guard changes no test result (165 of 165 passed). This is test scaffolding,
not behaviour of the crate, and the guard is correct as it stands. The only
check on it is putting D6 back, as done here.

## Attempts on the changed code

### F1. `start_frame` writes 1, not 0, before the first event

```diff
--- a/crates/gotoes-server/src/frame.rs
+++ b/crates/gotoes-server/src/frame.rs
-    let id = start.map_or(0, Seq::get);
+    let id = start.map_or(1, Seq::get);
```

Refused by (23 tests), among them:
- `routes::stream::start_tests::given_no_start_then_the_stream_starts_after_0_and_makes_one_query`
- `routes::stream::start_tests::given_from_now_on_an_empty_store_then_the_stream_starts_after_0`
- `routes::stream::request_tests::given_an_empty_or_zero_last_event_id_then_it_is_no_resume_or_a_resume_from_the_first_event`

### F2. `start_frame` without the blank line that ends the frame

```diff
-    Bytes::from(format!("id: {id}\n\n"))
+    Bytes::from(format!("id: {id}\n"))
```

Refused by (35 tests), among them:
- `routes::stream::frames_tests::given_a_stored_event_then_the_frames_and_headers_are_the_protocols`
- `routes::stream::start_tests::given_a_since_sequence_then_the_stream_starts_after_it`

### F3. `STREAM_END_FRAME` with empty data in place of `{}`

```diff
-pub(crate) const STREAM_END_FRAME: &[u8] = b"event: gotoes.stream_end\ndata: {}\n\n";
+pub(crate) const STREAM_END_FRAME: &[u8] = b"event: gotoes.stream_end\ndata: \n\n";
```

Refused by:
- `routes::stream::frames_tests::given_a_store_that_ends_then_stream_end_is_sent`
- `routes::stream::frames_tests::given_a_start_at_or_after_to_sequence_then_stream_end_follows_the_start_frame`
- `routes::stream::frames_tests::given_a_to_sequence_when_it_is_reached_then_stream_end_is_sent_and_the_body_ends`
- `routes::stream::start_tests::given_from_now_and_a_to_sequence_below_the_newest_match_then_the_stream_ends_at_once`

### F4. `error_frame` names the event `error`, not `gotoes.error`

```diff
-    let mut frame = b"event: gotoes.error\ndata: ".to_vec();
+    let mut frame = b"event: error\ndata: ".to_vec();
```

Refused by:
- `routes::stream::frames_tests::given_an_unstarted_store_then_gotoes_error_is_sent_and_the_body_ends`
- `routes::stream::frames_tests::given_a_sequence_above_the_protocols_highest_then_gotoes_error_internal_is_sent`
- `gotoes-server::errors` `stand_in::given_an_error_on_a_live_stream_then_the_client_has_its_fields`
- `gotoes-server::stream` `live::given_an_unstarted_store_then_the_client_returns_gotoes_error_and_does_not_reconnect`

(Dropping `one_line` from `error_frame` was not tried as a wrong
implementation: `serde_json::to_vec` writes compact JSON, which holds no raw
CR or LF, so the bytes do not change.)

### F5. `one_line` replaces LF but not CR

```diff
--- a/crates/gotoes-server/src/one_line.rs
+++ b/crates/gotoes-server/src/one_line.rs
-        if matches!(*byte, b'\n' | b'\r') {
+        if matches!(*byte, b'\n') {
```

Refused by:
- `routes::scripted_answer_tests::given_a_payload_with_carriage_returns_then_each_line_holds_one_json_value_and_none`

### F6. The stream route writes event data without `one_line`

```diff
--- a/crates/gotoes-server/src/routes/stream/frames.rs
+++ b/crates/gotoes-server/src/routes/stream/frames.rs
-    Ok(event_frame(seq, schema_type, &one_line(data)))
+    Ok(event_frame(seq, schema_type, &data))
```

Refused by:
- `routes::stream::frames_tests::given_an_error_after_an_event_then_gotoes_error_carries_its_kind_and_the_body_ends`

### L1. Filter count compared with `>=`

```diff
--- a/crates/gotoes-server/src/routes/filter_limits.rs
+++ b/crates/gotoes-server/src/routes/filter_limits.rs
-    if filters.len() > ReadGrant::MAX_BRANCHES {
+    if filters.len() >= ReadGrant::MAX_BRANCHES {
```

Refused by:
- `routes::query_tests::given_more_filters_or_values_than_the_limits_then_it_is_invalid_request`

### L2. Values per list compared with `>=`

```diff
-            if values > ReadGrant::MAX_SELECTOR_VALUES {
+            if values >= ReadGrant::MAX_SELECTOR_VALUES {
```

Refused by:
- `routes::query_tests::given_more_filters_or_values_than_the_limits_then_it_is_invalid_request`

### L3. `aggregate_ids` not counted

```diff
-            ("aggregate_ids", filter.aggregate_ids.len()),
```

Refused by:
- `routes::query_tests::given_more_filters_or_values_than_the_limits_then_it_is_invalid_request`

### L4. Only the first filter's lists are counted

```diff
-    for (position, filter) in filters.iter().enumerate() {
+    for (position, filter) in filters.iter().enumerate().take(1) {
```

Refused by:
- `routes::query_tests::given_more_filters_or_values_than_the_limits_then_it_is_invalid_request`

### L5. The message counts filters from 1

```diff
-                    "field `filters[{position}].{name}` has {values} values; at most {} are accepted",
+                    "field `filters[{}].{name}` has {values} values; at most {} are accepted", position + 1,
```

Refused by:
- `routes::query_tests::given_more_filters_or_values_than_the_limits_then_it_is_invalid_request`

### S1. The stream route no longer checks the filter limits

```diff
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
-    check_filter_limits(&request.filters)?;
+    let _ = check_filter_limits;
```

Refused by:
- `routes::stream::request_tests::given_a_query_string_that_cannot_be_read_then_it_is_refused_before_any_query`
  (65 filters, `65 filters` in the message)

### G1, G2. `go_seq` writes -1 or 1 for no sequence

```diff
--- a/crates/gotoes/src/error.rs
+++ b/crates/gotoes/src/error.rs
-    seq.map_or(0, Seq::get)
+    seq.map_or(-1, Seq::get)
```

```diff
-    seq.map_or(0, Seq::get)
+    seq.map_or(1, Seq::get)
```

Each refused by:
- `gotoes` `error::write_types_tests::given_an_existing_event_then_the_text_names_its_sequence_or_0_for_none`
- `gotoes` `error::write_types_tests::given_a_conflict_then_the_text_names_the_sequence_and_reason_and_both_are_read_back`
- `gotoes` `error::write_types_tests::given_a_replica_behind_then_the_text_names_the_endpoint_and_both_sequences`
- `gotoes` `error::write_types_tests::given_a_sequence_above_the_highest_then_the_text_names_both`

### K1. `blocked_read_woken` waits the kit's 5 s `DEADLINE` in place of `CLOSE_WAKE_BOUND` (1 s). PASSED.

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -43,7 +43,7 @@ pub(super) async fn blocked_read_woken<F: LifecycleFactory>(factory: &F) {
 
         factory.close(&store).await;
 
-        let (first, mut events) = tokio::time::timeout(CLOSE_WAKE_BOUND, reading)
+        let (first, mut events) = tokio::time::timeout(DEADLINE, reading)
             .await
             .unwrap_or_else(|_| {
                 panic!("the blocked read was not woken within {CLOSE_WAKE_BOUND:?}")
```

No test caught it: gotoes-testkit and gotoes-memorystore, 330 of 330
passed. The two fault tests on this case
(`blocked_read_refuses_a_stream_that_outlives_the_close`, under
`Fault::StreamsOutliveClose`, and `blocked_read_reads_again_after_the_close`,
under `Fault::EndAfterError`) use stores that never wake the read, or that
wake it with the wrong item, so 5 s fails them just as 1 s does. No fault
wakes the read late, after the bound and before `DEADLINE`.

Class (a). `DEADLINE` is imported in the same file and used a few lines
below for the next read, so an author can type it here without meaning to.
The case is part of the published kit: once weakened, it passes a store
whose close wakes a blocked live read up to 5 s late, against Go's
`closeWakeBound` of 1 s (`stream_lifecycle_contract.go`). A store that
polls for close every 2 s is a realistic store of that kind, and its
implementer relies on the kit to refuse it.

Test needed: a fault in `faulty_tests.rs` and `faulty_store_tests.rs`
(e.g. `Fault::LateCloseWake`) whose close wakes a blocked live read only
after a delay between `CLOSE_WAKE_BOUND` and `DEADLINE` (2 s, say), and
`refused!(blocked_read_refuses_a_store_that_wakes_it_after_the_bound: Plain(Fault::LateCloseWake), lifecycle_close::blocked_read_woken);`
in `fault_tests.rs`. On the correct case it fails at 1 s, so the test takes
about a second.

## Round 1's ten variants, re-checked

Each was put back at 709fa09 (the same edits as in round 1, the files
unmoved) and run on gotoes, gotoes-protocol, gotoes-server and
gotoes-client. All ten are still refused:

1. `WaitTimeout` name misspelt: `gotoes` `error::tests::given_each_kind_then_its_name_is_the_variant_in_snake_case`.
2. `ErrorKind::WaitTimeout` unpaired: `gotoes-protocol` `error_body::tests::given_each_kind_then_its_store_kind_is_the_go_error_section_10_names`, `gotoes-client::client` `errors::given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for`.
3. `wire_kind` without `WaitTimeout`: `routes::error_body_tests::given_each_store_kind_with_its_details_then_the_wire_kind_stands_for_it`, `routes::wait_tests::given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`.
4. `WaitTimeout` only off the batch route: `routes::error_body_tests::given_each_store_kind_with_its_details_then_the_wire_kind_stands_for_it`.
5. Store's `WaitTimeout` treated as the route's limit: `routes::wait_tests::given_the_stores_own_deadline_before_the_limit_then_it_is_wait_timeout_with_its_text`.
6. `<=` against the limit: `routes::wait_tests::given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` and two others.
7. Empty `Last-Event-ID` read as a value: `resume::tests::given_no_header_or_an_empty_one_then_there_is_no_resume` and two others.
8. Any value below 1 read as the beginning: `resume::tests::given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text` and others.
9. `InvalidLastEventId` drops its source: `request_error::tests::given_an_invalid_last_event_id_then_its_source_is_the_reason_it_carries` and others.
10. `LastEventIdNotText` given its own text: `request_error::tests::given_each_refusal_then_its_text_and_source_are_as_go_answers` and others.

## Surviving variants

- K1, class (a): `blocked_read_woken` waiting `DEADLINE` in place of
  `CLOSE_WAKE_BOUND`. Test needed: the late-wake fault test described under K1.

## Class (c) variants that passed

None were written or found.

## Entries for TIDY.md

- `reviews/T12/adversary.md`, K1, class (a): gotoes-testkit's
  `lifecycle_close::blocked_read_woken` can wait the kit's `DEADLINE` (5 s)
  in place of `CLOSE_WAKE_BOUND` (1 s) and every test still passes, so the
  kit would accept a store whose close wakes a blocked live read late. Test
  needed: a fault (e.g. `Fault::LateCloseWake`) that wakes the blocked read
  about 2 s after the close, and
  `refused!(blocked_read_refuses_a_store_that_wakes_it_after_the_bound: Plain(Fault::LateCloseWake), lifecycle_close::blocked_read_woken);`
  in `fault_tests.rs`.
