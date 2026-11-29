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
| `PROTOCOL.md` of `gotoesdev/gotoes-meta`, sections 2, 6 and 7 (a proposal, not Go code): the query request, the `query` parameter, the response lines, the stream numbers | `gotoes-protocol` (slice W2) | gotoes-meta `2cb2da4896c14cccef84c498187bd1bf3776fce7`; Go's filter and option meaning from `9bdd029` |
