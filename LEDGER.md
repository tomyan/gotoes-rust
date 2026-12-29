# Ledger

Go changes merged to `gotoesdev/gotoes` `main` after a package was ported here. A package is in step with Go when it has no open entry.

| Go commit | Go package | Change | Rust needs it | Slice | Done |
|---|---|---|---|---|---|
| `d9c89c7` | `postgresstore` | A live `FromNow`, `LatestN` or `FromLatestSchemaType` stream fixes a bound when it opens: the shared reader's watermark; before a not-ready reader's startup, the persisted watermark of its endpoint through the one-second cache (a query, which can fail the open) while the endpoint is up, and 0 while it is down (`live_start.go`; `from_now.go` and the reconnect's tip removed). `LatestN` is resolved with `ToSequence` lowered to the bound. A live `FromLatestSchemaType` stream resolves its boundaries at its first `Next`, so their errors come from `Next`, not `QueryEvents`. The tests that go with it (`live_start_rule_test.go`, `live_start_not_ready_test.go`, `unreachable_recovery_test.go`, `from_now_reader_test.go`) are owed with it. | Yes. Slice E5 ports the ready reader's bound (`fixOpenBound` on a ready reader, `startLive`) and `live_start_rule_test.go`; the not-ready reader's bound and the other three test files are slice E8's, with the failure fixtures. | E5, E8 | in part (E5) |
| `d9c89c7` | `postgresstore` | `cachedPersistedWatermark` replaces two copies of the cached read in `watermark_checkpoint.go` and `shared_reader_buffer.go`. No behaviour change; every reference table regenerates unchanged at `d9c89c7`. | No: the parts ported (P4, P7) are unchanged; `observePersistedWatermark` (E4) is ported with the change; `reportCheckpointLag`, which slice E5 left to slice E6 with `Health`, reads `cachedPersistedWatermark`. | E4, E6 | |
| `d9c89c7` | `internal/testutil` | `RunStartPositionContract` gains two live cases (`LatestN` and `FromLatestSchemaType` with appends before the first `Next`); `AwaitReaderCaughtUp` (`reader_position.go`), also called in the existing live `LatestN` case and in `runLatestNOrderingCases` (`stream_ordering_live_cases.go`). | Yes: not yet ported. | A8 | |
| `8fb72a1` (`dba19de`) | `memorystore`, `postgresstore`, `internal/testutil` | `FromLatestSchemaType` resolves one boundary for the filter list, the latest event of the type at or below `ToSequence` that a filter accepts with its schema types left out (PostgreSQL: one query a filter, the highest taken), and the boundary event is delivered only if the filters accept it; `RunFromLatestSchemaTypeContract` gains the filter-list, delivery and resolution cases and changes two. The same change as the Rust port's founder decisions 103 and 106, which the founder directed Rust to make without waiting for Go. | Yes. | LB1 | |

Ported from, by package:

| Go package | Rust crate | Go commit ported from |
|---|---|---|
| `internal/event` (event model JSON) | `gotoes` | `9bdd029` |
| `internal/store` filter matching, `internal/filtercontract` | `gotoes` | `9bdd029` |
| `internal/store` query options | `gotoes` | `9bdd029` |
| `internal/store` sequence reference markers (`seq_ref_markers.go`, `seq_ref_find.go`, `seq_ref_patch.go`) | `gotoes` | `9bdd029` |
| `internal/health`, root `health.go` | `gotoes` | `9bdd029` |
| `internal/store` reserved keys (`reserved_key.go`) | `gotoes` | `9bdd029` |
| `authorise` read-filter rules (`filters.go`) | `gotoes-authorise` | `9bdd029` |
| `internal/store` idempotency classification and JSON equality (`idempotency.go`) | `gotoes` | `9bdd029` |
| `sse`: frames, `Last-Event-ID` resume, observation values, configuration defaults and checks (not the handler or the writer) | `gotoes-server` | `9bdd029` |
| `postgresstore` append statement text (`append_statement_sql.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` filter conditions (`query_builder.go`), reader error classes (`reader_error_class.go`), `isUnreachable` and `serverNotAcceptingConnections` (`endpoint_reachability.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` table names and schema text (`table_name.go`, `schema.go`, `notification_channel.go`: the channel name and the identifier limit) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` erasure statements and the append notification (`erase_expired.go`, `erase_aggregate.go`, `notification_channel.go`, `erasureBatchSize`); `internal/store` erase scope and erasure margin (`erase.go`, `erase_expired.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` reader errors and back-off: `ReaderError`, `ReaderStep`, the default handler's log record (`reader_error.go`), `readerProblem.record` (`shared_reader_failure.go`), `problemEscalated` and `erasureOverdueAlerting` (`health_evaluate.go`), `erasureOverdueAlert` (`shared_reader_erasure.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` schema check without its queries being run (`schema_check.go`), the table definition (`schema.go`), the retired column names (`retired_columns.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` buffer (`buffer.go`, `buffer_stats.go`, `DefaultBufferBytes`, and the parts of `shared_reader_buffer.go` and `buffer_erase.go` that use no database) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` gap marker and checkpoint records (`gap_fill.go`, `watermark_checkpoint.go`, the reading of a stored checkpoint in `persisted_watermark.go`, the checkpoint errors of `reader_error_class.go`, `isInternalRow` in `query_match.go`), `internal/system` payload types, `lib/pq` `QuoteLiteral` | `gotoes-postgres` | `9bdd029` |
| `postgresstore` the one table definition (`schema.go`, `retired_columns.go`) read by the schema check, and one `%q` (`strconv.Quote`, `strconv.QuoteRune`, `strconv.IsPrint`) for the whole crate: slice R1, which ports nothing new | `gotoes-postgres` | `9bdd029` |
| `postgresstore` schema apply and the start-up check's queries: `ApplySchema` without its timestamp and origin migrations (`apply_schema.go`; `timestamp_migration.go` and `origin_migration.go` are left out, `PLAN.md` section 2), `dropRetiredColumns` (`retired_columns.go`), `checkSchema`, `readTableCatalogue`, `readColumns`, `readIndexes` and `readNamed` (`schema_check.go`); `schema.sql`, copied to `golden/postgres_schema.sql` for its test: slice E1 | `gotoes-postgres` | `d9c89c7` |
| `PROTOCOL.md` of `gotoesdev/gotoes-meta` (agreed for version 1, not Go code), sections 2, 4, 5, 8, 9, 10 and 11: the wire types for events, appends and errors (slice W1); the reasons of `internal/store/idempotency.go` | `gotoes-protocol` | gotoes-meta `095fe02`; Go `d9c89c7` |
| `postgresstore` the one-statement append over a client, with no public item (slice E2a): `appendBatch`, `existingEventContent`, `duplicateEventError` (`append.go`); `appendBatchStatement`, `runAppendStatement`, `queryAppendStatement`, `prepareBatch`, `prepareBatchEvent`, `inBatchDuplicateError`, `readAppendResult`, `statementFailure` (`append_statement.go`); `maxSequenceAttempts`, `sequenceTaken`, `primaryKeyName`, `identitySequenceName` (`sequence_taken.go`); `notifyCommitted` but for its log (`notification_channel.go`); `isUniqueConstraintViolation` but for its text match (`store.go`); lib/pq v1.10.9 `FormatTimestamp` | `gotoes-postgres` | `d9c89c7` |
