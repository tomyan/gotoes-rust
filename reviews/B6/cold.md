Commit: 276263d0a294be36a0c65c3728319b793e3e4cd6
Verdict: pass

Cold review of slice B6, confirm pass: `git diff e360a92 276263d`. Go reference: gotoesdev/gotoes `d9c89c7`.

`scripts/check full` at 276263d, run by me: exit 0 ("full gate passed"; 2753 tests run, 2753 passed, 0 skipped, the PostgreSQL setup included). No test failed, so none was run again alone.

## Round 2, at 276263d: each round-1 finding

- **F1, closed.** `crates/gotoes-memorystore/src/stream.rs:109-117` now gives Go's `cursorBeforeLatestN` for `LatestN(n)`: the sequence of the stored event just before the first of the last `n` selected, and `None` when `n` or fewer are selected or that first event is the first stored. That is what `reported_start` (`live/cursor.rs`) does, and what `MAPPING.md:208` says. A new test (`given_a_gap_left_by_an_erasure_...`) shows the difference from "one below" after an erasure.
- **F2, closed.** `crates/gotoes/src/live_start.rs:1-5` now says the memory store resolves its start in `QueryEvents` (`liveStartCursor`), and the PostgreSQL store at the open or the first `Next` (`fixOpenBound`, `bufferedLiveStream.startLive`). That matches Go (`memorystore/store.go:93`, `:209-223`; `postgresstore/live_start.go`) and the trait row.
- **Remark** (`start_after` behind a read in progress on PostgreSQL): now TIDY "2026-12-12, slice B6" item 6. That item states the behaviour and its bound accurately: the bound is the caller's, the route is not affected, and the row says so.

## New checks at 276263d

- The only library change is `mod reported_start_tests;` under `#[cfg(test)]` in `crates/gotoes-server/src/routes/stream.rs`. No public item changed: the `public-surface.txt` and `public-items.txt` files are unchanged.
- **`close_reason_tests.rs`, `given_an_unstarted_store_then_the_connection_closes_as_stream_error`.** It names `TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError`, which exists at `sse/handler_unstarted_store_test.go:16`. It asserts Go's `StreamError` close.
- **`routes/stream/reported_start_tests.rs`.** It checks that the 200 and heartbeats come before a start not yet reported (B6 row, `sse/handler.go:83-87`). It also checks that a start of exactly `MAX_SEQUENCE` is sent as the start frame, and that one above it is `gotoes.error` with kind `internal`, after which the response ends. The module comment says these are not from Go. Its test store's methods other than `query_events` never resolve; the tests do not call them.
- **The other new tests**, each matching the rows:
  - PostgreSQL: a stream that has delivered still reports its start, for `LatestN` and `Beginning`. Every start, asked before or after its first `start_after`, gives `StreamClosed` after the store closes.
  - Client: a refused historical query reports its refusal, not `NotLive`. A snapshot reports `NotLive`.

No finding changes behaviour, public API or the truth of a statement.

# Round 1, at e360a92f1ffb0dbbe52e6e19ccfdb58308bd17ea (history)

Verdict at e360a92: fail.

Cold review of slice B6: `git diff c776911 e360a92`. Go reference: gotoesdev/gotoes `d9c89c7`. Requirements: founder decision 77 (`PLAN.md` section 12). Approved shape: `MAPPING.md` area A, "Where a live stream starts (slice B6)", rows-first review `reviews/B6/rows.md` at 55c2e95, plus the repointed rows (A8 `gotoes.EventStore`, B3 "Start frame" and "Response", C3 `GET /v1/events/stream`).

`scripts/check full` at e360a92, run by me with no other test run in the container: exit 0 ("full gate passed"; 2747 tests run, 2747 passed, 0 skipped, the PostgreSQL setup included).

## Findings

### F1. The memory store's `start_after` documentation gives the wrong `LatestN` start (item 7)

`crates/gotoes-memorystore/src/stream.rs:109-115`, the rustdoc of the public `impl LiveStart for QueryStream<C>`, says that for `LatestN(n)` the start is "one below the first of the last `n` events the query selected, `None` when it selected fewer".

The code reports something else. `reported_start` (`crates/gotoes-memorystore/src/live/cursor.rs:36-66`) gives Go's `cursorBeforeLatestN` (`memorystore/store.go:238-253`):
- the sequence of the stored event just before the first of the `n`, not that first sequence less one;
- `None` when `n` or fewer are selected, not only when fewer are.

The approved row (`MAPPING.md:208`) and the slice's own test agree with the code, not with the doc. In `crates/gotoes-memorystore/src/live/reported_start_tests.rs`, the case `(Vec::new(), 4, None)` has exactly `n` events selected and expects `None`. The case `(vec![carrier("acme")], 2, Some(seq(2)))` expects the stored event before sequence 3, which is the `parcel_co` event, not "one below" an `acme` event.

The doc describes the reading position (`start_position`), which the row says is kept separate from the reported start. This is the one number a caller reads from this method, and TIDY B6 item 1 puts exactly this difference to the founder, so the doc states a false value. Fix: give `cursorBeforeLatestN`'s rule, as the row and `cursor.rs`'s own comment do.

### F2. `gotoes::LiveStart`'s module documentation says Go's memory store resolves its start at the first `Next` (item 7)

`crates/gotoes/src/live_start.rs:2-5`: "Go's live streams resolve their start at their first `Next` and keep it to themselves: the PostgreSQL store's `bufferedLiveStream.startLive`, the memory store's `liveStartCursor`."

Go's memory store does not wait for the first `Next`. It computes `liveStartCursor` inside `createLiveStream`, which `QueryEvents` calls synchronously (`memorystore/store.go:93`, `:209-223`). The same holds for `createFromNowLiveStream`'s `nextSeq-1` (`from_now.go:18`). The Rust memory store does the same: the start is fixed when `query_events`' future completes, as `MAPPING.md:208` and the doc in F1 both say. The trait row (`MAPPING.md:206`) has it right: "resolves at its open or its first `Next`". Fix: the module doc should say the same.

## Remark (not a finding; the row approves it)

On PostgreSQL, a `start_after` made while a poll's live read is in progress first finishes that read (`crates/gotoes-postgres/src/store_stream/start.rs`, `poll_start`, the `LiveFetching` arm). That applies to `Now` and `AfterSeq` too, whose start is known at the open. So a caller that polled once and then asks for the start waits until the next matching event arrives, a wait with no bound but the caller's. The slice's test `given_a_read_in_progress_then_the_start_finishes_it_and_its_event_is_the_next_item` only completes because it appends an event. `MAPPING.md:209` says so ("A call while a poll's read is in progress completes that read first"), and the server always asks before it polls. The `QueryStream` doc's "Both are given at once" holds only for a stream with no read in progress, which the next sentence of the same doc states. I list this only so the founder knows the wait is unbounded in that case.

## Checked and not a finding

- **`gotoes::LiveStart`** (`crates/gotoes/src/live_start.rs`) and the `EventStream` bound (`crates/gotoes/src/store.rs:75-78`) match rows 206-207 exactly. `public-items.txt` and `public-surface.txt` show no public item outside the rows: the trait, the three impls, `UnsupportedReason::NotLive`, and the widened docs of both stores' `Error::NotSupported` and of the client's `Error::NotSupported`, `UnsupportedQuery` and `UnsupportedReason`.
- **Memory store:**
  - `Now` is `state.highest` (Go `nextSeq-1`). `AfterSeq(s)` is `s`. `LatestN` is Go's `cursorBeforeLatestN`, index for index, with `accepts` covering filters and `to_seq` as Go's `eventMatchesFilters` does. Every other start is `None`.
  - Errors: refusal first, then `StreamClosed` once closed, then `NotSupported` with operation `the start of a stream that is not live`.
  - The reading position is unchanged.
- **PostgreSQL, the starts:**
  - `Now` is the open bound (Go `startAt(openBound)`, `live_start.go:77-80`, ignoring `ToSequence` as Go does).
  - `AfterSeq` is given at once.
  - `LatestN` goes through `start_below`, lowered by `to_seq` (`live_start.go:83-86`), and is `first - 1` (`ordered_reader.go:167-178`).
  - `Beginning`, `Time`, `Interval` and `LatestOfSchemaType` are `None` after the reader is ready.
  - The resolved start is cached in `Resolution` before any `deliver_at`, so later calls do not see the moved position.
  - A reader not ready with its endpoint down gives `None` for `Now`, as Go's cached 0 does.
- **PostgreSQL, the stream states:**
  - `LiveStarting` and `LiveHeld` keep a dropped `start_after`'s work and the item of a finished read. The historical states return `NotSupported` without disturbing a `Fetching` future.
  - A failed start met by a poll is resolved again by `next`, as the row says.
- **Server:**
  - The live query's future is awaited under `max_connection_duration` before the 200. `start_after` runs in the body, with heartbeats while it waits.
  - The start frame is sent unfiltered. A failed start, or one above `MAX_SEQUENCE`, is `gotoes.error`, closing with `StreamError`. `reached` is computed from the reported start.
  - The 400 for `since_sequence` or `Last-Event-ID` above `MAX_SEQUENCE` is still made in `read_request` (`routes/stream.rs:186-195`).
  - The historical start reads (`start.rs`) are gone. This follows decision 77 and the B3, C3 and B6 rows.
- **Client:**
  - The start is the first start frame's `id`, `None` for 0, unchanged by a reconnect.
  - A first `gotoes.error` gives that error. A first event frame or `gotoes.stream_end` gives `Error::Response`.
  - A historical stream or snapshot gives `NotSupported` with `NotLive`. A stream that failed to open gives its error.
  - The `#[expect(clippy::missing_fields_in_debug)]` reason holds: the row at `MAPPING.md:1135` lists exactly what `Debug` writes, and the start is not among them.
- **Tests changed** (server `start_tests`, `authorised_tests`, `frames_tests`):
  - Each changed expectation follows decision 77: the store's highest sequence for `from_now`, Go's memory cursor for `latest_n`, `id: 0` for the time and schema starts, `gotoes.error` in place of the start frame.
  - The removed tests checked the historical reads that decision 77 removes. None was a ported Go test.
  - Go's `RunStartPositionContract` now runs through the server on PostgreSQL (`served_kit_tests.rs`), and the new tests name themselves as not from Go.
- **T19 item 8** (commit 7de0ac7): the test now waits, with `polled`'s deadline, until the 30 s threshold is requested before it moves the clock. The library is unchanged, as TIDY B6 item 4 says.
- **Records:** TIDY B6 items 1-3 and GO-FINDINGS' updated "Rust:" paragraph match the code.
