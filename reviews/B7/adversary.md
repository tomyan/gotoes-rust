Commit: e145133e2fcbfff739ec26435780e626dbe9e61a
Verdict: fail

# Slice B7: test adversary, round 1

Base 741cdd34324dc2ecaa9c5249f1981418e47baa53. Each variant was applied in a
scratch worktree (own `CARGO_TARGET_DIR`) and run against
`cargo nextest run -p gotoes-client -p gotoes-server --no-fail-fast`
(535 tests, all pass on the commit as reviewed). The PostgreSQL tests in
`database_tests` were not run against variants: every server variant below
is either caught by the server's own tests or lives in code the PostgreSQL
test exercises in the same way as the memory-store test.

## Variants that passed (class a or b)

### V22: the too-large start check skipped for a start at no sequence (class b)

```diff
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
-    if let Some(seq) = start.filter(|seq| !may_issue(*seq)) {
+    if let Some(seq) = start.filter(|seq| at_sequence && !may_issue(*seq)) {
```

No test caught it. An author could add the guard thinking "no `id` is
written, so there is nothing to check". The doc comment on `started` says a
start above the protocol's highest sequence is `gotoes.error` (`internal`)
in place of the start frame, whatever the form. With this variant, a store
that reports such a start for `from_time`, `from_interval` or
`from_latest_schema_type` gets `id:` and then the stream goes on, so the
client's `start_after` returns `Ok(None)` and not the error. Both shipped
stores report `None` for these starts, and the input needs a sequence above
2^53 - 1, so this is class (b).
`reported_start_tests::given_a_start_above_the_protocol_highest_sequence_then_gotoes_error_internal_is_sent_in_its_place`
only uses the query `{}`.

Test needed: in `crates/gotoes-server/src/routes/stream/reported_start_tests.rs`,
use the `Starting` store reporting `MAX_SEQUENCE + 1` with each of the
`from_time`, `from_interval_ms` and `from_latest_schema_type` queries, and
assert `gotoes.error` with kind `internal` in place of the start frame and
then the end of the response.

### V23: the frame form decided by what the store reports, not by the selector (class b)

```diff
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
-    let frame = if at_sequence {
+    let frame = if at_sequence || start.is_some() {
```

No test caught it. This is a plausible reading of "an empty id when the
stream has no sequence" ("send the sequence if the store has one"). The
slice's own record (TIDY.md, B7 item 1(a)) says the route sends `id:` for
the three starts "whatever the store reports", and section 7 makes the form
depend on the selector. Every test of those starts runs against a store
that reports `None` for them (the spy store, the memory store and
PostgreSQL), so nothing tells the two rules apart. The variant changes
results only for an `EventStore` other than the two shipped ones that
reports a position for these starts. For example, a store could resolve
`from_latest_schema_type` to the position before the newest event of the
type, which `LiveStart`'s contract allows. That is class (b).

Test needed: in `reported_start_tests.rs`, the `Starting` store reporting
`Some(seq)` (for example 2, and `MAX_SEQUENCE`) with each of the three
queries, asserting the start frame is exactly `id:\n\n`. The same test can
cover V22.

## Variants that a test caught

| # | Wrong implementation (diff) | Caught by |
|---|---|---|
| V1 | `live.rs` open loop: `if live.start == FirstStart::Unread => continue` becomes `if live.last_id.is_none() => continue` (the old condition, left in place; an empty start frame does not end the opening, so `query_events` waits for the first event) | `gotoes-server::stream unsequenced_start::given_a_stream_from_a_time_cut_before_its_first_event_then_the_reconnect_yields_only_the_events_from_the_time` (timeout) |
| V2 | `frame.rs`: `if id.is_empty()` becomes `if id.trim().is_empty()` | `stream::frame::tests::given_frames_of_no_form_then_each_is_malformed` |
| V3 | `starts_at_sequence`: adds `Start::Now` to the unsequenced starts | 8 tests, e.g. `start_tests::given_from_now_then_the_stream_starts_after_the_store_highest_sequence_unfiltered` |
| V4 | adds `Start::LatestN(_)` to the unsequenced starts | `start_tests::given_latest_n_then_the_stream_starts_where_the_store_says`, `authorised_tests::given_a_selector_start_when_the_first_selected_event_is_left_out_then_the_start_frame_is_the_store_start` |
| V5 | leaves out `Start::LatestOfSchemaType(_)` | `start_tests::given_from_latest_schema_type_then_the_start_frame_has_an_empty_id_and_the_stream_delivers_from_its_newest_event` |
| V6 | leaves out `Start::Interval(_)` | `start_tests::given_a_start_time_then_the_start_frame_has_an_empty_id_and_the_stream_delivers_from_the_time` |
| V7 | `StartFrame::NoSequence` writes `id: \n\n` | the two `start_tests` above |
| V9 | `start_frame`: `&& id != Some(last)` becomes `&& id.is_some_and(\|id\| id != last)` (an empty start frame accepted after `Last-Event-ID`) | `live_empty_start::given_a_resumed_start_frame_with_an_empty_id_then_it_is_a_response_error` |
| V10 | `start_frame`: for an empty id, records the start and returns before `self.delay = FIRST_WAIT` | `live_empty_start::given_reconnects_that_send_only_an_empty_start_frame_then_each_waits_100_ms_again` |
| V15 | `self.last_id = id` becomes `self.last_id = Some(id.unwrap_or(0))` (empty read as 0) | 3 `live_empty_start` tests and `unsequenced_start` |
| V20 | `start()`: `FirstStart::Read(None)` reported as a malformed response | 5 `live_empty_start` tests and `unsequenced_start` |
| V21 | `at_sequence` taken from the request's own start, ignoring `Last-Event-ID`: `read_request(head.uri.query(), None).map_or(true, \|(_, wire)\| starts_at_sequence(&wire.start))` | `start_tests::given_a_last_event_id_on_a_query_from_a_time_an_interval_or_a_schema_type_then_the_start_frame_has_its_sequence`, `request_tests::given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it`, `unsequenced_start` |

## Equivalent variants (not wrong)

- V8: `if self.start == FirstStart::Unread` becomes `if true` in
  `start_frame`. The start is read once, in `Live::opened`, and is not read
  again after the stream opens, so overwriting it later changes nothing.
- V14: `self.last_id = id` becomes `self.last_id = id.or(self.last_id)`. The
  check above returns early whenever `last_id` is set and `id` differs, so
  `last_id` is already `None` or equal to `id`.

## Class (c) variants that passed

None.

## Summary

The client side (frame parsing, `Last-Event-ID` handling, the reconnect
wait, the start reported, the error in place of the start frame) refused
every variant tried. On the server, the choice of selectors and the
resume case are well covered. Two server variants pass: both concern a
store whose `start_after` reports `Some` for a `from_time`,
`from_interval` or `from_latest_schema_type` stream, which no test uses.
One `reported_start_tests` case over the three queries, with the
`Starting` store reporting a sequence (and `MAX_SEQUENCE + 1`), would
refuse both.
