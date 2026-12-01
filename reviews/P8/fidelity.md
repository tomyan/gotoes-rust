Commit: 6fce5f46db6149095ac8a4e698472af3ce2b3694
Verdict: pass

Slice P8: the SQL text of erasure, and the notification an append sends (`crates/gotoes-postgres`, modules `bound_statement`, `erasure`, `notification`).
Base commit: 57425ef61da747d931b653d44cd0ca99e102169a (slice P1's reviewed head). Slice commits on this branch: b3351d1, ad80eb6, 6cea1e8, 498db13 and 6fce5f4. Go reference: `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514, the commit `golden/SOURCE` records; it is on Go `main`.
This report replaces the one written at f4ef155 on the shared branch. It was made afresh from the Go test files at 9bdd029 and the Rust tests at 6fce5f4.

## Summary

No Go test is missing and none is weakened. Every Go assertion that needs no database has a Rust test with Go's inputs and the same or a stricter comparison. Every Go test, or half of one, that needs a database, a store or a connection is named by a row of `MAPPING.md`, section "Erasure SQL and notifications (slice P8)", with the slice that owes it.

Changes since the review at f4ef155 (commit 6fce5f4 on this branch; 617ab6e on the shared branch):

- The slice's files (`src/bound_statement*`, `src/erasure*`, `src/notification*`, `golden/postgres_erasure.json`, the generator) and the P8 section of `MAPPING.md` do not differ between 617ab6e and 6fce5f4 (`git diff --stat 617ab6e 6fce5f4 -- <those paths>` is empty): the copy onto `main` is faithful.
- 6fce5f4 changes no library code. It adds reference cases (table names with `;`, `.`, `-`, characters above U+FFFF, of 64 and 300 bytes; scope parameters and channels with U+1680, U+00AD and characters above U+FFFF; the ends of the watermark crossed with the ends of the batch size) and one test, `given_a_clock_whose_offset_has_seconds_then_the_result_is_the_exact_instant`.
- No test was removed and no assertion loosened. The only expected values changed are the pinned case counts, each raised to the count of the regenerated file: `erase_expired` 30 to 57, `erasure_overdue` 33 to 40, `erase_aggregate` 93 to 116 (refused still 15), `notify` 49 to 56, `listen` 54 to 67, tables in the channel test 12 to 19. `erasable_before` (13) and `expiry` (44) are unchanged.

## Checks made

- The checkout is at 6fce5f4 with a clean working tree. The Go checkout was not changed.
- Reference file: I extracted Go 9bdd029 with `git archive` into a scratch directory, placed the generator of 6fce5f4 as `postgresstore/zz_gen_test.go` and ran it as its header says, with `DATABASE_URL` unset (`go test ./postgresstore -count=1 -run '^TestZZGenerateP8ErasureGolden$'`, Go 1.24.7, passed). The output is byte for byte `golden/postgres_erasure.json` of 6fce5f4 (`cmp` silent, 7,987 lines).
- `cargo test -p gotoes-postgres --offline` with a separate target directory, under a timeout: 75 passed in the library and 42 in `tests/names_and_schema`, 0 failed, 0 ignored. 35 of the 75 are in this slice's modules (`bound_statement` 1, `erasure` 24, `notification` 10); the 34 of f4ef155 and the one test added by 6fce5f4.
- Each table test pins the number of cases it reads, and the numbers are those of the regenerated file, so a shortened reference file fails.
- I listed every `func Test`, `t.Run` and table case of the Go test files below at 9bdd029, and searched every Go `_test.go` file for the names of the slice's Go items (`ErasableBefore`, `ValidateEraseScope`, `EraseExpired`, `EraseAggregate`, `notifyCommitted`, `notificationChannel`, `erasureOverdue`, `erasureBatchSize`, `pg_notify`).

## Go tests and their status

"Later slice" means not applicable to P8 by the `MAPPING.md` row named.

### `postgresstore/erase_aggregate_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)` | later slice | Row "`gotoes.EraserStore`": phase E slice 7 and phase A slice 7. |
| `TestPostgresEraseAggregateEventsDeletesAllSchemasForExactlyOneAggregate` | later slice | Row "`Store.EraseExpiredEvents`, `eraseExpiredRun`, ..., `Store.EraseAggregateEvents`, ...": phase E slice 7. Every assertion counts rows in a database. The statement's text (four equalities, no schema condition) is compared byte for byte by `given_each_erase_aggregate_call_go_was_given_then_the_statement_or_refusal_is_gos`. |
| `TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` / empty owner | ported | `given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement`, with Go's inputs (`family-a`, `dino`, `child_log`, `child-1`, one empty). Go asserts only an error; Rust asserts the named error, from `validate_erase_scope` and from `erase_aggregate_statement`. "Nothing deleted" is "no statement" here; the count of rows is with the row above. |
| / empty namespace | ported | same test |
| / empty aggregate type | ported | same test |
| / empty aggregate ID | ported | same test |
| `TestPostgresEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | later slice | Same row, phase E slice 7. |
| `TestPostgresEraseAggregateEventsReturnsZeroWhenNothingMatches` | later slice | Same row. |
| `TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_ThenTheErasedEventsAreNotDeliveredFromTheBuffer` | later slice | Same row ("the removal from the buffer"). |

### `postgresstore/erasure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestEraseExpiredEvents` / erases only expired events below watermark | later slice | Row "`Store.EraseExpiredEvents`, ...": phase E slice 7. Reads rows of a database. The conditions (`erasure_expires_at IS NOT NULL`, `< $1`, `seq <= $2`) are compared as text by `given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos`. |
| / respects batch size | later slice | Same row. `LIMIT $3` and the batch size as the third argument are in the same reference test. |
| / returns zero when no expired events | later slice | Same row. |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` | later slice | Same row; it appends, queries and deletes. The rule it rests on is checked by `given_a_clock_in_another_zone_then_the_result_is_in_utc` (names this test, uses its nine-hour offset) and by `given_each_expiry_and_run_time_go_was_given_then_the_event_is_erasable_exactly_when_go_says`. |

### `postgresstore/erasure_run_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestErasureRun_GivenExpiredEventsBelowAndAboveThePersistedWatermark_ThenOnlyThoseBelowAreDeleted` | later slice | Row "`Store.EraseExpiredEvents`, `eraseExpiredRun`, ...": phase E slice 7. |
| `TestErasureRun_GivenMoreExpiredEventsThanABatch_ThenItErasesBatchesUntilOneIsShort` | later slice | Same row ("the loop until a batch is short"). |
| `TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_ThenItIsDroppedFromTheBuffer` | later slice | Same row ("the removal from the buffer"). |
| `TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt` / 0 | ported | `given_a_batch_size_below_one_then_it_is_refused_naming_it`: the same sizes, the substring of Go's `ErrorContains` checked with `contains`, and the error value by equality. The whole text is compared in the reference test (sizes 0, -1, -1000 and the least `int`, now also crossed with the ends of the watermark). `require.Zero(erased)` is "no statement" here. |
| / -1 | ported | same test |

### `postgresstore/notification_channel_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `awaitListenOn` (helper: `LISTEN` and `pq.QuoteIdentifier(channel)`) | ported | `given_the_default_channel_then_the_listen_statement_quotes_it`, and `given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` (67 channels through lib/pq's own function). |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported (the statement); later slice (the sending) | `given_a_store_on_its_own_table_when_one_event_is_appended_then_the_tables_channel_is_notified_with_its_sequence`: channel the table name, payload the sequence in decimal, by equality. That the append sends it after commit and a listener receives it: row "`Store.notifyCommitted` running the statement", slice E2, which names this test. |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | ported (the statement); later slice (the sending) | The same Rust test, whose comment names both Go tests; both Go paths send through `notifyCommitted`. The same row names this test. |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | ported (the statement); later slice (the sending) | `given_ten_events_are_appended_then_one_notification_carries_the_highest_sequence`: ten sequences, one statement, payload the highest (Go: exactly `[fmt.Sprint(slices.Max(seqs))]`). The reference test adds unsorted, repeated, negative, extreme and long batches. The sending, once, before the next append's: the same row, which names this test. |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | later slice | Row "`Store.AddEventBatch` delivering to a live stream": phase E slices 2 and 5, which names this test. |

### `postgresstore/notify_failure_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt` | later slice | Row "`Store.notifyCommitted` running the statement": slice E2 "owes the three tests of `postgresstore/notify_failure_test.go`". Its `channel=events` for table `events` is `given_the_default_table_then_its_channel_is_events`. |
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
| `TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate` | later slice | Row "the memory store's `EraseAggregateEvents`, `eraseExpired` and `erasable`": phase A slice 7, which names this test. |
| `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` / empty owner, empty namespace, empty aggregate type, empty aggregate ID | ported | `given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement`, whose comment names this test: the same four cases on `validate_erase_scope`, with the named error where Go asserts any error. The "nothing deleted" half is with the memory store by the same row, which says so. |
| `TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | later slice | Same row, named in it. |
| `TestEraseAggregateEventsReturnsZeroWhenNothingMatches` | later slice | Same row, named in it. |

### `memorystore/erase_expired_test.go`

| Go test or case | Status | Rust test, or reason |
|---|---|---|
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` | ported | `given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable`: ten minutes ago, four minutes ago and an hour from now against `erasable_before(now)`. The count, the stored IDs and the event with no expiry are with the memory store by the row above, which says so. |
| `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | later slice | Same row, named in it. |
| `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder` | later slice | Same row, named in it. |

### Other Go tests that run these statements

These test the loop, health and logging built on the statements, not the statements; they were not listed in earlier reports. Each falls under a row that defers that code; none asserts SQL text or an argument rule.

| Go test file | Status | Reason |
|---|---|---|
| `postgresstore/erasure_overdue_test.go` (4 tests: Error-level logging of failed runs by how overdue the oldest row is) | later slice | Row "the statement of `Store.erasureOverdue`" ("that subtraction is ported with the code that runs the statement") and row "`Store.EraseExpiredEvents`, `eraseExpiredRun`, ...", phase E slice 7. The statement itself is compared by `given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`. |
| `postgresstore/erasure_run_failure_test.go`, `erasure_loop_sweep_test.go`, `buffer_erase_test.go`, `erased_below_persisted_test.go` | later slice | Row "`Store.EraseExpiredEvents`, `eraseExpiredRun`, ..." and row "`store.RunExpiredErasure`", phase E slice 7. |
| `postgresstore/health_erasure_test.go` | later slice | Health reasons, row "`describeFirstFailure`, ..., `describeErasureOverdue`" (slice E6), and the E7 row above. |
| `memorystore/erase_expired_sweep_test.go` | later slice | Row "the memory store's `EraseAggregateEvents`, `eraseExpired` and `erasable`", phase A slice 7, and row "`store.RunExpiredErasure`". |

## Rust tests with no Go test behind them

Only the first group is not supported by a Go test or the Go source. It does not affect the verdict: it is recorded in `MAPPING.md` (row "`store.ErasableBefore`", status "proposed") and is the founder's to approve with that row.

1. The ends of the years `OffsetDateTime` holds: `given_the_earliest_time_plus_the_margin_then_the_result_is_the_earliest_time`, `given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time` and `given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time` assert clamping to the earliest or latest time held, where Go's `time.Time` returns the true instant. `given_the_latest_time_then_the_result_is_the_margin_before_it`, `given_a_time_whose_utc_form_is_past_the_latest_by_less_than_the_margin_then_the_result_is_exact` and `given_a_time_near_the_earliest_at_an_offset_west_of_utc_then_the_result_is_exact` are plain subtraction and agree with Go.
2. New in 6fce5f4: `given_a_clock_whose_offset_has_seconds_then_the_result_is_the_exact_instant` (offset +00:00:30, result the instant less five minutes, in UTC). Supported by the Go source: `ErasableBefore` is `now.UTC().Add(-ExpiredErasureMargin)` (`internal/store/erase_expired.go`).
3. `given_the_refusals_then_each_is_an_error` and `given_a_format_width_or_precision_then_the_refusal_texts_are_unchanged`: Rust constructs; Go's errors are `error` values with one text.
4. `given_several_parameters_empty_then_the_first_in_gos_order_is_named`, `given_each_refusal_then_its_text_is_gos`, `given_each_erase_scope_go_was_given_then_it_is_accepted_or_refused_with_gos_text`: from `internal/store/erase.go` and the reference file.
5. `given_a_batch_size_of_one_then_it_is_accepted`, `given_the_runs_batch_size_then_the_statement_limits_to_one_thousand_at_the_watermark`: from `batchSize < 1` in `erase_expired.go` and `erasureBatchSize`.
6. `given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`: `Store.erasureOverdue` has no Go test of its text; the reference file records it from the Go method.
7. `given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos` pairs each of the 57 recorded calls with each of the 13 clock readings, putting Go's `ErasableBefore` result in place of the recorded `time:now-margin`. Both sides are Go's.
8. `given_a_table_name_with_capitals_then_the_channel_and_the_notification_keep_them`, `given_an_empty_table_name_then_the_notification_is_still_built`, and the reference cases on table names the Go constructor refuses (now including `ev;ents`, `public.events`, `a.b.c`, `ev-ents`, a name with a character above U+FFFF, and names of 64 and 300 bytes): the generator sets the name on a built store to record that Go writes it as given. Supported by the Go source.
9. `given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends` with channels no store can have: lib/pq's `QuoteIdentifier`, recorded from lib/pq itself.
10. `given_a_statement_when_written_in_the_generators_form_then_each_parameter_has_its_go_type_and_value` tests the test helper `sent`, not library code.

## Observations

1. Where Go asserts "an error", Rust asserts the named error and its text; where Go asserts `ErrorContains`, Rust asserts the same substring and, through the reference file, the whole text.
2. The `MAPPING.md` section's first paragraph lists the odd table names as "`Quotes`, `two words`, the empty name, names with white space, a quote or a NUL". The reference file now also has names with `;`, `.`, `-`, a character above U+FFFF and of 64 and 300 bytes. The paragraph is true as far as it goes; it could be widened when the row is next touched. This does not affect the verdict.
3. 6fce5f4's message says no fourth review round was run on its cases; this report covers its tests for fidelity only.
