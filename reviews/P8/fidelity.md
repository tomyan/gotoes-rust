Commit: 53b0720600977621873f2e639e6b2bdc921aa7f4
Verdict: fail

Slice P8: the SQL text of erasure, and the notification an append sends (`crates/gotoes-postgres`, modules `bound_statement`, `erasure`, `notification`).
Base commit: 895257a. Go reference: `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514, the commit `golden/SOURCE` records.

## Summary

No ported assertion is weakened, and every Go assertion that needs no database has a Rust test with the same inputs and the same or a stricter comparison.

The verdict is fail on the record of what was left for later, not on any test. The definition allows "not applicable" only with a row in `MAPPING.md`. Eight Go test functions in the files given for this slice have no Rust test and no row that names the Go item they test:

1. `postgresstore/notification_channel_test.go`: `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder`. It tests `Store.AddEventBatch` and a live stream. No row in `MAPPING.md` names `AddEventBatch`, `QueryEvents` with `Stream: true`, or the slice that ports this test. (Row "`matchesQuery` and the rest of `query_match.go`" mentions live streams, slice E5, for another item.)
2. `memorystore/erase_aggregate_test.go`: `TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate`, `TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused`, `TestEraseAggregateEventsReturnsZeroWhenNothingMatches`, and the "nothing is deleted" half of `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting`.
3. `memorystore/erase_expired_test.go`: the store half of `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMargin...` (`erased == 1`, `StoredIDs`), `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain`, `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder`.

For 2 and 3: `MAPPING.md` has no row for `memorystore.Store.EraseAggregateEvents`, the memory store's time-based erasure (`EraseExpiredAt`, `StoredIDs` in its test exports) or `gotoes.EraserStore` (which both `erase_aggregate_test.go` files assert at compile time). The rows for `store.ErasableBefore`, `store.ValidateEraseScope` and the two constants say "shared with the memory store ... to move to the `gotoes` crate when that store is ported", which is about the shared rule and not about these items or their tests.

What turns this to pass: rows in the P8 section of `MAPPING.md` (status "not yet mapped", naming the slice) for (a) `Store.AddEventBatch` with a live stream as tested by the test in 1, or a pointer to the existing rows of the slices that take it (E2 and E5); (b) the memory store's `EraseAggregateEvents` and time-based erasure with the tests in 2 and 3; (c) `gotoes.EraserStore`. No Rust code or test needs to change.

## Checks made

- `cargo test -p gotoes-postgres` at the reviewed commit: 55 passed, 0 failed, 0 ignored; 37 of them are in this slice's three modules.
- Reference file: I copied the Go checkout (`git archive HEAD`) to a scratch directory, placed `golden/gen/postgres_erasure_gen_test.go.txt` as `postgresstore/zz_gen_test.go` and ran it as its header says, with `DATABASE_URL` unset. The output is byte for byte the committed `golden/postgres_erasure.json` (1,788 lines). The Go checkout itself was not changed.
- The generator calls the Go code itself (`Store.EraseExpiredEvents`, `Store.erasureOverdue`, `Store.eraseAggregateEvents`, `Store.notifyCommitted`, `Store.notificationChannel`, `store.ErasableBefore`, `store.ValidateEraseScope`, `pq.QuoteIdentifier`) and records what a `database/sql` driver received; it does not restate the SQL.
- Each Rust table test pins the number of cases it reads (13, 44, 22, 25, 27 with 15 refused, 29, 18 with 5 tables), so a shortened reference file fails.

## Go tests and their status

"Later slice" means not applicable to P8 by the `MAPPING.md` row named; the test is ported with that slice.

### `postgresstore/erase_aggregate_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)` | no row | A compile-time assertion, not a test function. `MAPPING.md` has no row for `gotoes.EraserStore`. |
| `TestPostgresEraseAggregateEventsDeletesAllSchemasForExactlyOneAggregate` | later slice | Row "`Store.EraseExpiredEvents`, ..., `Store.EraseAggregateEvents`, ...": phase E slice 7. Every assertion counts rows in a database. The part that is text (four equalities, no schema condition) is compared byte for byte by `given_each_erase_aggregate_call_go_was_given_then_the_statement_or_refusal_is_gos`. |
| `TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` / empty owner | ported | `given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement`. Go's inputs (`family-a`, `dino`, `child_log`, `child-1`, one empty). Go asserts only that there is an error; Rust asserts which one, from both `validate_erase_scope` and `erase_aggregate_statement`. "Count 0, nothing deleted" becomes "no statement". |
| / empty namespace | ported | same test |
| / empty aggregate type | ported | same test |
| / empty aggregate ID | ported | same test |
| `TestPostgresEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | later slice | Same row, phase E slice 7. Needs an append after a delete. |
| `TestPostgresEraseAggregateEventsReturnsZeroWhenNothingMatches` | later slice | Same row. |
| `TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_ThenTheErasedEventsAreNotDeliveredFromTheBuffer` | later slice | Same row ("the removal from the buffer"). |

### `postgresstore/erasure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestEraseExpiredEvents` / erases only expired events below watermark | later slice | Row `Store.EraseExpiredEvents` ..., phase E slice 7. Reads rows of a database. The conditions (`erasure_expires_at IS NOT NULL`, `< $1`, `seq <= $2`) are compared as text by `given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos`. |
| / respects batch size | later slice | Same row. `LIMIT $3` and the batch sizes 2 and 10 as the third argument are in the same golden test. |
| / returns zero when no expired events | later slice | Same row. |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` | later slice | Same row; it appends, queries and deletes. The rule it rests on (an expiry written with an offset is compared as an instant with the UTC bound) is checked by `given_each_expiry_and_run_time_go_was_given_then_the_event_is_erasable_exactly_when_go_says` (expiries at +05:30, run times in UTC and -08:00) and `given_a_clock_in_another_zone_then_the_result_is_in_utc`. Neither names this Go test; see observation 3. |

### `postgresstore/erasure_run_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestErasureRun_GivenExpiredEventsBelowAndAboveThePersistedWatermark_ThenOnlyThoseBelowAreDeleted` | later slice | Row `Store.EraseExpiredEvents`, `eraseExpiredRun`, ...: phase E slice 7. |
| `TestErasureRun_GivenMoreExpiredEventsThanABatch_ThenItErasesBatchesUntilOneIsShort` | later slice | Same row ("the loop until a batch is short"). |
| `TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_ThenItIsDroppedFromTheBuffer` | later slice | Same row ("the removal from the buffer"). |
| `TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt` / 0 | ported | `given_a_batch_size_below_one_then_it_is_refused_naming_it`. Same two sizes; the text is checked with `contains` as Go's `ErrorContains`, and the error value by equality. The whole text is compared in the golden test (sizes 0, -1, -1000, the least `int`). `require.Zero(erased)` becomes "no statement". |
| / -1 | ported | same test |

### `postgresstore/notification_channel_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `awaitListenOn` (helper: `LISTEN` and `pq.QuoteIdentifier(channel)`) | ported | `given_the_default_channel_then_the_listen_statement_quotes_it`, and `given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` (18 channels through lib/pq's own function). |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported, as far as the statement | `given_a_store_on_its_own_table_when_one_event_is_appended_then_the_tables_channel_is_notified_with_its_sequence`: the channel is the table name and the payload the sequence in decimal. That a listener receives it is with the append (row "the statement of `Store.notifyCommitted`"). |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported, as far as the statement | Same Rust test; both Go paths send through `notifyCommitted`, and the Rust comment names both. |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | ported, as far as the statement | `given_ten_events_are_appended_then_one_notification_carries_the_highest_sequence`: ten sequences, one statement, payload the highest. The golden test adds unsorted, repeated, negative and extreme batches. |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | missing | No Rust test, and no `MAPPING.md` row names `AddEventBatch` with a live stream or this test. Out of what P8 can test (it needs a store and a stream), but not recorded. |

### `postgresstore/notify_failure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | later slice | Row "the statement of `Store.notifyCommitted`": "The Warn log on a failed send is ported with the append." Its `channel=events` for the table `events` is `given_the_default_table_then_its_channel_is_events`. |
| `TestAppendEventFromSnapshot_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | later slice | Same row. |
| `TestAddEventBatch_GivenPgNotifyFails_WhenTenEventsAreAppended_ThenTheAppendCommitsAndOneWarningNamesTheHighestSequenceAndTheBatchSize` | later slice | Same row. |

### `postgresstore/notification_listener_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestNotificationListener_WhileCloseWaitsForLibPQ_NotifyReturnsAtOnce` | later slice | Row "`notificationListener`, `libpqListener`, ...": phase E slice 5. |
| `TestNotificationListener_GivenTheConnectionIsLostWhileListenAwaitsItsReply_ThenListenEndsWithThatError` | later slice | Same row. Its error text ("lost before LISTEN completed") belongs to the listener. |
| `TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_ThenTheListenerStaysOpen` | later slice | Same row. |

### `memorystore/erase_aggregate_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `var _ gotoes.EraserStore = (*memorystore.Store)(nil)` | no row | As above. |
| `TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate` | missing | Memory store behaviour. No Rust test (there is no memory store yet) and no `MAPPING.md` row for the memory store's `EraseAggregateEvents`. |
| `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` / four cases | ported, as far as the shared rule | `given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement`, whose comment names this test: the same table, checked on `validate_erase_scope`. The "nothing is deleted from the memory store" half has no row. |
| `TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | missing | As the first: no test, no row. |
| `TestEraseAggregateEventsReturnsZeroWhenNothingMatches` | missing | As the first. |

### `memorystore/erase_expired_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` | ported, as far as the shared rule | `given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable`: ten minutes ago, four minutes ago, an hour from now, against `erasable_before(now)`. The event with no expiry, `erased == 1` and `StoredIDs` are the memory store's and have no row. |
| `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | missing | No test, and no row for the memory store's time-based erasure. |
| `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder` | missing | As above. |

## Rust tests with no Go test behind them

All but the first group are supported by the Go source through the reference file.

1. Not supported by any Go test or Go source: the ends of the years `OffsetDateTime` holds. `given_the_earliest_time_plus_the_margin_then_the_result_is_the_earliest_time`, `given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time` and `given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time` assert that `erasable_before` returns the earliest or latest time held where Go's `time.Time` returns the true instant. This is a Rust-only rule, written down in the `MAPPING.md` row for `store.ErasableBefore` (status "proposed"); it is the founder's to approve with that row. `given_the_latest_time_then_the_result_is_the_margin_before_it` is plain subtraction and agrees with Go (golden case 9999-12-31T23:59:59.999999999Z).
2. `given_several_parameters_empty_then_the_first_in_gos_order_is_named`, `given_each_refusal_then_its_text_is_gos`, `given_each_erase_scope_go_was_given_...`: from `internal/store/erase.go` (the order of its list and its text), and the sixteen combinations in the reference file.
3. `given_a_batch_size_of_one_then_it_is_accepted`, `given_the_runs_batch_size_then_the_statement_limits_to_one_thousand_at_the_watermark`: from `batchSize < 1` in `erase_expired.go`, `erasureBatchSize` and `docs/design/event-storage.md` line 123 ("in batches of 1,000"), which I read.
4. `given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`: `Store.erasureOverdue` has no Go test of its text; the reference file records it from the Go method.
5. `given_each_erase_expired_call_go_was_given_...` pairs each of the 22 recorded calls with each of the 13 clock readings. Go reads the clock itself, so the generator records the first argument as `time:now-margin` after checking it lies between `store.ErasableBefore` of the times before and after the call and is in UTC; the Rust test puts Go's `ErasableBefore` result for each reading in its place. The substitution is sound: both sides of it are Go's.
6. `given_each_channel_go_was_given_...` with channels a store cannot have (a NUL, a quote): lib/pq's `QuoteIdentifier`, recorded by the generator from lib/pq itself.
7. `given_a_statement_when_written_in_the_generators_form_...` tests the test helper `sent`, not library code.

## Observations

1. Nothing ported is weakened. Where Go asserts "an error", Rust asserts the named error and its text; where Go asserts `ErrorContains`, Rust asserts the same substring and the whole text through the reference file.
2. The `LIMIT` parameter is `i64` where Go's is `int`; the reference file includes the largest and least `int` of a 64-bit build and they agree. Recorded in the row for `erasureBatchSize`.
3. `CLAUDE.md` asks that a ported test name its Go test. `given_each_expiry_and_run_time_go_was_given_...` and `given_a_clock_in_another_zone_then_the_result_is_in_utc` carry the database-free part of `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_...` (same instant whatever the offset) without naming it. The Go test itself stays with phase E slice 7, so this is a note for that slice, not a finding against this one.
4. Go's non-UTC test uses +09:00 and "ten minutes ago"; the reference file's nearest case is an expiry at +05:30 with a run "ten minutes after expiry". The offset does not decide the result; no finding.
