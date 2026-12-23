Commit: dc5b3bbec12edafcf3c929df4d7f8c44e0ac0853
Verdict: fail

Cold review, second confirm pass, of slice R1, `git diff d7b0ab9 dc5b3bb`, against Go `d9c89c7`, founder decisions 92 to 94, the rows of `MAPPING.md` "The resolved start of a stream, and where a `LatestN` stream starts (slice R1)" and `TIDY.md` "2026-12-23, slice R1" items 6 and 12. The previous pass failed at `4121d0a` with three findings. `dc5b3bb` is the fix commit.

`scripts/check full`, run in a scratch worktree at `dc5b3bb` with its own target directory and `CARGO_BUILD_JOBS=2`: the first run exited 1. The only failure was the PostgreSQL listener reconnect timing test `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later` (assertion at `listener_deadline_tests.rs:108`), the test I was told had flaked under load. I reran once and the rerun exited 0: 3029 tests passed, 0 skipped, in 21.5 s.

## The previous pass's findings

1. **Fixed as asked, but the fix opens finding 1 below.** `crates/gotoes-memorystore/src/start.rs` `starts` returns `reported` and `position` from one selection. For `LatestN(n)` the position is `first.seq - 1` only when more than `n` are selected, otherwise `None`. That is Go's `cursorBeforeLatestN` rule (`memorystore/store.go:247-249`, 0 when `len(matching) <= n`). `live.rs:104-105` uses it. `TIDY.md` item 6 now records the memory store as well. The doc no longer says that `liveStartCursor` starts at the reported start.
2. **Fixed.** `MAPPING.md:259` now says the read's position is Go's: `LatestOfSchemaType` from 0, skipping the events below each boundary, and an empty `LatestN` window at 0. Only the reported start moves. This matches `ordered_reader/start.rs:184-205` (`resolve_start`, `_ => Ok(0)`), `start_before_latest_n` (`store/latest_window.rs:32`, `map_or(0, ...)`), `latest_n_below(None)` (0), and `reported` (`start.rs:115-119`).
3. **Fixed.** The `start_live` doc (`ordered_reader/live.rs:42-48`) now says that an empty window reports `bound` and that `LatestOfSchemaType` reports its `boundary_start`. It no longer says the position is `bound`.

The new test `given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound` (`live_tests/reported_start_tests.rs:262-277`) holds a sequence-2 append open when the stream opens. It checks that the reported start is 1, not 2, and that the held event is delivered once it commits. It would fail on a store that reported the highest sequence assigned, so it refuses N1.

## Findings

1. **A live `LatestN` stream can now deliver an event at or below the start it reports, so the trait's guarantee and the slice's rows are false when the wall clock goes back.** The position (Go's) and the reported start (decisions 94 and 92) now differ for `LatestN`. On the memory store this happens when the window is empty: the start reported is `state.highest` and the position is `None`. It also happens when the window holds `n` or fewer events: the start reported is `first - 1` and the position is `None` (`crates/gotoes-memorystore/src/start.rs:58-68`). A live stream reads from its position (`live.rs:220-223`, `events_after(self.position)`). Its selection judges expiry at the time of each poll (`selection.rs:91-97`, `visibility.rs:22-24`). So an event that was expired when the stream opened, and lies between the position and the start reported, is delivered if the clock's `now` later goes back before its expiry. `SystemClock` reads the wall clock, and the wall clock can go back.

   I checked this with a scratch test at `dc5b3bb`, not committed. It uses a `Clock` whose time I set by hand. Events 1 (expires at t0+10 s) and 2 (no expiry). The clock is set to t0+20 s, and a live `LatestN(5)` stream on the aggregate is opened. `start_after()` returned `Some(1)`. The clock is then set back to t0, and the stream's first event was `expiring`, sequence 1. That contradicts `gotoes::QueryStart::start_after` (`crates/gotoes/src/query_start.rs:44-46`, "every event the stream delivers is above it"). It also contradicts the `LatestN` row (`MAPPING.md:257`): a reconnect after 1 would not deliver sequence 1, so the start does not reproduce the stream.

   At `4121d0a` the memory store's position was the reported start, so this case did not arise. At `d7b0ab9` the reported start was Go's cursor, equal to the position, so it did not arise either. Go reports no start, so it has no such guarantee to break. Go leaves this open, and the port should not settle it. The PostgreSQL live `LatestN` stream with an empty window has the same exposure since `18a01be` (read from 0, `started_after` the bound, `ordered_reader/live.rs:57-72`; expiry judged at read time, `query_match.rs:94-95`, `query_sql.rs:27`). The previous passes asked for that position, and I did not raise this then.

   The choice goes to the founder. Either:
   - give the live position the reported start on both stores, and record that it differs from Go's cursor (it delivers the same events whenever the clock does not go back); or
   - keep Go's position, and state the exception for a clock that goes back in the trait's doc and in the `LatestN` and `LatestOfSchemaType` rows.

   Related: the `LatestN` row's sentence "Where the stream reads from is unchanged" is not true on the memory store when exactly `n` events are selected. At `d7b0ab9` the live position was `first - 1` in that case (`live/cursor.rs`, `checked_sub(latest)?` gives `Some(0)`). It is now `None`. That is Go's value, but it is a change, and the same clock case shows it (`LatestN(1)` in the test above delivers sequence 1 at `dc5b3bb`, and would not have at `d7b0ab9`). The row should say "Go's", as the PostgreSQL row now does, and not "unchanged".

## Observations that change no behaviour

- The doc of `Starts::position` (`start.rs:26-35`) and `TIDY.md` item 6 call the position "Go's cursor". Go's `cursorBeforeLatestN` returns the sequence of the stored event before the first one (`store.go:250-254`), and 0 when that first one is the first stored. Rust returns `first.seq - 1`. These differ only when stored events have been removed below the window, for example after an erasure. No event can ever be stored in that gap, so what the stream delivers is the same. The value shows only in `Debug` (`stream.rs:231`).
- `reviews/R1/fidelity.md` has an uncommitted change in the working tree that I did not make. I left it as it is.

Standing condition from the rows review (`reviews/R1/rows.md`): before the slice lands, it still needs the founder's answer on `TIDY.md` "2026-12-23, slice R1" item 1 and the founder's approval of the proposed `PROTOCOL.md` text.
