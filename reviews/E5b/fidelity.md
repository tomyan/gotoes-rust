Commit: 80f82137fb5923fe754b25d94b865b32620140cf
Verdict: fail

# Slice E5b: fidelity review

Reviewed: `git diff origin/main...80f8213` (crate `gotoes-postgres`, `MAPPING.md`),
against Go `gotoesdev/gotoes` at `d9c89c7`, package `postgresstore`.

Test run: `cargo nextest run -p gotoes-postgres` filtered to `public_store_tests`,
`failure_tests`, `settings_tests`, `close_tests`, `kit_tests` and the binaries
`store_api`, `live_api`, `append_api` and `read_api`: 53 run, 53 passed.

## Test inventory, before and after

Test functions in the crate, by name, `origin/main` against `80f8213`:

| Test | Change | Go test behind it | Status |
|---|---|---|---|
| `tests/live_api.rs`: `given_a_pool_of_the_applications_then_a_store_is_made_from_it` | removed | none: it named no Go test and checked only `from_source` on an application's pool, which decision 67 removes | not applicable (MAPPING: `from_source` and `ConnectionSource` rows, "Replaced by slice E5b (decision 67)") |
| `tests/store_api.rs`: `given_a_source_written_by_an_application_when_a_store_is_made_then_it_takes_it` | removed | none: it checked an application-written `ConnectionSource` (`UncachedPool`), which decision 67 makes crate-private | not applicable (MAPPING: the `ConnectionSource` row, now `replaced`) |
| `tests/store_api.rs`: `given_a_pool_when_a_store_is_made_then_it_takes_the_default_source_and_can_be_shared` | renamed to `given_settings_when_a_store_is_made_then_it_is_on_its_own_pool_and_can_be_shared`; `PostgresStore::new` instead of `from_source` | none (API shape: `Send + Sync`, `Debug` names the table) | same assertions kept |
| `database_tests/public_store_tests.rs`: `given_a_sequence_never_appended_when_waited_for_through_the_public_store_then_it_fails` | new | Go source `wait_for_sequence.go:52` (text `timeout waiting for sequence %d to become visible on %s`, `endpointNames` gives `primary`) and the 5 s `waitForSequenceDeadline` | supported by Go source; exact text compared |
| `database_tests/public_store_tests.rs`: `given_a_historical_read_of_an_empty_table_through_the_public_store_then_its_stream_ends_terminated` | new | none; says so. `FusedStream` is the `QueryStream` row of `MAPPING.md` (E3, E5) | supported by `MAPPING.md`; no Go behaviour claimed |

No other test was added or removed: every other `#[test]`/`#[tokio::test]`
function name is present at both commits, and the per-file counts differ
only in the files above.

## Tests that moved between the store core and the public type

Every assertion line the diff touches (`assert*`, `expect_err`, `matches!`)
was checked. The only changed assertions are the four `Debug` texts in
`query_stream/tests.rs`, `QueryStream { state: ... }` to
`StoreStream { state: ... }`, which follow the rename of the crate-private
type; no Go behaviour. No comparison was loosened.

- `kit_tests.rs`: `type Store = PostgresStore<ManualClock>`, built by
  `PostgresStore::builder(...).build()` as before; before the slice that
  call gave the core on the deadpool pool, now the public wrapper on the
  same pool. The kit suites run unchanged on the public type. Kept.
- `settings_tests.rs`: the erasure-time test still makes the core through
  `Store::from_source` (as `PostgresStore::from_source` did); the
  one-connection test and the TLS test use `crate::PostgresStore::builder`
  / `new`, as before. The TLS test's `start(&store).await.expect(...)` is
  now `start_public(&store)`, which applies the same 1.5 s deadline and
  `expect("the store starts")`. Kept.
- `close_tests.rs`: two tests still use the core through
  `Store::from_source`; the first-poll test was already on
  `PostgresStore::builder` and now uses `start_public`, same deadline and
  same expectation. Kept.
- `live_tests.rs` helpers `next`, `poll_next`, `quiet`: now generic over
  `T: Stream<Item = Result<StreamEvent, Error>> + Unpin`; same deadlines
  (`DELIVERY`, `WINDOW`) and same results. Kept.
- `append_api.rs`, `read_api.rs`: build through `builder`/`new` in place
  of `from_source` on a deadpool pool; `append_api.rs` keeps the pool of
  one connection (`max_connections(NonZeroUsize::MIN)`). Nothing connects;
  the assertions are unchanged.
- All `Store::from_source` call sites in `database_tests` (seam, notify,
  cancel, read, watermark, reader tests) are the rename alone: same
  source, same arguments, same assertions.

## MAPPING E5 Go-tests table

| Go test | MAPPING status | Rust test | Finding |
|---|---|---|---|
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_ThenAWarningNamesItAndTheStreamsStillDeliver` | ported | `live_tests/failure_tests.rs` | unchanged by this slice |
| `TestSharedReader_GivenItsTableIsDropped_ThenEveryLiveNextAndEveryLaterLiveQueryReturnTheReadersError` | ported | `live_tests/failure_tests.rs` | unchanged by this slice |
| `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection`, the `LISTEN` half | ported (new in this slice) | `given_its_table_is_dropped_then_every_live_poll_and_every_later_live_query_yield_the_readers_error`, the `no_listening_backend` step | **weakened** (below) |
| the same test, the log half (`level=ERROR`, `shared reader stopped`, `table=`, `does not exist`) | with slice E6 | none yet | deferred, recorded in `MAPPING.md`; acceptable |
| `GivenACheckpointRowThatDoesNotDecode`, `GivenALatestNStreamNotYetRead_WhenTheReaderFails`, `GivenAStreamWithATablePageQueued_WhenTheReaderFails` | with slice E6 ("the other three") | none | unchanged deferral; split from "the other four" is consistent |

### Weakened: the `LISTEN` half of `TestSharedReader_WhenItFails_*`

Go (`shared_reader_failure_test.go:201-219`):

    store, table := testutil.PostgresTableFromEnv(t, createTestRegistry())
    logged := captureWarnings(t)
    awaitListenOn(t, table.DB, table.TableName)   // require.Eventually: a backend runs LISTEN "<table>"
    dropTableUnderTheReader(t, store, table)
    ...
    require.Eventually(t, func() bool { return listeners(t, table) == 0 }, ...)

Go first requires that a backend is listening on the table's channel
(`awaitListenOn`, `notification_channel_test.go:23-31`, a failing
assertion), then that none is after the failure. The Rust test
(`failure_tests.rs:70-100`) drops the table without checking that the
store's `LISTEN` connection was ever open, then calls
`no_listening_backend`. `start` succeeds when the `LISTEN` connection
cannot be opened (the `Store.Start` row of `MAPPING.md`: the reader runs
on its 100 ms poll alone and hands `Warning::ListenFailed`), and the reader
still fails on the dropped table through its poll. So a store that never
opened, or never kept, its `LISTEN` connection passes this check: the
"closes its listener connection" assertion can pass with nothing to close.
The Rust test asserts less than the Go test.

Fix (test only): before `DROP TABLE`, wait within `DELIVERY` until
`listening_backends(&table)` is 1 (as `close_tests.rs:108` asserts), then
keep `no_listening_backend` after the failure.

## Rust tests with no Go support

None found. The two new tests are supported by Go source
(`wait_for_sequence.go`) and by the `QueryStream` row of `MAPPING.md`
respectively, and each says which.

## Verdict

Fail: one weakened port, the `LISTEN` half of
`TestSharedReader_WhenItFails_*`, which this slice records as ported. No
test was lost; the two removed tests had no Go test behind them and tested
only what decision 67 removes.
