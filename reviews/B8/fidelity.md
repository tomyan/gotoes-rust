Commit: b8b9d06ee920cf8be5cb2bb4a1c53b10111a609a
Verdict: pass

Slice B8, base ec64ed49f91b338b553e3231affe551686352165. Go reference: /home/user/gotoes at d9c89c7. PROTOCOL.md: gotoes-meta a61a75a, section 7.

Scope: `git diff BASE COMMIT -- crates/ MAPPING.md`. Test files changed: gotoes-client `tests/client/live_empty_start.rs`, `live_start.rs`, `live_timing.rs`; gotoes-dev-server `src/shutdown/tests.rs`; gotoes-postgres `cancel_tests.rs`, `not_ready_tests.rs`, `unreachable_tests.rs`. No other test file changed.

Round 2 at b8b9d06ee920cf8be5cb2bb4a1c53b10111a609a. Since round 1 (a7e3dc9), `git diff a7e3dc9 b8b9d06` changes only `crates/gotoes-client/tests/client/live_start.rs`, `crates/gotoes-dev-server/src/shutdown/tests.rs`, `TIDY.md` and `reviews/B8/`. No library source, no `gotoes-postgres` file and no `MAPPING.md` changed. So the Part 3 table and the round-1 findings below still hold.

Run (round 1, at a7e3dc9): 1223 tests run, 1223 passed (17.4 s).
Run (round 2, at b8b9d06): `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client -p gotoes-dev-server -p gotoes-postgres --all-targets`: 1225 tests run, 1225 passed (20.9 s). The two added tests are the new child `signals_dropped_alone` and the new test below.

## Part 3: ported Go tests whose cases now run at once (gotoes-postgres)

| Go test / case | Status | Rust test | Notes |
|---|---|---|---|
| `TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError` (`postgresstore/context_error_test.go:79`), `AddEvent/deadline` | ported | `cancel_tests::given_a_call_blocked_on_a_lock_when_its_deadline_passes_then_it_returns_elapsed_and_the_statement_is_cancelled` (via `call_past_its_deadline(Call::AddEvent)`) | The loop body moved into a function unchanged: same `locked_store`, the same 1 s `timeout` joined with `await_lock_wait`, the same `result.is_err()`, `await_connection_discarded` and `after_the_lock` checks. Each case has its own table (`AppendTable::new` makes a new table per call), its own pool of one and its own lock holder; `await_lock_wait` and `await_no_statement_on` match on the case's own table name, so one case's wait cannot satisfy the other's. |
| same, `AddEventBatch/deadline` | ported | same test, `call_past_its_deadline(Call::AddEventBatch)` | As above. |
| same, `AddEvent/cancel`, `AddEventBatch/cancel` | ported (unchanged by the slice) | `cancel_tests::given_a_call_blocked_on_a_lock_when_its_future_is_dropped_then_the_statement_is_cancelled` | Not touched. Go's other `lockedTableCalls` (queries, etc.) are out of this file's scope and not touched by the slice. |
| `TestLiveOpen_GivenAStartedStoreWhoseDatabaseStopsReplying_WhenAStreamIsOpened_ThenItOpensAtOnceAndDeliversFromItsBound` (`postgresstore/from_now_reader_test.go:21`), row `FromNow` -> `["after"]` | ported | `not_ready_tests::given_a_started_store_whose_database_stops_replying_when_a_stream_is_opened_then_it_opens_at_once_and_delivers_from_its_bound` (`opens_while_not_replying(Start::Now, &["after"])`) | Steps identical to the base loop body: the set-up (append `before`, poll the watermark, assert it passed) moved to `passed_before`, with the same assertion; then freeze, 2 s open timeout with `expect`, `WINDOW` sleep, drop and forward again, back-off advance, append `after`, `delivers(want)`. Each case has its own `Proxied` (new table, proxy, store and `ManualClock`), so the clock advance and proxy freeze are per case. |
| same, row `LatestN 1` -> `["before", "after"]` | ported | same test, `opens_while_not_replying(Start::LatestN(1), &["before", "after"])` | As above. |
| same, row `FromLatestSchemaType` -> `["before", "after"]` | ported | same test, `opens_while_not_replying(Start::LatestOfSchemaType("quote_received_v1"), &["before", "after"])` | As above. |
| `TestUnreachablePrimary_WhenALiveStreamAsksForItsNextEvent_ThenItWaits` (`postgresstore/unreachable_start_test.go:110`), case `from the start` | ported | `unreachable_tests::given_an_unreachable_primary_when_a_live_stream_asks_for_its_next_event_then_it_waits` (`waited(Start::Beginning)`) | Go runs its subtests one after another on one store; the Rust streams now run at once on one store (as Go, one store). Each stream is still opened and checked with `quiet` for the whole `WINDOW`; the three results are compared with `assert_eq!(.., (true, true, true))`, which fails if any one is false and prints which. Not weaker. |
| same, case `FromNow` | ported | same test, `waited(Start::Now)` | As above. |
| (no Go case) `LatestN` stream | extra, Rust-only, unchanged by the slice | same test, `waited(latest)` | Already in the base, commented as not in Go's test; supported by Go's source (a `LatestN` start resolves with a query and must wait for the reader). |

## Parts 1 and 2: Rust tests with no Go test (Go has no section 7 client and no server binary at d9c89c7)

| Test | Change | Status | Notes |
|---|---|---|---|
| `live_empty_start::given_a_start_frame_after_an_event_on_a_reconnect_that_is_not_the_last_id_then_it_names_the_last_id_received` | removed | behaviour no longer exists (decision 83) | Its second connection was `[event(4), start(3), ...]`: an event frame before the reconnect's start frame. By decision 83 (section 7 at a61a75a: "It treats as a malformed response, and does not reconnect after, an event frame before the connection's start frame") that event is now the error, so a start frame after an event on one connection cannot be read and the "last id received" wording is unreachable; the code that produced it (`sent` field) is removed. The same input shape is now checked to fail at the event: `live_start::given_an_event_frame_before_the_start_frame_of_a_reconnect_then_it_is_a_response_error_and_no_reconnect`, case `([start(0), event(3)], [event(4), start(4)], [3])`. The "Last-Event-ID sent" wording stays checked (`live.rs:417`, `live_empty_start.rs:133`). Recorded in TIDY.md item 6 and the MAPPING.md live stream row. |
| `live_start::given_a_first_frame_that_is_not_a_start_frame_then_the_stream_reports_a_malformed_response`, case `event(1)` | expected text changed from "a live stream whose first frame is not a start frame" to "an event frame before the connection's start frame" | kept, same strength | Same input, same `Error::Response`, same status 200 check, same `contains` check with the new message. The `stream_end()` case is unchanged. |
| `live_timing::given_a_reconnect_that_sends_an_event_and_no_start_frame_then_the_next_wait_is_100_ms` -> `..._then_no_further_connection_is_made` | changed | behaviour changed by decision 83 | Same server script. Before: events 1, 2, 3 read and two 100 ms gaps (the event reset the wait). Now the reconnect's `event(2)` is a malformed response: asserts items `[1]` then `Error::Response`, and one 100 ms gap (no third connection). The wait reset by a start frame stays checked by `given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again` (unchanged), matching section 7's "A start frame, with or without a sequence, resets the wait". |
| `live_start::given_an_event_frame_before_the_first_start_frame_then_it_is_a_response_error_and_no_reconnect` | new | supported by section 7 at a61a75a and decision 83 | Three cases; checks `Error::Response`, status 200, message, the first item equals the start error, and only one request made. |
| `live_start::given_an_event_frame_before_the_start_frame_of_a_reconnect_then_it_is_a_response_error_and_no_reconnect` | new | supported, as above | Four cases (with and without `Last-Event-ID`, empty start id); checks items before the error, `Error::Response`, message, and exactly two requests. |
| `shutdown::tests::given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` and its child `signals_listened_for_alone` | child now drops the receiver before waiting (D7l) | kept, stronger | Parent assertions unchanged; the child now also covers the second signal after the receiver is dropped, as the binary does. |
| `shutdown::tests::given_a_signal_raised_as_soon_as_os_signals_returns_then_it_reaches_the_receiver` with child `signal_raised_alone` | new (D7f) | supported by the dev server's `os_signals` contract (reviews/T20/adversary.md D7f) | The child returns at once when `SIGNALS_ALONE` is unset, as the existing child does. |

## Round 2 changes (a7e3dc9 to b8b9d06)

| Test | Change | Status | Notes |
|---|---|---|---|
| `live_start::given_an_event_frame_before_the_first_start_frame_then_it_is_a_response_error_and_no_reconnect` | adds `assert_eq!(response.body(), event_object(1).as_bytes())` | kept, stronger | All earlier assertions are still there. Section 7 / TIDY.md item 1 says the body is the frame's `data`. This refuses adversary A5. |
| `live_start::given_an_event_frame_before_the_start_frame_of_a_reconnect_then_it_is_a_response_error_and_no_reconnect` | cases now written as `(first, early, rest, seqs)`, with `second = [event(early)] ++ rest`; `matches!` replaced by `let Error::Response(response) = .. else panic!`; adds a body assertion | kept, stronger | Still four cases, and the inputs are the same as before: `[event(4), start(4)]`, `[event(4)]`, `[event(6), stream_end()]`, `[event(1), start(1)]`, with the same first connections and `seqs`. Still checks the variant, the message and two requests. Now also checks the body equals `event_object(early)`. |
| `shutdown::tests::given_the_receiver_dropped_before_any_signal_when_two_come_then_the_process_exits_1` with child `signals_dropped_alone` | new | supported (reviews/B8/adversary.md D3; the dev server's signal contract, as the existing second-signal test) | No library source changed, so this tests behaviour the code already had. It asserts exit code 1 and the "a second signal: exiting at once" message, the same as the existing second-signal test. The child returns at once when `SIGNALS_ALONE` is unset, like the other children. |

No test was removed or weakened in round 2.

## Rust tests asserting behaviour with no support

None. The new client tests rest on PROTOCOL.md section 7 at a61a75a and founder decision 83 (TIDY.md item 6, MAPPING.md live stream row); the new shutdown test rests on reviews/T20/adversary.md D7f.

## Result

Round 2: the changes since a7e3dc9 only add assertions and one test. Every round-1 finding still holds.


Missing: none. Weakened: none. Every Go case of the three changed PostgreSQL tests (both `deadline` rows, all three `TestLiveOpen` rows, both `TestUnreachablePrimary` live cases) is still run with the same inputs and asserted as strongly as at the base. The removed and changed client tests are each covered by a new test or describe behaviour that decision 83 removed.
