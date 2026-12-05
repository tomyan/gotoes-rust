Commit: 4316c06b74a901399f04f0e06564cd59c05d9a17
Verdict: pass

# Fidelity review, slice E2b

Base 795ec5c. Go reference `/home/user/gotoes` at d9c89c7. First reviewed
at ffa127d (pass) and confirmed at 8d57895 (pass); this is the confirm at
the merge commit 4316c06 (origin/main 8fa936d, slice I7, merged into
8d57895's line). See "Changes since ffa127d" below. Run at the reviewed
commit (working tree clean):
`cargo nextest run -p gotoes-postgres -p gotoes`, 826 tests run, 826
passed, 0 skipped (the database tests ran against PostgreSQL 16).

Founder decision 2 (the cache keeps the 32 shapes used last, not the first
32) inverts two of Go's assertions in two tests. Each such test is judged
against the decided behaviour, as recorded in `MAPPING.md` (section "The
store, its connections and the statement cache (slice E2b)", row
`appendStatementCache, maxPreparedAppendShapes`).

## Go tests and their status

| Go test | Status | Rust test(s) | Notes |
|---|---|---|---|
| `TestAppendStatementCache_GivenAShapeSeenBefore_WhenAsked_ThenItIsNotPreparedAgain` (`append_statement_cache_test.go`) | ported | `database_tests::append_tests::statement_cache_tests::given_a_shape_seen_before_when_appended_again_then_it_is_not_prepared_again`; `statement_cache::tests::given_a_shape_used_before_when_used_again_then_it_is_held_once_and_nothing_is_evicted` | Go: no error, `ok` both times, one prepare. Rust: both appends succeed through the store on a pool of one connection; the connection holds exactly one statement for the table before and after, with the same name (a second prepare would add a second name), and since 8d57895 that statement's plan count (`generic_plans + custom_plans`) is 2, so both appends ran the prepared statement (Go's `ok == true` both times). The unit test checks the shape is held once and nothing is evicted. |
| `TestAppendStatementCache_GivenMaxShapesCached_WhenANewShapeIsAsked_ThenItIsNotPreparedAndTheCacheStaysAtTheBound` | ported (decision 2) | `statement_cache_tests::given_max_shapes_cached_when_a_new_shape_is_asked_then_the_oldest_is_deallocated_on_every_connection`; `statement_cache::tests::given_the_bound_reached_when_a_new_shape_is_used_then_the_least_recently_used_is_evicted` | Go's assertions under the decision: (1) the 33rd shape is not prepared becomes "is prepared and runs" (the statement is executed, result `quote-32`); (2) 32 prepares becomes 32 statements on the connection and the cache held at 32 (unit test `held.len() == 32`); (3) cache size at the bound: asserted in both; (4) "shape-0 stays prepared" becomes "shapes 1..32 stay, shape-0 is evicted and deallocated on every connection, and is prepared again when asked, evicting shape-1". Nothing Go checks is dropped; the eviction order and deallocation are asserted exactly. |
| `TestAppendStatementCache_GivenPreparingFails_WhenAsked_ThenTheErrorIsReturnedAndNothingIsCached` | ported | `statement_cache_tests::given_preparing_fails_when_asked_then_the_error_is_returned_and_nothing_is_cached`; `statement_cache_tests::given_preparing_fails_when_appended_then_the_error_is_gos_and_nothing_is_stored` | Go: error text contains `prepare append statement: connection refused`, `ok` false, size 0. Rust: the cache returns the driver error (SQLSTATE 42601 checked exactly); with a full cache the refused shape evicts nothing and the next new shape evicts `shape-0`, which shows the refused shape was not recorded (equivalent to size unchanged). Through the store, the full text is compared exactly, `append statement: prepare append statement: syntax error at or near "SELEC"`, which is Go's: `queryAppendStatement` returns the cache's error and `runAppendStatement` passes it to `statementFailure`, which wraps a non-23505 error as `append statement: %w` (`append_statement.go:47-49`, `:190`), with the driver error as `source()`, and no row is stored. Go's failure text comes from its fake preparer; the Rust failure is a real server refusal, and the `prepare append statement: ` prefix, which is what Go's assertion tests of the cache's code, is asserted exactly. Not weakened. |
| `TestAppendStatementCache_GivenTheCacheFillsWhileAShapeIsBeingPrepared_WhenPrepared_ThenTheShapeIsNotKeptAndRunsUnprepared` | ported (decision 2) | `statement_cache_tests::given_the_cache_fills_while_a_shape_is_prepared_when_prepared_then_it_is_kept_and_the_oldest_deallocated` | The fill happens inside the source's prepare, as Go's `fillingPreparer` does. Go's `ok == false` and `lookup` miss are inverted by the decision (the shape is kept as the most recently used); Rust asserts the statement runs (`quote-99`), `meanwhile-0` is evicted and deallocated, the connection holds 32 statements, the late shape is held, and the next new shape evicts `meanwhile-1` (so the late shape was kept). Go's size-at-bound assertion is kept (32 on the connection). |
| `TestAppendStatement_GivenMoreBatchShapesThanTheCacheHolds_WhenAppended_ThenEveryBatchAppendsAndTheCacheStaysAtTheBound` (`append_statement_shapes_test.go`) | ported | `statement_cache_tests::given_more_batch_shapes_than_the_cache_holds_when_appended_then_every_batch_appends_and_the_cache_stays_at_the_bound` | Same inputs: batch sizes 1..33 through the store. Each batch succeeds with `seqs.len() == size`; stored row count equals the sum. Go's `size() == 32` is asserted more strongly: the one connection holds exactly the statements for sizes 2..33 (parameter counts `1 + 10 * size`), the batch of one evicted. |
| `TestAppendRetry_GivenAPoolOfOneConnection_WhenASequenceIsTaken_ThenTheRetrySucceedsWithoutWaitingForASecondConnection` (`append_sequence_retry_test.go`) | ported | `database_tests::append_tests::store_tests::given_a_pool_of_one_connection_when_a_sequence_is_taken_then_the_retry_succeeds_without_waiting_for_a_second_connection` | Same set-up: next sequence read, one gap marker at it (Go's `takeSequences(..., 1)` is one `InsertGapMarker`), pool of one connection, store without a reader (Go: unstarted), 2 s bound. Asserts success and `seqs == [next + 1]`, as Go does, and also no notify failure. |

The other tests in `append_sequence_retry_test.go` belong to slice E2a and
are not in this slice's scope; none of their Rust ports was changed beyond
the helpers noted below.

## Tests changed by decision 46 (`BatchContext`)

`crates/gotoes/src/prepare/tests.rs`, `reference_tests.rs` and
`crates/gotoes/tests/public_api_payload.rs`: each call changes from
`prepare(position, params, owner, now, &mut SeqRefMarkers::new(source))` to
`prepare(position, params, &mut BatchContext::new(owner, now, source))` with
the same owner, time and marker source. No assertion is removed or
loosened, and no test that shared one `SeqRefMarkers` across calls lost
that sharing (each call made a fresh one before, and makes a fresh context
now). The new `context_tests.rs` test (one context for two events hands out
no marker twice) is supported by Go's `prepareBatch`
(`postgresstore/append_statement.go:94`), which makes one `SeqRefMarkers`
per batch.

## Other test changes checked

- `append/tests/parameter_tests.rs`: the expected values were computed from
  the events per parameter; they are now a literal list of all 23 values
  compared with `assert_eq!` on the whole vector. That is at least as
  strict (it still fixes the creation time, each column, the NULL expiry,
  the empty agent and both markers).
- `database_tests/append_tests.rs`, `order_tests.rs`, `duplicate_tests.rs`:
  the hand-built `PreparedEvent` stand-ins are replaced with events prepared
  by `PreparedEvent::prepare` from Go's payload types. `referenced_seq` now
  reads `event_seq.batch_index`, which matches Go's `EventSeqRef`
  (`internal/event/event.go:37`, `json:"batch_index"`); the old stand-in
  wrote a bare integer, which Go never does. Expected rows are unchanged.
- `reader_error_tests.rs`, `reader_failure/*`, `error_class/tests.rs`: the
  rename `ReaderErrorCause` to `ReaderFailureCause` (decision 44) and a
  local alias rename; no assertion changed.

## Rust tests with no Go test

Each is supported by a `MAPPING.md` row or Go source; none asserts
behaviour that contradicts Go outside an approved difference.

- `statement_cache::tests::given_the_bound_then_it_is_gos_32`: Go's
  `maxPreparedAppendShapes = 32`.
- `statement_cache::tests::given_the_bound_reached_when_the_oldest_shape_is_used_again_then_the_next_oldest_is_evicted`:
  the order of last use, decision 2 (cache row in `MAPPING.md`).
- `statement_cache::tests::given_one_text_with_other_types_then_it_is_another_shape`:
  Go keys by text only; the Rust key is text and parameter types, as the
  `MAPPING.md` cache row records ("the texts, with their parameter types").
  Every append statement declares every parameter `text`, so the two keys
  agree for every shape the store produces.
- `store_tests::given_a_source_that_gives_no_connection_then_a_batch_fails_and_an_empty_batch_succeeds`
  and `append/tests/text_tests.rs::given_no_connection_then_the_text_names_taking_one_and_the_source_is_the_sources_error`:
  `take a connection: <cause>` is this port's text, recorded in the
  `PostgresStore::append_batch` row and `TIDY.md` "2026-12-05, slice E2b",
  item 3 (for the founder). An empty batch taking no connection follows
  Go's `runAppendStatement`, which returns before it touches the pool.
- `text_tests.rs` case `(DriverStep::PrepareStatement, "append statement: prepare append statement")`:
  Go's `append_statement_cache.go:52` wrapped by `statementFailure`
  (`append_statement.go:190`).
- `statement_cache::tests::given_a_shape_in_the_middle_used_again_then_the_others_are_evicted_oldest_first`
  (added in 8d57895): the order of last use, decision 2.
- `store_tests::given_a_store_that_has_appended_when_its_sequence_is_renamed_then_the_next_append_uses_the_name_it_kept`
  (added in 8d57895): Go's `identitySequenceName`
  (`sequence_taken.go:84-102`) reads the name the first time and keeps it,
  so a renamed sequence is still named by its first name and the next
  append fails; the test asserts the error names it.
- `reader_failure/tests.rs::given_a_width_then_the_step_s_name_is_padded`:
  finding 63, recorded in the `ReaderStep` row.

## Changes since ffa127d

- f7aa6ce: `DriverStep::PrepareStatement` now writes
  `append statement: prepare append statement`, and the store-level
  prepare-failure test asserts Go's full text (above). Stronger and
  correct against Go.
- 8d57895: one assertion added to the `GivenAShapeSeenBefore` port (the
  prepared statement is the one run) and two tests added (listed under
  "Rust tests with no Go test"). No assertion removed or loosened; the rest
  of the diff is documentation and review files.

- 4316c06 (merge of slice I7): the only change to slice E2b's tests is
  `order_tests.rs`'s `quote_event`, which builds its erasure with
  `ErasureConfig::at(expires_at)` in place of the struct literal
  `ErasureConfig { expires_at: Some(expires_at) }`, because slice I7 made
  the type `#[non_exhaustive]`. `ErasureConfig::at` (`crates/gotoes/src/event.rs:237`)
  sets `expires_at: Some(expires_at)` and nothing else, so the event and
  every expected row are unchanged. No other file under
  `crates/gotoes-postgres` or `crates/gotoes/src/prepare` changed in the
  merge.

## Result

Nothing missing, nothing weakened.
