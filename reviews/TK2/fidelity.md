Commit: f068323d69ac1347a3752cfd86d7aa7471e60099
Verdict: pass

# Fidelity review, slice TK2

Base b761659 (origin/main). Go reference /home/user/gotoes at d9c89c7:
`internal/testutil/eventstore_test.go` and `example_migration_test.go`.

Rust suite: `gotoes_testkit::assert_all_stores`
(`crates/gotoes-testkit/src/contract/all_stores.rs`), run on the memory
store (`crates/gotoes-memorystore/tests/contracts.rs`,
`given_the_tests_of_every_store_then_the_store_keeps_them`), on the client
over a server over a memory store (`crates/gotoes-client/tests/contracts/suites.rs`,
`given_the_tests_of_every_store_then_the_client_keeps_them`), and on the
kit's own memory store on a current-thread runtime
(`crates/gotoes-testkit/tests/memory_store.rs`). These are Go's
`RunWithAllStores` memory and memory-client-server stores; PostgreSQL is
slice E9's. All three runs pass at f068323 (targeted runs, with a timeout).

## Go tests and their status

| Go test | Status | Rust | Notes |
|---|---|---|---|
| TestAddEvent | ported | `all_stores::two_appends` | Same IDs, namespace, aggregate IDs and data; asserts second > first. Go's `seq > 0` holds by `Seq`'s type. |
| TestIdempotency | ported | `all_stores::identical_retry` | Accepts success with the first sequence, or `EventAlreadyExists` whose `seq` and `existing_seq()` equal the first, as Go accepts either. Go's extra `seq2 == seq1` alongside the typed error has no Rust form: a `Result` carries no sequence with its error (MAPPING.md row for this file). |
| TestQueryEvents | ported | `all_stores::namespace_query` | Five events, namespace query; asserts the exact ID list in order (covers Go's `Len 5` and per-index ID check) and each namespace. |
| TestQueryWithFilters | ported | `all_stores::aggregate_type_query` | Three orders and three customers interleaved; aggregate-type filter; asserts length 3 and each type is `order`. |
| TestWaitForSequence | ported | `all_stores::waits` | Wait for the appended sequence returns (within 2 s; Go has no deadline); wait for seq+1000 does not succeed within 100 ms, either by error or by deadline, as Go's `require.Error` under a 100 ms context. |
| TestStreaming | ported (stronger) | `all_stores::streamed` | Live query from the beginning on `streaming-test` opened first; a spawned writer appends three events 50 ms after and 10 ms apart, as Go's goroutine; reading ends at three, error, end or 2 s; a refused append fails with its cause first, as Go. Go requires at least one event; the port requires all three, in order of the appended sequences, and also fails on a stream error. |
| TestExample_NewStyle | ported | `all_stores::example` | Same aggregate, namespace, schema type and JSON, no ID; asserts the append succeeds (`Seq` is at least 1). |
| TestExample_OldStyle | not applicable | - | MAPPING.md row (Area B, slice B5, eventstore_test.go row): typed payload on the memory store alone, not under `RunWithAllStores`. |
| TestExample_Specific | not applicable | - | Same MAPPING.md row: empty bodies, checks nothing. |

No table-driven cases in these files.

## Earlier port in gotoes-client (b761659 `tests/contracts/all_stores.rs`)

Each of its seven tests ran the case on the memory store and the client.
Every assertion it made is in the kit suite with the same inputs, and the
suite runs on both stores, so nothing is lost:

- two_appends, identical_retry, namespace_query, aggregate_type_query,
  waits, example: assertions identical (messages added only).
- streamed: the earlier port appended before reading and panicked on a
  missing item, error or end; the new form ports Go's concurrent writer
  and still fails on each of those (an end or deadline with fewer than
  three events fails `assert_eq!(read, appended)`; an error fails with its
  text). Not weakened.
- historical reads: each item still within 2 s, failing on deadline
  (`next_within` panics where `.expect` did).

## Rust tests with no Go counterpart

- `next_within` and its unit tests (`crates/gotoes-testkit/src/next_within/tests.rs`):
  a kit helper with no Go form, approved in MAPPING.md (Area T, TK2 rows).
  Its replacements of local copies in gotoes, gotoes-client,
  gotoes-server, gotoes-postgres and the kit keep each read's deadline and
  failure; reads that must not fail on silence were renamed
  `next_if_within` and kept. Readers in `gotoes` that had no deadline gain
  one. No Go behaviour asserted is changed.
- The fault tests in `crates/gotoes-testkit/src/contract/fault_tests.rs`
  (and the new `Fault` variants `RefuseUnnamed`, `WaitReturns`,
  `WaitReturnsUpTo`) test the suite itself, not store behaviour; they
  assert nothing about stores beyond the Go tests above.

## Minor (does not affect the verdict)

- `crates/gotoes-testkit/tests/memory_store.rs` says of the suite "no case
  runs a writer beside its reader", which is false since TestStreaming now
  spawns one; the suite's own doc says it runs on either runtime flavour
  because the writer runs while the reader awaits. The comment should be
  corrected.
