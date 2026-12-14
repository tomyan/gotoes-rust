Commit: 6c5756d9170121c268d10148ec2addc659f29393
Verdict: pass

Cold review of slice B7, confirm pass (base 741cdd3, Go reference d9c89c7,
`PROTOCOL.md` section 7 as quoted in `TIDY.md` "2026-12-13, slice B7" from
gotoes-meta 091048a). The previous round, at e145133, failed on F1 to F3.
This round checked `git diff e145133 6c5756d` and the whole slice again,
`git diff 741cdd3 6c5756d`.

`CARGO_BUILD_JOBS=4 scripts/check full` exited 0 ("full gate passed":
2769 tests, 0 skipped, 20.4 s, PostgreSQL setup passed).

## Earlier findings

### F1 (a second start frame after an empty one accepted): answered

`crates/gotoes-client/src/stream/live.rs:60-62,179-180` add `sent` (the
`Last-Event-ID` this connection's request sent) and `started` (whether
this connection has had its start frame). `connect` resets both before
each attempt. `crates/gotoes-client/src/stream/live/start.rs:50-53` makes
any second start frame on one connection a malformed response, whatever
its `id`. `started` is set only once a start frame is accepted (line 68).
The new test
`given_a_second_start_frame_on_one_connection_then_it_is_a_response_error`
(`tests/client/live_empty_start.rs`) covers `id:` then `id: 7`, `id:`
then `id:`, `id: 5` then `id: 5`, and `id: 5`, event 6, `id: 6`. In each
case it checks for `Error::Response` with that message and no reconnect.
One case changes behaviour from before B7: a repeated equal start frame
was accepted and is now refused. `TIDY.md` B7 item 2(i) states that change
and puts it to the founder (option (b) keeps the old behaviour). The
`MAPPING.md` §7 live stream row (line 1134) now lists "a second start
frame on one connection" among the errors.

### F2 (open choices settled as the lead's): answered

`TIDY.md` "2026-12-13, slice B7" item 2 is now marked for the founder, as
a `PROTOCOL.md` section 7 point. It lists what was built: (i) a second
start frame is refused; (ii) a mismatched start frame is refused, with
both message forms; (iii) after a reconnect that sent no `Last-Event-ID`,
any start frame is accepted; (iv) an empty start frame resets the wait. It
gives options and a recommendation. The inaccurate "as before" is gone.
Item 1 now holds only the server's choice by selector, the reading of
`id`/`id: `, and the absence of a rows-first review. These are covered by
decision 78 and the Server-Sent Events format.

### F3 (the error message could claim a Last-Event-ID was sent): answered

`start.rs:57-61` writes "the Last-Event-ID sent, N" only when
`self.sent == Some(last)`, and "the last id received, N" otherwise. After
an event on the current connection, `last` is above `sent`, because an
event must be above the last `id`. So the first wording appears only when
the header was sent and nothing has moved the last `id` since. The doc
comment (lines 42-48) and the `MAPPING.md` row now say the `id` must be
the last `id` received, which after a resume is the sequence sent. The
new test
`given_a_start_frame_after_an_event_on_a_reconnect_that_is_not_the_last_id_then_it_names_the_last_id_received`
checks the second wording, and that the header sent was `3`.

### Notes from the previous round

- `TIDY.md` B6 item 5: the "**Done**" text now sits outside the item's
  bold heading, so the emphasis is fixed.
- The negative memory-store latencies are now explained in B7 item 4: the
  harness counts from the append's return, and Go's own `live-1` medians
  are negative too. Accepted as a recorded measurement.

## Adversary V22 and V23 (`reviews/B7/adversary.md`)

`crates/gotoes-server/src/routes/stream/reported_start_tests.rs` (new
test at the end) runs each of `from_time`, `from_interval_ms` and
`from_latest_schema_type` against a store that reports `2` and
`MAX_SEQUENCE`, and asserts the frame is `id:\n\n`. V23, which takes the
form from what the store reports, would write `id: 2` and fail. The test
also checks that a store reporting `MAX_SEQUENCE + 1` gets `gotoes.error`
(`internal`) and then nothing. V22, which skips the check for a start at
no sequence, would write `id:` and fail.

## Whole slice, rechecked

- Server (`routes/stream.rs:106,128-134,152-157`; `frame.rs:59-87`):
  `at_sequence` is taken from `options.start` after `read_request` has
  applied `Last-Event-ID`. So a resume is `id: N`, and the three
  selector starts are `id:` whatever the store reports. `start_after` is
  still awaited and the too-large check still applies. `reaches` is given
  `None` for those starts, which is what both stores report for them.
- Client: an empty `id` gives `Frame::Start(None)`. After it `last_id`
  stays `None`, so the reconnect sends no header and repeats the target.
  `start_after` is `None`. The first event's id governs from then on.
  Heartbeats before the start frame, and `gotoes.error` in its place,
  are accepted. Both stores have a through-the-server test.
- Public surface: no public item is added or changed. `StartFrame`,
  `FirstStart`, `sent` and `started` are crate-private. The changed
  `MAPPING.md` rows are all `proposed`, and their notes match the code.
- No `#[expect]` added. No golden file affected.

## Findings

None.

## Notes (no change to verdict)

- This predates B7 and the slice does not change it. On any connection,
  `step` accepts an event frame before that connection's start frame
  (`live.rs`, `Frame::Event`). Section 7 has the start frame "before any
  event frame". The new F3 test
  (`connection(vec![event(4), start(3), ...])`) builds its case on that
  acceptance, so the test now records the behaviour. The founder may
  want it added to `TIDY.md` B7 item 2 next to the other "what the client
  does with frames section 7 does not describe" cases.
- The wall-clock margins of the two through-the-server tests are
  unchanged since the last round (see the earlier report).
