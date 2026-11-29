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
