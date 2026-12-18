Commit: 440909b35c1b6f64765cf9762d804c74091125b5
Verdict: fail

Confirm pass of the cold review of slice Q2. The first round, at 09f8049cea193b26ee1c5e96a693b2f72ea49291, failed with four findings. This pass reads `git diff 09f8049 440909b` against them, and the whole slice as `git diff b68b223 440909b`. There is no Go reference for the window itself (`GO-FINDINGS.md` 31). The reference is founder decision 90, PROTOCOL.md sections 2, 6, 7 and 12, the approved rows in MAPPING.md ("The start window, and resuming a cut-off `latest_n` query to a fixed end (slice Q2)"), and Go `gotoesdev/gotoes` d9c89c7 for the historical read's batches.

Gate: `scripts/check full` in a scratch worktree at 440909b, with its own CARGO_TARGET_DIR, exited 0 (3004 tests run, 3004 passed, 0 skipped; test stage 21 s). I ran the probe below in that worktree, then removed the worktree and its target directory.

## First-round findings

1. **Fixed, but the fix adds a wait (new finding 5 below).** `crates/gotoes-postgres/src/ordered_reader/start.rs:54-61` (`latest_n_start`) now advances the read's watermark from the persisted one until nothing more is visible, and only then selects the latest N at or below it (`start_below`). Then `end_at_window` bounds the read at the window's last sequence. So every event the read delivers is in the window. The new test `given_an_append_held_below_the_newest_then_the_window_waits_for_it_and_holds_what_is_delivered` (`read_tests/historical_start_tests.rs`) covers the case I probed in the first round, and it passes. `anchored` and `watermark` are set as before for every other start. For `LatestN` they now start from the advanced watermark, which is anchored because the advance began at the persisted watermark. TIDY.md "2026-12-18, slice Q2" item 3 records the change.

2. **Fixed.** `crates/gotoes-postgres/src/store_stream.rs:187-190` now keeps `stream.started()` in `known` when a live read ends at its limit. `poll_start` answers from `known` before it looks at the state. `LiveStream::started` (`crates/gotoes-postgres/src/live_stream/start.rs`) gives `Now` and `AfterSeq` at once, and any other start once it has been resolved. A stream at its limit has delivered at least one event (the limit is non-zero), so its start has been resolved. The new test `given_a_stream_ended_at_its_limit_then_it_still_reports_its_start_and_window` passes. Moving `start` and `resolve` into `live_stream/start.rs` changes nothing else: the code is the same except for the early return through `started()`.

3. **Fixed.** `crates/gotoes-postgres/src/error.rs:77-79` now says "the start of a snapshot's stream, asked of [`gotoes::LiveStart`]".

4. **Fixed.** In `crates/gotoes-testkit/src/contract/window.rs`, `reported_window` now asks every window case for `start_after` within the deadline. It checks that `start_after` is the sequence before the window's first event: none for an empty window, and none when the first event is sequence 1. In each case the stored sequences have no gaps. So the memory store's rule (the stored event before the first) and the PostgreSQL store's rule (one below the first) give the same answer, and the check holds on both. The fault suite now catches `StartAboveByOne` and `StartAlwaysNone` in these cases (`fault_tests.rs`).

## New findings

5. **A historical PostgreSQL `LatestN` read with `to_seq` now waits for an append held open above `to_seq`. Go's read does not wait, and the read does not need that append.**
   - Where: `crates/gotoes-postgres/src/ordered_reader/start.rs:56`. The read calls `self.advance()` until it returns `Ended`, over the whole table, and ignores `selection.to_seq`. The batch loop that the comment at `:20` says it copies ("as its batches would") stops once the watermark reaches `to_seq` (`crates/gotoes-postgres/src/ordered_reader.rs:159`). Go's `nextBatch` stops there too.
   - Why it waits: in each advance, the missing sequence directly above the watermark is filled with a wait (`crates/gotoes-postgres/src/store/contiguity.rs:140`). That fill "has no deadline of its own" (`crates/gotoes-postgres/src/gap_fill.rs:125`). Once the start loop's watermark reaches `to_seq`, the next advance waits on the transaction that holds `to_seq + 1`.
   - Why it matters: the client's default resume of a cut-off `latest_n` query sends `to_sequence` = the window's `last.seq` (MAPPING.md row 245). So the resumed response cannot start while any append above the window's last sequence is held open below a committed one. The query route asks for `window` before the 200, so the caller receives nothing until that transaction ends.
   - At 09f8049 there was no such wait. In Go, the read's first advance from 0 fills the gap above `to_seq` without waiting, stops below it, and the read ends at `to_seq`.
   - How I know: I added a probe test to `read_tests/historical_start_tests.rs`. It appends q1 (seq 1) and q2 (seq 2), holds an append open (seq 3), appends q4 (seq 4), and queries `LatestN(2)` with `to_seq` 2 historically. Output:
     - `window()` within 2 s: `Err(Elapsed(()))`;
     - after the held append was committed: `Some(Events { count: 2, first: seq 1, last: seq 2 })`;
     - events delivered: `[1, 2]`.
   - The window and the events are right. Only the wait is wrong, and nothing above `to_seq` can enter the window.
   - Bounding the advance at `to_seq` would end the wait, as the batch loop is bounded. Whether to do that is the author's choice.

6. **The approved PostgreSQL row does not describe the new start of a historical `LatestN` read.**
   - Where: MAPPING.md line 239 (`impl gotoes::LiveStart for gotoes_postgres::QueryStream`), unchanged by 440909b.
   - What the row says: the window is "read by the query that resolves the start ... so that no other read is made". It describes the start query running below the open bound only for a live stream.
   - What the code does: since 440909b a historical `LatestN` read first advances the contiguous watermark. That reads visible sequences, writes gap markers, and waits for held appends (finding 5) before the window is known. Then it selects the latest N at or below that watermark.
   - TIDY.md item 3 records this and marks it for the founder, but the row still says otherwise, and the founder has not approved the behaviour. CLAUDE.md: "A public item must match its row in `MAPPING.md`".

## Checked without a finding

- The three tests added for the adversary's survivors:
  - `given_latest_n_and_a_limit_then_a_window_above_the_limit_is_a_malformed_response`;
  - `given_filters_when_cut_off_then_the_default_resume_sends_them_again`;
  - `given_a_start_with_no_sequence_then_the_start_line_has_no_after_whatever_the_store_reports`.

  Each tests what its comment says.
- The changes to the comments of the test modules (`retry_strategy/tests.rs`, `stream/window/tests.rs`, `routes/window/tests.rs`), and the doc comment moved back to its function in `routes/stream/start_tests.rs`, are true of the code.
- The diff from 09f8049 adds or changes no public item.
