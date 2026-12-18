Commit: a1915e911d09f081b026dc01aabe95c6497e5a08
Verdict: pass

Confirm pass of the cold review of slice Q1. Reviewed `git diff 8a4c457 a1915e9` against the findings of the first round, which was at 8a4c457beb5e8dd86ad74edb3d6e948293c4df30 and failed. `scripts/check full` was run in a scratch worktree with its own `CARGO_TARGET_DIR`: exit 0, "full gate passed". The worktree has been removed.

## Earlier findings, checked at a1915e9

1. **The client's historical retry deadline was counted from the first attempt, not the interruption: fixed.**
   - `crates/gotoes-client/src/stream/historical.rs:83-89`: once `open` has connected, it sets `interrupted = None` and `delay = FIRST_WAIT`. The first interruption after the open therefore sets the instant the deadline is counted from (`connect`, `get_or_insert_with`).
   - The opening's own attempts, before any response, still count from the first attempt, as before.
   - With the earlier bug, a first response silent for `request_timeout` was given up at 1 request where it should have been resumed. The new test `given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed` (`tests/client/resume.rs`) covers that case and passes.
   - Case (b) of the first round was a resumed attempt that connects and then goes silent. It still counts from the first interruption since the last event, as before. The text now states this reading as the rule: `MAPPING.md` line 225, row 1133's Q1 note, `Settings::retry_deadline` (`settings.rs:40-46`), `QueryStream`'s documentation (`stream.rs:76-79`), the field comment (`historical.rs:59-61`) and `TIDY.md` item 2. The code and every statement agree, and the choice is with the founder under item 2.
2. **The PostgreSQL live stream counted an unreadable buffered event against the limit: fixed.**
   - `crates/gotoes-postgres/src/live_stream.rs:268-279` reads the entry first. It then calls `deliver_at(seq, read.is_ok())`, and `ordered_reader/live.rs:26-34` counts only when `read` is true.
   - The position still moves past the entry, as before.
   - The test `given_a_buffered_event_that_does_not_read_then_it_is_not_counted_against_the_limit` covers it.
   - The rewrite of `upper` (`live_stream.rs:165-168`) gives the same result as before for all four combinations of `limit` and `to_seq`.
3. **`MAPPING.md` row 1133 (`Settings`): fixed.** A "Reshaped by slice Q1" note now says that, for a historical query whose response has opened, `retry_deadline` is counted from the first interruption since the open or since the last event yielded.

## New in a1915e9

The new tests change no library code:
- client: a response the protocol does not allow is not sent again, the first response that stays silent past the deadline, and `latest_n` below `limit`;
- PostgreSQL: a page of several rows below the buffer's floor, and the batch size;
- the memory store and server tests.

`OrderedReader::batch_size` becomes `pub(crate)` for a test; it stays inside the crate. The tests in the new client case for a response the protocol does not allow match the row, which says such a response is not retried.

## Findings

None that changes behaviour, public API or the truth of a statement.

Note for the lead: the working tree at `/home/user/gotoes-rust` has an uncommitted change to `reviews/Q1/fidelity.md` that is not this reviewer's.
