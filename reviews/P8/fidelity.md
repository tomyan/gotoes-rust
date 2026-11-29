Commit: f4ef155922755cda9c0226f354dd559b968b7e62
Verdict: pass

Slice P8: the SQL text of erasure, and the notification an append sends (`crates/gotoes-postgres`, modules `bound_statement`, `erasure`, `notification`).
Base commit: 895257a. Slice commits: 53b0720, 289f525, a2bfd0b and 44e46b3. Go reference: `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514, the commit `golden/SOURCE` records.
This report replaces the one written at da8f284. It was made afresh from the Go test files and the Rust tests at f4ef155.

## Summary

No Go test is missing and none is weakened. Every Go assertion that needs no database has a Rust test with Go's inputs and the same or a stricter comparison. Every Go test, or half of one, that needs a database, a store or a connection is named in a row of `MAPPING.md`, section "Erasure SQL and notifications (slice P8)", with the slice that owes it.

The one finding of the report at da8f284 is closed. `MAPPING.md` now has the row "`Store.notifyCommitted` running the statement: one notification after a committed append, from `AddEvent`, `AppendEventFromSnapshot` and `AddEventBatch`, on its own connection, with a Warn log when it fails", status "not yet mapped", with slice E2. It names the three tests of `postgresstore/notification_channel_test.go` whose database half E2 owes, says they are ported here only as far as what `notify_statement` returns, and names the three tests of `postgresstore/notify_failure_test.go`. `PLAN.md` (the entry for `P8`) now lists "in E.2, sending the notification after each committed append with its Warn log on failure".

Changes since da8f284 that touch tests:

- a2bfd0b removed `notification::notification_channel`. The tests that used it (`given_each_table_go_was_given_then_its_channel_is_gos`, `given_the_default_table_then_its_channel_is_events`, `given_a_table_name_with_capitals_then_the_channel_and_the_notification_keep_them`) now call `table_name::notification_channel`, which `notify_statement` also calls. No test was removed and no assertion changed. The row for `Store.notificationChannel` points to the table-name section, where the function is mapped.
- 44e46b3 added three tests and more reference cases. No test was removed; no expected value was changed except the pinned case counts, which rose with the file.

## Checks made

- The working tree does not differ from f4ef155 (`git diff --stat f4ef155` is empty). The Go checkout is at 9bdd029 with no changes, and was not changed.
- `cargo test -p gotoes-postgres` on that tree, in a separate target directory: 64 passed in the library and 42 in `tests/names_and_schema`, 0 failed, 0 ignored. 34 of the 64 are in this slice's modules (`bound_statement` 1, `erasure` 23, `notification` 10).
- Reference file: I copied the Go checkout (`git archive HEAD`) to a scratch directory, placed the generator of f4ef155 as `postgresstore/zz_gen_test.go` and ran it as its header says, with `DATABASE_URL` unset. The output is byte for byte the `golden/postgres_erasure.json` of f4ef155 (7,011 lines).
- The generator calls the Go code itself (`Store.EraseExpiredEvents`, `Store.erasureOverdue`, `Store.eraseAggregateEvents`, `Store.notifyCommitted`, `Store.notificationChannel`, `store.ErasableBefore`, `store.ValidateEraseScope`, `erasureBatchSize`, `pq.QuoteIdentifier`) and records what a `database/sql` driver received. It does not restate the SQL.
- Each Rust table test pins the number of cases it reads, and the numbers are those of the regenerated file: `erasable_before` 13, `expiry` 44, `erase_expired` 30, `erasure_overdue` 33, `erase_aggregate` 93 with 15 refused, `notify` 49, `listen` 54 with 12 tables (the empty name left out of the channel test, and covered by `given_an_empty_table_name_then_the_notification_is_still_built` and the `notify` cases). A shortened reference file fails.
- I read the Rust sources against the Go sources named for the slice. The texts, the order of parameters, the order of the scope check, the `< 1` rule and the highest sequence as the payload agree.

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
| / respects batch size | later slice | Same row. `LIMIT $3` and the batch size as the third argument are in the same reference test. |
| / returns zero when no expired events | later slice | Same row. |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` | later slice | Same row; it appends, queries and deletes. The rule it rests on is checked here by `given_a_clock_in_another_zone_then_the_result_is_in_utc`, which names this Go test and uses its offset of nine hours, and by `given_each_expiry_and_run_time_go_was_given_then_the_event_is_erasable_exactly_when_go_says`. |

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
| `awaitListenOn` (helper: `LISTEN` and `pq.QuoteIdentifier(channel)`) | ported | `given_the_default_channel_then_the_listen_statement_quotes_it`, and `given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` (54 channels through lib/pq's own function). |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported (the statement); later slice (the sending) | `given_a_store_on_its_own_table_when_one_event_is_appended_then_the_tables_channel_is_notified_with_its_sequence`: the channel is the table name and the payload the sequence in decimal, by equality. That the append sends it after it commits and a listener receives it: row "`Store.notifyCommitted` running the statement", slice E2, which names this test. |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported (the statement); later slice (the sending) | The same Rust test, whose comment names both Go tests; both Go paths send through `notifyCommitted`. The same row, which names this test. |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | ported (the statement); later slice (the sending) | `given_ten_events_are_appended_then_one_notification_carries_the_highest_sequence`: ten sequences, one statement (the function returns at most one), the payload the highest. The reference test adds unsorted, repeated, negative and extreme batches, and batches of 16 to 1,000 with the highest first, in the middle and last. That the batch append sends it, once, before the next append's: the same row, which names this test. |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | later slice | Row "`Store.AddEventBatch` delivering to a live stream": phase E slices 2 and 5. The row names this test. |

### `postgresstore/notify_failure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | later slice | Row "`Store.notifyCommitted` running the statement": slice E2 "owes the three tests of `postgresstore/notify_failure_test.go`". Its `channel=events` for the table `events` is `given_the_default_table_then_its_channel_is_events`. |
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

Only the first group is not supported by a Go test or the Go source. It does not affect the verdict: it is recorded in `MAPPING.md` and is the founder's to approve with that row.

1. The ends of the years `OffsetDateTime` holds: `given_the_earliest_time_plus_the_margin_then_the_result_is_the_earliest_time`, `given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time` and `given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time` assert that `erasable_before` returns the earliest or latest time held, where Go's `time.Time` returns the true instant. This is a rule of the Rust type only. It is written in the row for `store.ErasableBefore` (status "proposed"). `given_the_latest_time_then_the_result_is_the_margin_before_it`, `given_a_time_whose_utc_form_is_past_the_latest_by_less_than_the_margin_then_the_result_is_exact` and the new `given_a_time_near_the_earliest_at_an_offset_west_of_utc_then_the_result_is_exact` are plain subtraction and agree with Go.
2. `given_the_refusals_then_each_is_an_error` and the new `given_a_format_width_or_precision_then_the_refusal_texts_are_unchanged`: that the two refusals implement `std::error::Error`, and that a width or precision in a Rust format string leaves their text as it is. Rust constructs; Go's errors are `error` values with one text.
3. `given_several_parameters_empty_then_the_first_in_gos_order_is_named`, `given_each_refusal_then_its_text_is_gos`, `given_each_erase_scope_go_was_given_...`: from `internal/store/erase.go` (the order of its list and its text) and the reference file.
4. `given_a_batch_size_of_one_then_it_is_accepted`, `given_the_runs_batch_size_then_the_statement_limits_to_one_thousand_at_the_watermark`: from `batchSize < 1` in `erase_expired.go` and `erasureBatchSize`.
5. `given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`: `Store.erasureOverdue` has no Go test of its text; the reference file records it from the Go method.
6. `given_each_erase_expired_call_go_was_given_...` pairs each of the 30 recorded calls with each of the 13 clock readings. Go reads the clock itself, so the generator records the first argument as `time:now-margin` after checking that it lies between `store.ErasableBefore` of the times before and after the call; the Rust test puts Go's `ErasableBefore` result for each reading in its place. Both sides of the substitution are Go's.
7. `given_a_table_name_with_capitals_then_the_channel_and_the_notification_keep_them`, the new `given_an_empty_table_name_then_the_notification_is_still_built`, and the reference cases on the tables `Quotes`, `two words`, `quo"te`, the empty name and names with white space, a NUL or a byte order mark: no Go store can be on such a table, because the constructor refuses the name. The generator sets the name on a built store to record that `notificationChannel` and the statements write it as given. Supported by the Go source, and stated in the section's first paragraph of `MAPPING.md`.
8. `given_each_channel_go_was_given_...` with channels a store cannot have (a NUL, a quote, 200 to 5,000 bytes): lib/pq's `QuoteIdentifier`, recorded from lib/pq itself.
9. `given_a_statement_when_written_in_the_generators_form_...` tests the test helper `sent`, not library code.

## Observations

1. Where Go asserts "an error", Rust asserts the named error and its text; where Go asserts `ErrorContains`, Rust asserts the same substring and, through the reference file, the whole text.
2. The `LIMIT` parameter is `i64` where Go's is `int`; the reference file includes the largest and least `int` of a 64-bit build and they agree. Recorded in the row for `erasureBatchSize`.
3. The note of the row "`Store.notificationChannel`, `maxIdentifierBytes`" lists the refused names `Quotes`, `two words` and `quo"te`; the reference file now has five more (the section's first paragraph lists them). The note is true as far as it goes.
