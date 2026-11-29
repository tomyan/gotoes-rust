Commit: da8f284f54efef40e3d3a6c2639167f7e4ffb52a
Verdict: fail

Slice P8: the SQL text of erasure, and the notification an append sends (`crates/gotoes-postgres`, modules `bound_statement`, `erasure`, `notification`).
Base commit: 895257a. Slice commits: 53b0720 and 289f525. Go reference: `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514, the commit `golden/SOURCE` records.
This report replaces the one written at 53b0720. It was made afresh from the Go test files and the Rust tests at da8f284.

## Summary

The eight findings of the report at 53b0720 are closed: `MAPPING.md` now has rows for `gotoes.EraserStore`, for the memory store's `EraseAggregateEvents`, `eraseExpired` and `erasable` (naming each test and each half left for phase A slice 7), and for `Store.AddEventBatch` delivering to a live stream (phase E slices 2 and 5).

No Go test is missing. No assertion that needs no database is weakened: each has a Rust test with Go's inputs and the same or a stricter comparison.

The verdict is fail on one point of the record, which the report at 53b0720 did not raise. No Rust code or test needs to change.

**Finding.** Three Go tests in `postgresstore/notification_channel_test.go` are ported only as far as the statement, and the rest of what they assert has no row:

- `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified`
- `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified`
- `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence`

Go asserts that each of the three append paths sends the notification once the append has committed, and that a listener on the table's channel receives it (for the batch: exactly one, before the next append's). The Rust tests assert what `notify_statement` returns; no Rust test asserts that an append sends it, and none can in this slice. The definition allows that only with a row in `MAPPING.md`. The row "the statement of `Store.notifyCommitted`" covers the statement, and its note places only "the Warn log on a failed send" with the append. No row has the sending itself (`Store.notifyCommitted` as called by `AddEvent`, `AppendEventFromSnapshot` and `AddEventBatch`) as "not yet mapped", and no row names these three tests as owed by a later slice. Compare the erasure rows, where `Store.EraseExpiredEvents`, `Store.EraseAggregateEvents` and the rest that run the statements have their own "not yet mapped" row, and the P3 section, where the row for running the append lists the Go test files slice E2 owes. As the record stands, slice E2 could build an append that never sends the notification and neither a ported test nor a row would show a test is owed.

What turns this to pass: one "not yet mapped" row in the P8 section (or the same words added to the note of the row for the statement of `Store.notifyCommitted`) for `Store.notifyCommitted` running the statement after a committed append, from `AddEvent`, `AppendEventFromSnapshot` and `AddEventBatch`, with slice E2, saying that slice owes the database half of the three tests above and the three tests of `postgresstore/notify_failure_test.go`.

## Checks made

- The working tree differs from da8f284 only under `reviews/` (`git diff --stat da8f284`).
- `cargo test -p gotoes-postgres` on that tree, in a separate target directory: 61 passed, 0 failed, 0 ignored. 31 of them are in this slice's modules (`bound_statement` 1, `erasure` 21, `notification` 9).
- Reference file: I copied the Go checkout (`git archive HEAD`) to a scratch directory, placed the generator of da8f284 as `postgresstore/zz_gen_test.go` and ran it as its header says, with `DATABASE_URL` unset. The output is byte for byte the `golden/postgres_erasure.json` of da8f284 (2,727 lines). The Go checkout was not changed.
- The generator calls the Go code itself (`Store.EraseExpiredEvents`, `Store.erasureOverdue`, `Store.eraseAggregateEvents`, `Store.notifyCommitted`, `Store.notificationChannel`, `store.ErasableBefore`, `store.ValidateEraseScope`, `erasureBatchSize`, `pq.QuoteIdentifier`) and records what a `database/sql` driver received. It does not restate the SQL. Its `erasable` field is `expires.Before(store.ErasableBefore(now))`, the comparison of `memorystore/erase_expired.go` (`erasable`) and of the `< $1` in the statement.
- Each Rust table test pins the number of cases it reads, and the numbers are those of the file: `erasable_before` 13, `expiry` 44, `erase_expired` 25, `erasure_overdue` 28, `erase_aggregate` 66 with 15 refused, `notify` 32, `listen` 42 with 8 tables. A shortened reference file fails.
- I read the Rust sources against the Go sources named for the slice. The texts, the order of parameters, the order of the scope check and the `< 1` rule agree.

## Go tests and their status

"Later slice" means not applicable to P8 by the `MAPPING.md` row named.

### `postgresstore/erase_aggregate_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)` | later slice | Row "`gotoes.EraserStore`": phase E slice 7 and phase A slice 7. |
| `TestPostgresEraseAggregateEventsDeletesAllSchemasForExactlyOneAggregate` | later slice | Row "`Store.EraseExpiredEvents`, ..., `Store.EraseAggregateEvents`, ...": phase E slice 7. Every assertion counts rows in a database. The part that is text (four equalities, no schema condition) is compared byte for byte by `given_each_erase_aggregate_call_go_was_given_then_the_statement_or_refusal_is_gos`. |
| `TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` / empty owner | ported | `given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement`. Go's inputs (`family-a`, `dino`, `child_log`, `child-1`, one empty). Go asserts only that there is an error; Rust asserts which one, from `validate_erase_scope` and from `erase_aggregate_statement`. "Count 0, nothing deleted" is "no statement" here; the count of rows is with the row above. |
| / empty namespace | ported | same test |
| / empty aggregate type | ported | same test |
| / empty aggregate ID | ported | same test |
| `TestPostgresEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | later slice | Same row, phase E slice 7. |
| `TestPostgresEraseAggregateEventsReturnsZeroWhenNothingMatches` | later slice | Same row. |
| `TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_ThenTheErasedEventsAreNotDeliveredFromTheBuffer` | later slice | Same row ("the removal from the buffer"). |

### `postgresstore/erasure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestEraseExpiredEvents` / erases only expired events below watermark | later slice | Row `Store.EraseExpiredEvents` ...: phase E slice 7. Reads rows of a database. The conditions (`erasure_expires_at IS NOT NULL`, `< $1`, `seq <= $2`) are compared as text by `given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos`. |
| / respects batch size | later slice | Same row. `LIMIT $3` and the batch sizes 2 and 10 as the third argument are in the same reference test. |
| / returns zero when no expired events | later slice | Same row. |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` | later slice | Same row; it appends, queries and deletes. The rule it rests on is checked here by `given_a_clock_in_another_zone_then_the_result_is_in_utc`, which now names this Go test and uses its offset of nine hours, and by `given_each_expiry_and_run_time_go_was_given_then_the_event_is_erasable_exactly_when_go_says` (expiries written at +05:30, run times in UTC and at -08:00). |

### `postgresstore/erasure_run_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestErasureRun_GivenExpiredEventsBelowAndAboveThePersistedWatermark_ThenOnlyThoseBelowAreDeleted` | later slice | Row `Store.EraseExpiredEvents`, `eraseExpiredRun`, ...: phase E slice 7. |
| `TestErasureRun_GivenMoreExpiredEventsThanABatch_ThenItErasesBatchesUntilOneIsShort` | later slice | Same row ("the loop until a batch is short"). |
| `TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_ThenItIsDroppedFromTheBuffer` | later slice | Same row ("the removal from the buffer"). |
| `TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt` / 0 | ported | `given_a_batch_size_below_one_then_it_is_refused_naming_it`. The same two sizes; the text is checked with `contains` as Go's `ErrorContains`, and the error value by equality. The whole text is compared in the reference test (sizes 0, -1, -1000 and the least `int`). `require.Zero(erased)` is "no statement" here. |
| / -1 | ported | same test |

### `postgresstore/notification_channel_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `awaitListenOn` (helper: `LISTEN` and `pq.QuoteIdentifier(channel)`) | ported | `given_the_default_channel_then_the_listen_statement_quotes_it`, and `given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` (42 channels through lib/pq's own function). |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | weakened (record only) | `given_a_store_on_its_own_table_when_one_event_is_appended_then_the_tables_channel_is_notified_with_its_sequence`: the channel is the table name and the payload the sequence in decimal, by equality. That the append sends it and a listener receives it is not asserted and has no row; see the finding. |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | weakened (record only) | The same Rust test, whose comment names both Go tests; both Go paths send through `notifyCommitted`. The same finding. |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | weakened (record only) | `given_ten_events_are_appended_then_one_notification_carries_the_highest_sequence`: ten sequences, one statement (the function returns at most one), the payload the highest. The reference test adds unsorted, repeated, negative and extreme batches. That the batch append sends it, once, is not asserted and has no row; the same finding. |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | later slice | Row "`Store.AddEventBatch` delivering to a live stream": phase E slices 2 and 5. The row names this test. |

### `postgresstore/notify_failure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | later slice | Row "the statement of `Store.notifyCommitted`": "The Warn log on a failed send is ported with the append." Its `channel=events` for the table `events` is `given_the_default_table_then_its_channel_is_events`. The row does not name the test; the row asked for in the finding should. |
| `TestAppendEventFromSnapshot_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | later slice | Same row. |
| `TestAddEventBatch_GivenPgNotifyFails_WhenTenEventsAreAppended_ThenTheAppendCommitsAndOneWarningNamesTheHighestSequenceAndTheBatchSize` | later slice | Same row. |

### `postgresstore/notification_listener_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestNotificationListener_WhileCloseWaitsForLibPQ_NotifyReturnsAtOnce` | later slice | Row "`notificationListener`, `libpqListener`, ...": phase E slice 5. |
| `TestNotificationListener_GivenTheConnectionIsLostWhileListenAwaitsItsReply_ThenListenEndsWithThatError` | later slice | Same row. |
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_ThenTheListenerStaysOpen` | later slice | Same row. |

### `memorystore/erase_aggregate_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `var _ gotoes.EraserStore = (*memorystore.Store)(nil)` | later slice | Row "`gotoes.EraserStore`". |
| `TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate` | later slice | Row "the memory store's `EraseAggregateEvents`, `eraseExpired` and `erasable`": phase A slice 7. The row names this test. |
| `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` / empty owner, empty namespace, empty aggregate type, empty aggregate ID | ported | `given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement`, whose comment names this test: the same four cases, checked on `validate_erase_scope`, with the named error where Go asserts any error. The "nothing is deleted" half is with the memory store by the same row, which says so. |
| `TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | later slice | Same row, named in it. |
| `TestEraseAggregateEventsReturnsZeroWhenNothingMatches` | later slice | Same row, named in it. |

### `memorystore/erase_expired_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` | ported | `given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable`: ten minutes ago, four minutes ago and an hour from now, against `erasable_before(now)`. The count, the stored IDs and the event with no expiry are with the memory store by the row above, which says so. |
| `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | later slice | Same row, named in it. |
| `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder` | later slice | Same row, named in it. |

## Rust tests with no Go test behind them

Only the first group is not supported by a Go test or the Go source.

1. The ends of the years `OffsetDateTime` holds: `given_the_earliest_time_plus_the_margin_then_the_result_is_the_earliest_time`, `given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time` and `given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time` assert that `erasable_before` returns the earliest or latest time held, where Go's `time.Time` returns the true instant. This is a rule of the Rust type only. It is written in the `MAPPING.md` row for `store.ErasableBefore` (status "proposed") and is the founder's to approve with that row. `given_the_latest_time_then_the_result_is_the_margin_before_it` and `given_a_time_whose_utc_form_is_past_the_latest_by_less_than_the_margin_then_the_result_is_exact` are plain subtraction and agree with Go.
2. `given_the_refusals_then_each_is_an_error`: that the two refusals implement `std::error::Error`. A Rust construct; Go's are `error` values.
3. `given_several_parameters_empty_then_the_first_in_gos_order_is_named`, `given_each_refusal_then_its_text_is_gos`, `given_each_erase_scope_go_was_given_...`: from `internal/store/erase.go` (the order of its list and its text) and the reference file.
4. `given_a_batch_size_of_one_then_it_is_accepted`, `given_the_runs_batch_size_then_the_statement_limits_to_one_thousand_at_the_watermark`: from `batchSize < 1` in `erase_expired.go` and `erasureBatchSize`.
5. `given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`: `Store.erasureOverdue` has no Go test of its text; the reference file records it from the Go method.
6. `given_each_erase_expired_call_go_was_given_...` pairs each of the 25 recorded calls with each of the 13 clock readings. Go reads the clock itself, so the generator records the first argument as `time:now-margin` after checking that it lies between `store.ErasableBefore` of the times before and after the call; the Rust test puts Go's `ErasableBefore` result for each reading in its place. Both sides of the substitution are Go's.
7. `given_a_table_name_with_capitals_then_the_channel_and_the_notification_keep_them`, and the reference cases on the tables `Quotes`, `two words` and `quo"te`: no Go store can be on such a table, because the constructor refuses the name. The generator sets the name on a built store to record that `notificationChannel` and the statements write it as given. Supported by the Go source, and stated in the section's first paragraph of `MAPPING.md`.
8. `given_each_channel_go_was_given_...` with channels a store cannot have (a NUL, a quote, 200 bytes): lib/pq's `QuoteIdentifier`, recorded from lib/pq itself.
9. `given_a_statement_when_written_in_the_generators_form_...` tests the test helper `sent`, not library code.

## Observations

1. Where Go asserts "an error", Rust asserts the named error and its text; where Go asserts `ErrorContains`, Rust asserts the same substring and, through the reference file, the whole text.
2. The `LIMIT` parameter is `i64` where Go's is `int`; the reference file includes the largest and least `int` of a 64-bit build and they agree. Recorded in the row for `erasureBatchSize`.
3. `PLAN.md` (the entry for `P8`) lists what remains as "the erasure loop, the transaction, removal from the buffer, the listener connection and the Warn log on a failed notification". It does not list sending the notification after a committed append either; if the row in the finding is added, this sentence could say the same.
