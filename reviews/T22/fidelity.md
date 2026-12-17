Commit: e74732dba0b7feb91b2efca7480ff0bcd258f04f
Verdict: pass

# Slice T22: fidelity review (round 2)

Base `d532fd89833aa80a80465ff96efaaa231e9c66da`; Go checkout `/home/user/gotoes` at `d9c89c7`.

The slice adds tests only. Round 1 reviewed `b7ff1bf` (pass). Round 2 reviews the whole diff from the base to `e74732d`, which adds `be939e3` and `0a70b1e` (tests only) and `e74732d` (`TIDY.md` only). Every line the full diff removes from `crates/` was listed and accounted for: the helpers made `pub(crate)`, imports, the reflowed comment in `serve.rs`, and `Fault::StartByTimeAtOne` with its `starts_by_time` match (replaced as round 1 records). No test was removed and no assertion was loosened.

The tests were run in a scratch worktree at `e74732d` with its own target directory and `CARGO_BUILD_JOBS=2`: `cargo nextest run -p gotoes-testkit -p gotoes-postgres -p gotoes-client -p gotoes-authorise -E 'test(/live_start|called_within|resume_opening|not_counted_against_the_limit|different_callback_errors|starts_with_no_sequence/)'`. 47 tests ran and all passed. The worktree and target directory were removed.

## Go tests that bear on the slice

| Go test (file) | Status | Rust test / reason |
|---|---|---|
| `TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError` (`authorise/filter_map_test.go`) | ported (unchanged by the slice) | The slice does not touch it. The new equality test is not a port: Go's error has no equality. |
| `TestClient_GivenFilterMap…` (the other four tests in `authorise/filter_map_test.go`) | not touched | Unchanged by the slice. |
| `TestLiveStream_Next`, `_WithFilter`, `_ContextCancellation`, `_GetChannel`, `_MissedEvents`, `_Close`, `_ConcurrentReaders` (`postgresstore/live_stream_test.go`) | not touched | None of these tests a payload that does not decode, and Go has no `limit`. The slice's diff changes no test ported from them. |
| `TestLiveStart_*` (`postgresstore/live_start_rule_test.go`), `TestLiveStartNotReady_*` (`postgresstore/live_start_not_ready_test.go`) | not touched | These test where a stream begins to deliver. None reads a reported start (`LiveStart`). The slice's diff changes no test ported from them. |
| Go client resume | none in Go | Go's client does not resume (decision 87; `GO-FINDINGS.md` finding 27). |
| Forwarding store | none in Go | `MAPPING.md` row "none in Go" for `ForwardingStore::called_within`. |

No Go test function or table case that bears on the slice is missing or weakened.

## Existing Rust tests changed by the diff

| Test | Before | After | Status |
|---|---|---|---|
| `contract::fault_tests::live_start_tests::starts_with_no_sequence_refuses_a_start_by_time` | `Fault::StartByTimeAtOne` broke `Time`, `Interval` and `LatestOfSchemaType` at once, so a suite case that left out two of the three starts was still refused. | `Fault::StartAtOne(NoSequenceStart::Time)`. Three new siblings cover `Beginning`, `Interval` and `LatestOfSchemaType`, so each start is refused on its own. | strengthened |
| `contract::fault_tests::live_start_tests::live_start_runs_each_case` | The `StartByTimeAtOne` entry expected the panic to name the case `a start by time, by schema type or from the first event reports no start`. | `StartAtOne(NoSequenceStart::Interval)`, with the same expected case name. That fault still fails the same case, which `starts_with_no_sequence` names. | ported, same assertion |
| `gotoes-client/tests/client/resume.rs` `response`, `read` | private helpers | `pub(crate)`, with their bodies unchanged | no test change |
| `gotoes-server/tests/support/serve.rs` | module comment | the same comment, reflowed | no test change |

`FaultyStream::starts_by_time` was replaced by `starts_as(NoSequenceStart)`. It matches the same three starts and `Beginning`. No other fault or test used it.

## Changes since round 1 (`b7ff1bf..e74732d`)

| Test | Change | Status | Support |
|---|---|---|---|
| `forwarding::tests::given_too_few_calls_then_called_within_fails_when_its_time_has_passed` | Was one failing wait of 3 s (`FAILING_WAIT`). Now loops over `WINDOW` (50 ms) and `FAILING_WAIT` (3 s), asserting for each that the elapsed paused time equals the wait exactly and that the task panicked. | strengthened: the 3 s case is kept with the same assertions, and a 50 ms case is added | `MAPPING.md` row of `ForwardingStore::called_within` ("within `within`, which the caller gives"). No Go equivalent. |
| `live_start_tests::starts_with_no_sequence_refuses_the_readers_position` (new) | `Fault::StartAtCaughtUp`: a stream that would report no start reports the store's newest sequence when the factory's `caught_up` last ran. The suite case `live_start::starts_with_no_sequence` must refuse it. | new, test-kit only | The suite case asserts `None` for each of `Beginning`, `Time`, `Interval` and `LatestOfSchemaType` (decisions 77 and 85); the fault checks that assertion. The suite case itself is unchanged by the whole diff. No Go test reads a live start. |
| `FaultyStore` / `FaultyStream` / `Faulty::caught_up` | Record the newest sequence at `caught_up` and pass it to each stream, only under `Fault::StartAtCaughtUp`; `caught_up` still panics under `Fault::CaughtUpPanics`. | test-kit plumbing, no assertion changed | Test-kit behaviour only. |
| `gotoes-postgres` `live_stream::tests::a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit` | Adds `assert!(matches!(stream.ended(), Some(Error::Read(_))))` after the failed read. Earlier assertions unchanged. | strengthened | Go `bufferedLiveStream.deliver` (`postgresstore/live_stream.go`, at `d9c89c7`): on a decode error it sets `s.failure = err` and returns the error; the comment says "A decode error ends the stream". Rust `LiveStream::ended` returns `self.failure` (Go: `failure`). |
| `resume_opening.rs` `FIRST_RESUME_WAIT` | Doc comment reworded ("A bound the wait ... stays under"); value (150 ms) and assertions unchanged. | no test change | — |

## New Rust tests and their support (round 1)

| New test | Behaviour asserted | Support |
|---|---|---|
| `forwarding::tests::given_a_call_made_late_within_a_long_wait_then_called_within_returns` | A 5 s `called_within` returns when the call is made at 4 s of Tokio time. | `MAPPING.md` row of `ForwardingStore::called_within` ("within `within`, which the caller gives"). No Go equivalent. |
| `forwarding::tests::given_too_few_calls_then_called_within_fails_when_its_time_has_passed` | A 3 s wait with no call panics at exactly 3 s. | The same row ("panics … when that has not happened within `within`"). |
| `live_start_tests::starts_with_no_sequence_refuses_a_start_from_the_beginning`, `…_by_interval`, `…_by_schema_type` | The suite's no-sequence case is refused when only one start reports sequence 1. | The suite's own case (`live_start::starts_with_no_sequence`, decisions 77 and 85). No Go test reads a live start, as the module comment says. |
| `live_start_tests::starts_with_no_sequence_waits_for_the_reader` | The no-sequence case calls `caught_up`. | `with_two`'s documented wait in the suite. Test-kit behaviour only. |
| `resume_opening::given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait` | After three 503s at the opening, the first resume waits at least 100 ms and less than 150 ms. | Decision 87 (b), and the approved Q1 rows under decision 88. The `MAPPING.md` §6 historical-query row says waits are 100 ms doubling to 5 s, and that the opening's attempts count separately from the interruptions after the response opens. The row does not say in words that the waits start again at 100 ms when the response opens. It is the reading the row's separation of the opening implies, and the lead recorded it as required in `TIDY.md` "2026-12-17, slice Q1" item 11(a). Go has no resume. |
| `gotoes-postgres` `live_stream::tests::a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit` | A buffered entry that does not read gives `Error::Read` and is not counted against `limit`. An entry that reads is counted. | Go `bufferedLiveStream.deliver` (`postgresstore/live_stream.go:148`): a decode error becomes the stream's failure and returns no event. The limit is decision 87. A stream that has failed does not deliver, so counting the failed entry would have no source. |
| `public_api_steps::given_only_public_items_then_failures_with_different_callback_errors_are_not_equal` | Two `FilterMapError`s are equal when their callbacks' errors are equal, and not equal when those errors differ. | `MAPPING.md` row of `FilterMapError` (derives `PartialEq, Eq`), and `TIDY.md` "2026-12-17, slice C4" item 1. Go's error has no equality. |

No new Rust test asserts behaviour without support in a Go test, Go source, founder decision or approved `MAPPING.md` row.

## Notes

- Round 1 noted that the PostgreSQL test did not check that the stream ends after a failed read. `0a70b1e` adds that assertion, with Go's `deliver` as its source.
- The PostgreSQL test still calls `deliver` directly after the failure to check that an entry that reads is counted; it tests `deliver`'s counting, not `next`, so it does not contradict the stream having ended.
- Gaps the brief names as having no Go equivalent: Go has no forwarding store, no `LiveStart` test, no client resume and no `limit`. Each is recorded in `MAPPING.md`, `PLAN.md` decision 87 or `GO-FINDINGS.md` finding 27.
