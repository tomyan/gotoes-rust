Commit: 4fe8bdaae471d8a0d7be6de3d7dbd3dd86519753
Verdict: pass

# Fidelity review, slice TK2 (confirm at 4fe8bda)

## Confirm at 4fe8bda

Reviewed 4fe8bda (branch slice-TK2). Since the last pass at 54af124 the
branch has docs commits and a merge of origin/main 2022bb6 (PLAN.md
decision 75 and a TIDY.md line). `git diff 54af124 4fe8bda --stat` lists
only PLAN.md, TIDY.md and files under reviews/;
`git diff --quiet 54af124 4fe8bda -- . ':!PLAN.md' ':!TIDY.md' ':!reviews'`
exits 0, so nothing under crates/, Cargo.toml, Cargo.lock or MAPPING.md
differs from 54af124. The table and findings below, made at 54af124,
hold unchanged at 4fe8bda.

Runs at 4fe8bda (targeted, each under `timeout 300`):

- `cargo test -p gotoes-testkit --test memory_store`: 12 passed.
- `cargo test -p gotoes-memorystore --test contracts given_the_tests_of_every_store`: 1 passed.
- `cargo test -p gotoes-client --test contracts given_the_tests_of_every_store`: 1 passed.

## Earlier review at 54af124

Confirms the first review at f068323 (pass, one note). Reviewed 54af124
(branch slice-TK2): the test commits 83e8928, 3252eb0, the docs commits
c94f04a and 2acd03e, and the merge of origin/main dcdd5a5 (slice E8's
work, not this slice's). Go reference /home/user/gotoes at d9c89c7:
`internal/testutil/eventstore_test.go` and `example_migration_test.go`.

## What changed since f068323 in the slice's crates

- `crates/gotoes-testkit/src/contract/all_stores.rs`, the suite that ports
  Go's `RunWithAllStores` tests, is unchanged. The runners
  (`crates/gotoes-memorystore/tests/contracts.rs`,
  `crates/gotoes-client/tests/contracts/suites.rs`,
  `crates/gotoes-testkit/tests/memory_store.rs`) still call
  `gotoes_testkit::assert_all_stores` on the memory store, the client over
  a server over a memory store, and the memory store on a current-thread
  runtime.
- New fault cases in `fault_tests.rs` (with `Fault` variants
  `RetryAsSuccess`, `RetryAsLaterSuccess`, `DetailOtherSeq`,
  `NamespaceReplaced`, `AggregateTypeReplaced`, `ErrorAtEnd`) check that
  the suite refuses stores that break Go's assertions (a retry answered
  with another sequence, a duplicate's detail naming another sequence, the
  wrong namespace or aggregate type, a duplicate, a missing third event, an
  error at a stream's end, events out of order) and keeps stores that Go
  accepts (a retry answered as success with the first sequence, a wait
  for seq+1000 returning). These test the suite; they make it stricter
  against faulty stores and loosen nothing.
- Four new unit tests of `next_within` (`next_within/tests.rs`): the
  deadline counts from the await, an item past half the deadline is
  read, a sub-second deadline is kept whole, a missing item panics at the
  deadline. A kit helper approved in MAPPING.md (Area T, TK2 rows); no Go
  counterpart is claimed.
- `crates/gotoes-client/tests/client/query.rs` and
  `crates/gotoes-memorystore/src/traits/tests.rs`: one local
  `tokio::time::timeout(..).expect(..)` each replaced by `next_within`
  with the same deadline; both still fail when nothing comes in time. Not
  weakened.
- The MAPPING.md diff is E8's rows only; the TK2 and B5 rows this review
  relies on are unchanged.

## Go tests and their status

| Go test | Status | Rust | Notes |
|---|---|---|---|
| TestAddEvent | ported | `all_stores::two_appends` | Unchanged since f068323. Same inputs; second > first. |
| TestIdempotency | ported | `all_stores::identical_retry` | Unchanged. Success with the first sequence or `EventAlreadyExists` naming the first; now also proven to refuse a later sequence and a detail naming another sequence. Go's `seq2 == seq1` beside the error has no Rust form (MAPPING.md row). |
| TestQueryEvents | ported | `all_stores::namespace_query` | Unchanged. Exact ID list in order and each namespace. |
| TestQueryWithFilters | ported | `all_stores::aggregate_type_query` | Unchanged. Length 3, each type `order`. |
| TestWaitForSequence | ported | `all_stores::waits` | Unchanged. |
| TestStreaming | ported (stronger) | `all_stores::streamed` | Unchanged. Concurrent writer as Go's goroutine; requires all three in order where Go requires at least one. |
| TestExample_NewStyle | ported | `all_stores::example` | Unchanged. |
| TestExample_OldStyle | not applicable | - | MAPPING.md row (Area B, slice B5): memory store alone, not under `RunWithAllStores`. |
| TestExample_Specific | not applicable | - | Same row: empty bodies. |

No table-driven cases in these files. Nothing missing or weakened.

## Rust tests with no Go counterpart

`next_within` and its tests, and the fault tests of the suite itself, as
above. None asserts store behaviour beyond the Go tests.

## The first review's note

Resolved. `crates/gotoes-testkit/tests/memory_store.rs` now reads "the
one case with a writer beside its reader (TestStreaming) spawns the
writer, which runs while the reader awaits", which is true of
`all_stores::streamed`.

## Runs at 54af124 (targeted, each under `timeout 300`)

- `cargo test -p gotoes-testkit --test memory_store`: 12 passed.
- `cargo test -p gotoes-memorystore --test contracts given_the_tests_of_every_store`: 1 passed.
- `cargo test -p gotoes-client --test contracts given_the_tests_of_every_store`: 1 passed.
- `cargo test -p gotoes-testkit --lib`: 188 passed (fault and `next_within` tests).
