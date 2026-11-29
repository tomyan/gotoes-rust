# Ledger

Go changes merged to `gotoesdev/gotoes` `main` after a package was ported here. A package is in step with Go when it has no open entry.

| Go commit | Go package | Change | Rust needs it | Slice | Done |
|---|---|---|---|---|---|

Ported from, by package:

| Go package | Rust crate | Go commit ported from |
|---|---|---|
| `internal/event` (event model JSON) | `gotoes` | `9bdd029` |
| `internal/store` filter matching, `internal/filtercontract` | `gotoes` | `9bdd029` |
| `internal/store` query options | `gotoes` | `9bdd029` |
| `postgresstore` append statement text (`append_statement_sql.go`) | `gotoes-postgres` | `9bdd029` |
| `sse`: frames, `Last-Event-ID` resume, observation values, configuration defaults and checks (not the handler or the writer) | `gotoes-server` | `9bdd029` |
| `postgresstore` filter conditions (`query_builder.go`), reader error classes (`reader_error_class.go`), `isUnreachable` and `serverNotAcceptingConnections` (`endpoint_reachability.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` erasure statements and the append notification (`erase_expired.go`, `erase_aggregate.go`, `notification_channel.go`, `erasureBatchSize`); `internal/store` erase scope and erasure margin (`erase.go`, `erase_expired.go`) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` table names and schema text (`table_name.go`, `schema.go`, `notification_channel.go`: the channel name and the identifier limit) | `gotoes-postgres` | `9bdd029` |
| `postgresstore` reader errors and back-off: `ReaderError`, `ReaderStep`, the default handler's log record (`reader_error.go`), `readerProblem.record` (`shared_reader_failure.go`), `problemEscalated` and `erasureOverdueAlerting` (`health_evaluate.go`), `erasureOverdueAlert` (`shared_reader_erasure.go`) | `gotoes-postgres` | `9bdd029` |
| `PROTOCOL.md` of `gotoesdev/gotoes-meta` (a proposal, not Go code), sections 2, 4, 5, 8, 9, 10 and 11: the wire types for events, appends and errors (slice W1); the reasons of `internal/store/idempotency.go` | `gotoes-protocol` | gotoes-meta `2cb2da4`; Go `9bdd029` |
