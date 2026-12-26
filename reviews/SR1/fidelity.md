Commit: 383a2815a19625d6684aa85935cfd653f4b92a0d
Verdict: pass

Confirm pass at 383a281 (branch slice-SR1). The first round reviewed
9286009 and passed; its findings follow this section, still true at 383a281.

## Changes from 9286009 to 383a281

`git diff 9286009 383a281` changes, beyond `reviews/` and `MAPPING.md`
wording (the preamble on `live/cursor.rs`, and `into_latest`'s live case
described as keeping each window event's sequence and creation time):
- `query_rules/boundaries_tests.rs`:
  - `given_a_revision_expired_at_the_read_then_the_one_before_it_is_the_boundary`
    now puts the older revision at 2 above a `received` at 1, with the
    expired revision at 4: it expects `[2, 3, 5]`. The old fixture had the
    older revision at 1, so a rule that fell back to the beginning gave the
    same result; the new one tells the two apart. Matches Go:
    `resolveLatestSchemaBoundaries` skips the expired event
    (`eventMatchesRange`), the boundary is 2, and `eventMatchesQuery` hides
    4 and selects 5. Stronger, not weaker.
  - `given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary`
    now has the revisions at 2 and 4: `to_seq` 3 gives `[2, 3]` and
    `to_seq` 4 gives `[4]`. Matches Go (boundaries resolved with
    `ToSequence` only; 5 is above `to_seq`). Stronger in the same way.
  - New: `given_two_filters_accepting_the_same_revision_then_it_is_the_boundary_of_both`
    (a delivery filter and an empty filter, both with boundary 3, expects
    `[3, 4]`). Matches Go's per-filter boundaries and `eventMatchesQuery`.
- `gotoes-memorystore/src/live/reported_start_tests.rs`, new:
  `given_the_newest_event_erased_then_a_stream_reports_the_highest_sequence_assigned`.
  It is marked "New" and does not claim to be a Go port; the module comment
  already says no Go test reads the reported start. `Now` reporting the
  highest sequence assigned matches Go's `createFromNowLiveStream`
  (`nextSeq - 1`, which counts erased events). `LatestN` with nothing
  selected reporting the same is founder decision 94.
- `gotoes-memorystore/src/query.rs` and `query_rules/start.rs`: comment
  and doc wording only; no code changes.

No test was removed or loosened. I ran
`cargo test -p gotoes -p gotoes-memorystore` at 383a281 in the scratch
worktree `fid-sr1-confirm-383a281`, under a timeout and with
`CARGO_BUILD_JOBS=2`. Every binary passes. The memory store's unit tests go
from 444 to 445 and `gotoes`'s unit tests from 175 to 176. Every other test
binary has the same count as at 9286009.

## First-round findings (9286009), still true at 383a281

Fidelity review of slice SR1 (the shared query rules in `gotoes::query_rules`)
at 9286009, against base 5211ab4 and Go `d9c89c7` (`/home/user/gotoes`).

## Method

- Read the diff 5211ab4..9286009. No test file was deleted or changed: the
  only test files in the diff are new (`crates/gotoes/src/store/query_rules/`
  `tests.rs`, `fixture_tests.rs`, `boundaries_tests.rs`, `start_tests.rs`,
  `latest_n_tests.rs`, and `crates/gotoes/tests/public_api_query_rules.rs`).
  The five memory store files removed (`latest_schema.rs`, `selection.rs`,
  `start.rs`, `visibility.rs`, `window.rs`) held no `#[cfg(test)]` module.
- Listed every test of the workspace (`cargo test --workspace -- --list`) at
  5211ab4 and at 9286009, each in its own scratch worktree and target
  directory. 3155 tests at the base, 3205 at the commit. Nothing was removed:
  the only three names missing at 9286009 are doctests whose line numbers
  moved (`event::ErasureConfig` 173 -> 196, `event::EventMetadata` 60 -> 68,
  `store::EventStore` 42 -> 43), and they are present at their new lines. The
  50 new tests are 46 in `query_rules` and 4 in `public_api_query_rules.rs`.
- Ran `cargo test -p gotoes -p gotoes-memorystore` at 9286009 under a
  timeout: every test passes (the memory store's 444 unit tests and its
  contract file among them).
- Mapped each Go test of `memorystore` that exercises the moved rules
  (`eventMatchesFilters`, `eventMatchesRange`, `eventMatchesQuery`,
  `resolveLatestSchemaBoundaries`, `liveStartCursor`, `cursorBeforeLatestN`,
  the `LatestN` cut of `QueryEvents`, `snapshotOf`), and the contract suites
  those tests run, to its Rust test, and checked the inputs and expected
  results of the ones listed below.

## Go tests and their status

The memory store's tests are unchanged by this slice; the Rust tests named
below exist at both commits and pass at 9286009.

| Go test (file) | Status | Rust test |
|---|---|---|
| `TestStore_EventMatchesSingleFilter` (`store_extended_test.go`), all 9 table cases | ported | `query::tests::given_two_events_when_read_with_each_filter_then_the_filter_decides_which_is_returned` (the same 9 cases, same filters, same sequence, same expectation) |
| `TestQueryEvents_MultipleFilters` (`store_extended_test.go`) | ported | `query::tests::given_two_filters_when_read_then_events_either_accepts_are_returned_in_order` (asserts the exact ids in order, which is more than Go's set check) |
| `TestFilterContract_GivenAMemoryStore_WhenQueriedHistorically_*` (`filter_contract_test.go`), every case of `internal/filtercontract` | ported | `query::tests::given_the_filter_contract_when_each_case_is_read_historically_then_it_returns_the_contracts_events` (against `golden/filter_contract.json`) |
| `TestFilterContract_GivenAMemoryStore_WhenStreamed_*` (`filter_contract_test.go`) | ported | `live::contract_tests::given_the_filter_contract_when_each_case_is_streamed_then_it_delivers_the_contracts_events_before_the_sentinel` |
| `TestStartPositionContract` (`start_position_test.go`; `testutil.RunStartPositionContract`, 13 cases) | ported | `tests/contracts.rs::given_the_start_position_contract_then_the_store_keeps_it` (`gotoes_testkit::assert_start_position`, one function per Go case in `contract/start_position.rs` and `contract/start_time.rs`) |
| `RunStartPositionContract`'s selector-rejection table (SinceSequence, FromTime, FromInterval, FromNow, FromLatestSchemaType combined) | not applicable | `MAPPING.md` line 307: "The start-selector rejection cases have no form: `Start` holds one selector" |
| `TestTimeErasureContract` (`start_position_test.go`) | ported | `tests/contracts.rs::given_the_time_erasure_contract_then_the_store_keeps_it`; also `query::tests::given_an_expired_event_written_in_another_zone_when_read_then_it_is_hidden_by_sequence_and_query` |
| `TestFromLatestSchemaTypeContract` (`from_latest_schema_type_test.go`; 8 cases) | ported | `tests/contracts.rs::given_the_latest_schema_type_contract_then_the_store_keeps_it` (`gotoes_testkit::assert_latest_schema_type`, one function per Go case in `contract/latest_schema.rs`) |
| `RunFromLatestSchemaTypeContract`'s combination table (SinceSequence, FromTime, FromInterval, LatestN) | not applicable | `MAPPING.md` line 307 (`Start` holds one selector) |
| `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail` (`live_stream_test.go`), the tail part | ported | `live::tests::given_a_live_read_from_the_latest_schema_type_when_more_are_appended_then_it_delivers_the_boundary_and_the_tail` (3 events, namespace filter, 2 more, expects 3..5) |
| the same test, its two refusals (since sequence, from now) | not applicable | `MAPPING.md` line 307 (`Start` holds one selector) |
| `TestLiveStreamSinceSequence` (`stream_test.go`) | ported | `live::tests::given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come` |
| `TestLiveStreamEventDelivery` (`stream_test.go`) | ported | `live::tests::given_a_reader_waiting_when_a_second_event_is_appended_then_each_is_delivered_once` |
| `TestMemoryStore_LiveStreaming` (`store_test.go`) | ported | `live::tests::given_a_live_stream_when_an_event_is_appended_on_another_task_then_it_is_received` |
| `TestLiveStreamDeliversEveryEventOnceInOrderAcrossTheHistoryBoundary` | ported | `live::tests::given_history_read_in_part_when_events_are_appended_while_it_reads_then_each_is_delivered_once_in_order` |
| `TestLiveStreamOnlineIsFalseForHistoryAndTrueForEventsAppendedAfterItOpened` | ported | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` |
| `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock` | ported | `live::tests::given_appends_on_one_thread_when_latest_n_streams_are_made_on_another_then_both_finish` |
| `TestLiveStreamStillDeliversUnreadEventsAfterAnAggregateIsErased` | ported | `live::tests::given_a_reader_past_an_aggregate_when_it_is_erased_then_the_unread_events_still_come_in_order` |
| `TestPublisherSignalsOnlyTheSubscribersWhoseStreamWouldReturnTheEvent` (`subscription_test.go`; the wake-up applies the selection) | ported | `live::tests::given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once` |
| `TestAtLeastSequence_GivenASequenceTheStoreHolds_*`, `_GivenASequenceAboveEveryCommittedOne_*`, `_GivenToSequenceAtTheTipAndAnAtLeastSequenceAboveIt_*`, `_GivenTheTipsEventErased_*` (the read's `to_seq` rule) | ported | the four tests of `query::at_least_tests`, each naming its Go test |
| `TestAtLeastSequence_GivenANegativeValue_*`, `TestAtLeastSequence_GivenALiveQuery_*`, `TestFromPrimary_GivenALiveQuery_*` | not applicable | `MAPPING.md` line 308 (`Seq` cannot be negative; `at_least` and `from_primary` belong to `Delivery::Historical`) |
| `TestFromPrimary_GivenAHistoricalQuery_ThenItReadsAsWithout` | ported | `query::tests::given_a_read_from_the_primary_then_it_reads_as_without` |
| `TestGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound` (the expiry rule, now `EventMetadata::is_expired`) | ported | `query::tests::given_an_expired_event_when_read_by_sequence_then_it_is_not_found` |
| `TestStore_WaitForSequence`, `TestLiveStream_GetChannel`, `TestLiveStream_GetChannelWithOptions`, `TestHistoricalStream_GetChannel` (read through the rules) | ported | `traits::tests` (each names its Go test); unchanged |

Missing: none. Weakened: none.

## The new tests of `gotoes::query_rules`

Go has no unit test of these private methods; the 46 new tests are new unit
tests of the moved rules, not ports of Go tests, and their module comments
name the Go functions they test (`eventMatchesRange`, `eventMatchesQuery`,
`resolveLatestSchemaBoundaries`, `liveStartCursor`, `cursorBeforeLatestN`).
`tests.rs`'s expiry test names the memory store test it copies. The rule
"a ported test names the Go test it came from" is kept: every ported test in
the memory store names its Go test, and the new tests do not claim to be
ports.

I checked each new test's expectation against the Go source or an approved
record:
- Selection (`tests.rs`): filters alone for `Beginning`, `LatestN`, `Now`;
  `AfterSeq` strictly above; `Time` at or after (Go: `Created.Before`
  excluded); `to_seq` inclusive; expiry at `expires_at <= now` (Go:
  `!ExpiresAt.After(now)`); the snapshot selection as `snapshotOf`
  (`eventMatchesFilters` with empty options). Supported by Go.
- Boundaries (`boundaries_tests.rs`): per-filter boundary with the filter's
  schema types left out, the boundary event delivered whatever the filter's
  schema types, later events by the filter, no boundary means the filter
  alone, an expired or above-`to_seq` revision skipped, boundaries fixed at
  creation, an expiring boundary hidden later while the boundary stays.
  Each matches `resolveLatestSchemaBoundaries` and `eventMatchesQuery`.
- Start and `LatestN` (`start_tests.rs`, `latest_n_tests.rs`): the reported
  start and position for `LatestN` depart from `cursorBeforeLatestN` as
  founder decision 94 records (one below the first of the window, the
  highest sequence when none is selected); for `LatestOfSchemaType`, one
  below the boundary only for one filter that holds the type or has no
  schema types (founder decision 92, slice R1); `Now` reports the highest
  sequence (`createFromNowLiveStream`, `nextSeq - 1`). The window and the
  `limit` cut follow decision 90. The `LatestN` cut (the last n selected,
  ascending, `to_seq` and expiry applied) matches `QueryEvents`.

Rust tests that assert behaviour no Go test or Go source has:
1. The read-count tests (`given_a_start_that_needs_no_boundaries_then_the_events_are_not_read`,
   `given_every_filter_has_its_boundary_then_no_older_event_is_read`,
   `given_a_filter_with_no_boundary_then_every_event_is_read`,
   `given_n_selected_then_no_older_event_is_read`,
   `given_fewer_than_n_selected_then_every_event_is_read`, and the read
   counts in `start_tests.rs`). Go reads every event. They test the stopping
   rule that the SR1 rows in `MAPPING.md` set out ("each rule stops reading as
   soon as it can answer"), and it has no effect on what a read returns.
2. The failed-read tests (`given_a_failed_read_then_the_selection_fails_with_it`,
   `given_a_failed_read_then_the_start_fails_with_it`) and the `Interval`
   refusal (`given_an_interval_start_not_resolved_to_a_time_then_the_selection_is_refused`).
   Go's memory store cannot fail a read, and `QueryEvents` resolves the
   interval before it selects. Both are in the SR1 rows ("Errors: ...").
3. The `LatestN`, window and `LatestOfSchemaType` start tests that depart
   from Go: founder decisions 90, 92 and 94, as listed above.
All are backed by approved records, not by Go. None contradicts Go.

## Notes (not failures)

- `public_api_query_rules.rs::given_an_interval_start_then_the_selection_is_refused_as_not_supported`
  checks only `is_err()`. That file only checks that the public surface can be
  used, and `tests.rs::given_an_interval_start_not_resolved_to_a_time_then_the_selection_is_refused`
  checks the message ("this start is not supported"), so the refusal is
  still checked in full. No Go test is weakened by it.
- The SR1 rows in `MAPPING.md` are still marked `proposed`. This review does
  not decide their status.
