Commit: 8a4c457beb5e8dd86ad74edb3d6e948293c4df30
Verdict: fail

Cold review of slice Q1 (founder decision 87). Reviewed: the slice's own commits (`git log --no-merges c82bcf6..8a4c457 --first-parent`), as the net change `git diff 878a09d^2 8a4c457`, against the approved rows in `MAPPING.md` area A, section "A `limit` on a query, and resuming a historical query (slice Q1)", the reshaped rows (area A query options, area B query request, lines 273, 448, 1121, 1122, 1145, 1156, 1159), `TIDY.md` "2026-12-17, slice Q1" and `reviews/Q1/rows.md`. Go (gotoesdev/gotoes `d9c89c7`) has no limit and no resume, so the reference for behaviour here is the rows. `scripts/check full` was run in a scratch worktree with its own `CARGO_TARGET_DIR`: exit 0.

## Findings

### 1. The client's historical retry deadline is counted from the first attempt, not from the interruption (behaviour; the truth of the row, `TIDY.md` item 2 and `Settings::retry_deadline`'s documentation)

`crates/gotoes-client/src/stream/historical.rs:169`: `connect` takes `started = *self.interrupted.get_or_insert_with(Instant::now)`. `Historical::open` (line 84) calls `connect(body, None)` for the first request, which sets `interrupted` to the moment of the first attempt. Only a yielded event clears it (line 159). So when a response is interrupted before it has yielded any event, the deadline runs from the first attempt, which came before any interruption. When a resumed response connects and is then interrupted before an event, the deadline runs from the earlier interruption.

The row (`MAPPING.md` line 225) says the client "makes no attempt that would start after `retry_deadline` from the interruption". `TIDY.md` item 2 says "the slice counts it from each interruption". `Settings::retry_deadline`'s documentation (`crates/gotoes-client/src/settings.rs:42-45`) says "For a historical query it is counted from each interruption (no response, a 5xx, a response cut off)". The code's own field comment (line 59: "When the attempts since the last event yielded began") describes what it does, and that is not what the row says.

What it changes: with the default settings (`request_timeout` 30 s, `retry_deadline` 10 s), a response that sends nothing for `request_timeout` before its first event is never resumed. The quiet body is detected 30 s after the open, which is already past the deadline. The row lists "sends nothing for `request_timeout`" among the interruptions that are retried. The same holds for any cut-off or break that comes more than `retry_deadline` after the open and before the first event, such as a long `at_least` wait cut off by a server's shutdown. It also holds for a resumed attempt that connects and then goes quiet.

How I know: two scratch tests in a worktree, removed since, run with `cargo nextest`, both fail on 8a4c457.
- (a) A first response that is `Piece::Hold` with no event, then `response(&[1], true)`, with `request_timeout` 200 ms and `retry_deadline` 150 ms. The stream yields `Err(Transport(TimedOut(200ms)))` after 1 request. Under the row, the interruption is at 200 ms, and a retry at 300 ms is within 200 + 150 ms, so it should make 2 requests.
- (b) `response(&[1], false)`, then `Piece::Hold`, then `response(&[2], true)`, with the same settings. The stream yields the same timeout after 2 requests where the row's reading gives 3.

None of the slice's tests covers an interruption before the first event of a response that has a status of 200: `given_a_response_cut_off_before_any_event_then_the_request_is_sent_as_it_was` is cut off at once, well inside the deadline. Either count the deadline from the interruption (set `interrupted` when the read fails, not at the open), or change the row, `TIDY.md` item 2 and the `Settings` documentation to say what is built, and send that to the founder. Which of the two readings decision 87's "up to `Settings::retry_deadline`" means is the founder's call (`TIDY.md` item 2 already asks); the code and its documented claim must agree.

### 2. The PostgreSQL live stream counts an unreadable buffered event against the limit (behaviour; the truth of the row's "Errors are not counted")

`crates/gotoes-postgres/src/live_stream.rs:270-276`: `deliver` calls `self.table.deliver_at(entry.metadata.seq)` before `event_of(entry)`. Since this slice, `deliver_at` (`crates/gotoes-postgres/src/ordered_reader/live.rs:28-31`) also calls `self.count(1)`. A buffered entry that does not read therefore uses up one event of the limit, and is yielded as `Err(Error::Read(..))`.

When that brings `remaining` to 0 with the page empty, the next poll meets `State::Live(stream) if stream.at_limit()` (`crates/gotoes-postgres/src/store_stream.rs:159`) and ends the stream with `None`. Without a limit, the same stream yields the read failure on every poll (`ended()`, `live_stream.rs:149-157`). The struct row of `QueryOptions::limit` (`MAPPING.md` line 220) says "Errors are not counted". The memory store keeps that rule (`crates/gotoes-memorystore/src/live.rs:195-199` counts only `Ok`), and so does the server's `Visible` (`crates/gotoes-server/src/routes/visible.rs:149-152`). The PostgreSQL historical read keeps it too (`ordered_reader.rs:244` counts only the events returned).

Example: a live query with `limit` = 1 whose first buffered entry does not read yields `Err(Read)`, then `None`. Without the limit it yields `Err(Read)` on every poll. The fix is to count only after `event_of` succeeds, or to keep the position move and the count apart.

### 3. Minor: `MAPPING.md` line 1133 (`Settings`) still says `retry_deadline` is counted "since the first attempt started" (truth of a row; not counted toward the verdict on its own)

`MAPPING.md` line 1133 says: "`retry_deadline`: no attempt starts once this has passed since the first attempt started (retries row)". The slice reshaped the retries row (1145) and the historical-query row (1156), but not this row, which is now untrue for a historical query. The type's documentation was changed (`settings.rs:42-45`). Add a "Reshaped by slice Q1" note here, with whichever reading finding 1 settles on.

## Checked and found as the rows say

- `gotoes::QueryOptions::limit: Option<NonZeroU32>` and `with_limit` (`const fn`, `#[must_use]`) match the approved rows. `Default` has no limit. `resolve_time_start` keeps the limit. `public-surface.txt` is updated.
- `gotoes_protocol::QueryRequestOptions::limit: Option<i64>` and `QueryOptionsError::{LimitBelowOne, LimitTooLarge}` match rows 1120 and 1122: their texts, `#[non_exhaustive]`, and refusal after `LatestNTooLarge`, in the order row 1121 gives (`options.rs:131-153`). The decoder reads `limit` as an integer (`decode.rs:72`).
- Memory store: historical `take(limit)` after the `LatestN` skip (`query.rs:63-71`). Live counts `Ok` items and ends with `None`, dropping the registration (`stream.rs:93-100`), and a later close does not reach it.
- PostgreSQL historical: `LIMIT min(100, remaining)` in the SQL. No further query once the limit is reached (`ordered_reader.rs:131, 231, 242-259`). The position is advanced correctly when a batch is filled at the smaller size. Live table pages are counted when read, so they are not counted twice when delivered.
- Server: `limit_after_filter_map` asks the store with no limit only when there is a filter/map, and `Visible` counts after it and drops the store's stream (`visible.rs:105-154`). Both routes use it. `Last-Event-ID` keeps `limit` (`stream.rs:257-259` mutates in place). A limit-ended live stream gets `gotoes.stream_end`.
- Client: `limit` is written for both routes (`query.rs:99`). A resume keeps the filters, `to_seq` and `HistoricalRead`, starts at `AfterSeq(last)`, and sends the remaining limit as `min(n, limit) - received`, or the original request when no event has been yielded (`resend.rs`). An event at or below the last is `Error::Response`. A cut-off with nothing remaining ends with `None`. 4xx responses, error lines and malformed lines are not retried. A live reconnect sends `limit - received`, and a close with nothing remaining ends with `None` (`live.rs:136-138, 189-191`).
- The tests changed to a retry deadline of zero keep their assertions (`TIDY.md` item 8). The kit's limit cases match the row, and `next_within` panics on a timeout, so `ends` cannot pass on a stream that hangs.
- No new `#[expect]` or `#[allow]` in library code.

Note for the lead: the working tree at `/home/user/gotoes-rust` has uncommitted changes to `crates/gotoes-client/tests/client/resume.rs` and `crates/gotoes-memorystore/src/limit_tests.rs`, and an untracked `reviews/Q1/fidelity.md`. They are not this reviewer's (all my test variants were in the scratch worktree, now removed) and were not reviewed.
