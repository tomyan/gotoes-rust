Commit: e145133e2fcbfff739ec26435780e626dbe9e61a
Verdict: fail

Cold review of slice B7 (base 741cdd3, Go reference d9c89c7, `PROTOCOL.md`
section 7 read at gotoes-meta 091048a).

`CARGO_BUILD_JOBS=4 scripts/check full` exited 0 (2766 tests, 0 skipped,
19.8 s, the PostgreSQL setup ran). The new tests (client
`live_empty_start.rs`, server `unsequenced_start.rs`, PostgreSQL
`served_start_tests.rs`, route `start_tests.rs`, frame `tests.rs`) were
also run on their own and pass.

What was checked and holds:

- Server: `starts_at_sequence` (`crates/gotoes-server/src/routes/stream.rs`
  ~line 128) is computed from `options.start` after `read_request` has
  applied `Last-Event-ID` (`with_start(AfterSeq)`), so a resume is
  `id: N` and `from_time`, `from_interval` and `from_latest_schema_type`
  are `id:\n\n`; every other start keeps `id: N` / `id: 0`. `start_after`
  is still awaited, so a refused start is still `gotoes.error` in place of
  the start frame. `reaches(start.after(), to_seq)` gives the same answer
  as before for these starts (both stores report `None` for them).
- Client: `id:`, `id: ` and a bare `id` field read as `Frame::Start(None)`,
  as the Server-Sent Events format reads them; `id:  ` stays malformed.
  After an empty start frame `last_id` stays `None`, so `connect` adds no
  `Last-Event-ID` and the request target is unchanged; `last_id` can never
  go from `Some` back to `None`, so a header once inserted never needs
  removing. `LiveStart::start_after` reports `None` and a reconnect does
  not change it. Heartbeats before the start frame and `gotoes.error` in
  its place are accepted, with no reconnect after the error (test added).
- Both stores have a through-the-server test of a `from_time` stream cut
  before its first event. Each would fail on the base behaviour: a
  `Last-Event-ID: 0` resume would yield the first old event (`old-1` /
  `acme`) in place of the new one, and the memory test also asserts every
  recorded live query has the original `Start::Time`.
- No public item added or changed; `StartFrame` and `FirstStart` are
  crate-private. No golden file is affected (Go's `sse` writes no start
  frame).

## Findings

### F1. A second start frame on one connection after an empty one is accepted with any value and moves the resume point (behaviour; input accepted without being recognised)

`crates/gotoes-client/src/stream/live/start.rs:47-67`. `start_frame`
rejects a start frame only when `last_id` is `Some` and differs. After an
empty start frame `last_id` is `None`, so a later start frame on the same
connection, `id: 7` say, before any event, is accepted and sets
`last_id = Some(7)`: events at or below 7 are then refused as out of
order, and a reconnect sends `Last-Event-ID: 7`, a sequence the server
never said the stream started after. Before B7 the equivalent input,
`id: 0` followed by `id: 7` on one connection, was a malformed response
(7 != 0). Section 7 has the server send "one frame holding only an `id:`
line, before any event frame"; a second start frame that contradicts the
first is a frame of no form section 7 defines, which the `MAPPING.md`
row of the client's live stream makes an error. Likewise `id:` followed
by `id:` repeats unchecked. No test covers a second start frame on one
connection after an empty one. The fix is for the check to know whether
this connection has already had its start frame, not only whether a last
`id` is held.

### F2. Choices section 7 leaves open are settled in Rust as the lead's (item 2)

`TIDY.md` "2026-12-13, slice B7" item 1 says "All items are the lead's"
and settles, among others:

- (d) after a reconnect that sent no `Last-Event-ID` (the repeat of a
  request from a time, an interval or a schema type), "any start frame is
  accepted, as before", including one with a sequence (test
  `given_an_empty_start_frame_then_a_reconnect_with_a_sequence_then_the_stream_resumes_after_it`,
  `crates/gotoes-client/tests/client/live_empty_start.rs`). Section 7 says
  a server sends an empty `id` for such a request, so a reply of `id: 3`
  to the repeated `from_time` request is outside section 7, and whether
  the client accepts it is not stated. "As before" is also not accurate:
  before B7, once a stream had opened `last_id` was always set, so no
  reconnect went out without `Last-Event-ID`. Only the opening attempts
  did.
- (c) an empty start frame resets the reconnect wait to 100 ms. TIDY
  itself says "section 7 does not say".

Under `CLAUDE.md` ("Where Go leaves a behaviour open ... stop and report
it; do not settle it in Rust"), and with no Go behaviour to follow here,
these should go to the founder or be raised as `PROTOCOL.md` points. They
should not be recorded as settled. (c) can be read as covered by the
approved row's "after a connection that sent a frame with an id"; (d) is
not covered by any decision.

### F3. The new error message can say a `Last-Event-ID` was sent when none was (truth of a statement)

`crates/gotoes-client/src/stream/live/start.rs:55-57`: "a start frame with
an empty id is not the Last-Event-ID sent, {last}" is produced whenever
`last_id` is set. That includes a connection that sent no `Last-Event-ID`
and then received a start frame `id: 3` or an event 5, followed by `id:`
on the same connection. The numeric message on line 53 had the same flaw
before B7. The new variant repeats it, and the doc comment on lines 42-46
("After a reconnect that sent `Last-Event-ID`, the `id` must be that
sequence") does not cover these same-connection cases either. The
`MAPPING.md` row now reads "after a reconnect that sent `Last-Event-ID`,
is not that sequence", but the code also refuses a mismatching start
frame on a connection that sent no header, which the row does not state.

## Notes (no change to verdict)

- `TIDY.md` line 1349: the inserted "**Done** by slice B7" sits inside the
  item's bold heading, so the Markdown emphasis breaks. The item's body
  still says "Read, not measured" under a heading that now says measured.
- `TIDY.md` B7 item 3 reports negative median latencies for Rust on the
  memory store (-0.6, -3.3 µs). These point to a clock-offset artefact
  in the measurement, which weakens "not reproduced" as evidence. It is a
  recorded measurement, not code, so it is only noted here.
- The two through-the-server tests depend on wall-clock margins (server
  cut at 200 ms, sleep 250 ms, reconnect after 100 ms). They are
  deterministic in outcome for the first event either way. The memory
  test's `starts.iter().all(.. == from)` assertion would only fail under
  a stall of about 200 ms.
