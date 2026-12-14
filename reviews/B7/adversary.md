Commit: 6c5756d9170121c268d10148ec2addc659f29393
Verdict: capped

# Slice B7: test adversary, round 2

Base 741cdd34324dc2ecaa9c5249f1981418e47baa53; round 1 reviewed e145133.
I applied each variant in a scratch worktree with its own
`CARGO_TARGET_DIR` and ran it against
`cargo nextest run -p gotoes-client -p gotoes-server --no-fail-fast`. That
is 538 tests, and all of them pass on the commit as reviewed. I did not run
the PostgreSQL tests in `database_tests`, because no variant touches store
code.

## Round 1 survivors

V22 and V23 are now refused.

| # | Wrong implementation (diff) | Caught by |
|---|---|---|
| V22 | `stream.rs`: `start.filter(\|seq\| !may_issue(*seq))` becomes `start.filter(\|seq\| at_sequence && !may_issue(*seq))` | `reported_start_tests::given_a_start_at_no_sequence_then_the_frame_has_an_empty_id_whatever_the_store_reports_and_a_start_too_high_is_refused` |
| V23 | `stream.rs`: `let frame = if at_sequence {` becomes `let frame = if at_sequence \|\| start.is_some() {` | the same test |

## Variants that passed (class a or b)

### N2: the second start frame refused only on the first connection (class b)

```diff
--- a/crates/gotoes-client/src/stream/live/start.rs
+++ b/crates/gotoes-client/src/stream/live/start.rs
@@ -65,11 +65,11 @@ impl Live {
             };
             return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
         }
-        self.started = true;
         // Here the last id is unset, or is `id`: an empty id leaves it unset.
         self.last_id = id;
         if self.start == FirstStart::Unread {
             self.start = FirstStart::Read(id);
+            self.started = true;
         }
         self.delay = FIRST_WAIT;
         ControlFlow::Continue(())
```

No test caught it. A careless author could make this mistake without
meaning to: the flag is set where the first start is recorded, and so the
two get mixed up. It singles out no input. With this variant, a reconnected
connection accepts any number of start frames. The fault that `reviews/B7/cold.md` F1 found comes
back on every connection after the first. Take a first connection that sent
`id:` and closed. The reconnect sends no `Last-Event-ID`, and the server
then sends `id:` followed by `id: 7`. The client takes 7 as its last `id`,
and the next reconnect resumes after 7, skipping events. The same applies
to `id: 3` followed by `id: 3` after a resume. Every case in
`live_empty_start::given_a_second_start_frame_on_one_connection_then_it_is_a_response_error`
uses a single connection. The variant changes results only for a server
that sends two start frames on one connection, which section 7 forbids.
Class (b).

Test needed: in `crates/gotoes-client/tests/client/live_empty_start.rs`,
add cases where the second start frame arrives on a reconnected connection.
For example, connections `[empty_start()]` then
`[empty_start(), start(7), event(9), stream_end()]` (no events expected),
and `[start(0), event(3)]` then `[start(3), start(3), event(9), stream_end()]`
(event 3 expected). For each, assert that the error contains "a second
start frame on one connection" and that the server received exactly 2
requests. I wrote this test in the worktree. It passes on the commit and
fails against N2.

## Variants that a test caught

| # | Wrong implementation (diff) | Caught by |
|---|---|---|
| N1 | `live.rs` `connect`: removes `self.started = false;` (the flag is never reset per connection) | 20 or more client tests, for example `live::given_a_connection_that_closes_then_the_client_reconnects_from_the_last_id` and `live_empty_start::given_an_event_after_an_empty_start_frame_then_the_reconnect_sends_its_id` |
| N4 | `live.rs` `connect`: removes `self.sent = self.last_id;` (always "the last id received") | `live::given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error`, `live_empty_start::given_a_resumed_start_frame_with_an_empty_id_then_it_is_a_response_error` |
| N5 | `start.rs`: `if self.sent == Some(last)` becomes `if self.sent.is_some()` | `live_empty_start::given_a_start_frame_after_an_event_on_a_reconnect_that_is_not_the_last_id_then_it_names_the_last_id_received` |
| N10 | `start.rs`: the two `expected` texts swapped | the three tests named in N4 and N5 |
| N13 | `start.rs`: `self.started = true;` becomes `self.started = id.is_some();` (an empty start frame does not count) | `live_empty_start::given_a_second_start_frame_on_one_connection_then_it_is_a_response_error` |
| N14 | `live.rs` `connect`: `self.started = false;` moved inside `if let Some(id) = self.last_id` (not reset on a reconnect without `Last-Event-ID`) | `live_empty_start::given_a_connection_closed_after_an_empty_start_frame_then_the_reconnect_repeats_the_request_without_last_event_id`, `..._then_a_reconnect_with_a_sequence_then_the_stream_resumes_after_it`, `given_reconnects_that_send_only_an_empty_start_frame_then_each_waits_100_ms_again`, `gotoes-server::stream unsequenced_start::...` |
| S1 | `frame.rs` (server): `StartFrame::NoSequence` writes `id: 0\n\n` | `reported_start_tests` (new test), two `start_tests`, `unsequenced_start` |

All of round 1's caught variants (V1 to V7, V9, V10, V15, V20 and V21) are
in code this round did not change, apart from `start_frame`. I did not
re-run them except where the new code is involved: V9 and V10 are in
`start_frame`, and their tests are unchanged.

## Equivalent variants (not wrong)

- N6: the `if self.started` check moved below the `last_id` mismatch
  check, so the flag is still checked but later. All tests still pass. A
  second start frame on one connection is still `Error::Response`, and the
  stream still ends. The only difference is that a second frame whose `id`
  differs from the first (for example `id: 5` then `id: 7`) is named "a
  start frame whose id 7 is not the last id received, 5" instead of "a
  second start frame on one connection". Both texts are true. The result
  is the same.
- The round 1 equivalents V8 and V14 still hold.

## Class (c) variants that passed

None.

## Summary

The round 1 survivors are refused: the new `reported_start_tests` case
covers both the frame's form and the too-large check for the three starts
at no sequence. The new client behaviour refused every variant tried except
one. The "second start frame" check is tested only on the first connection,
so N2 sets the flag only there and still passes. N2 is class (b), and this
is round 2, so the verdict is capped.

## Entries for TIDY.md

- `reviews/B7/adversary.md` N2, class (b): `gotoes-client` refuses a second
  start frame on one connection only as far as the tests check, which is on
  the first connection. Setting `started` only where the first start is
  recorded passes. The test that would refuse it is a case in
  `crates/gotoes-client/tests/client/live_empty_start.rs` with two start
  frames on a reconnected connection: `[empty_start()]` then
  `[empty_start(), start(7), event(9), stream_end()]`, and `[start(0), event(3)]`
  then `[start(3), start(3), event(9), stream_end()]`. It expects
  `Error::Response` containing "a second start frame on one connection",
  with 2 requests received.
