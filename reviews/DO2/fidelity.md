Commit: c4f3069feb74bffdeb67eb01e434d0348740a783
Verdict: pass

# Fidelity review, slice DO2

Base `6a3a6c7f` (origin/main). Go reference `/home/user/gotoes` at `8fb72a1`. The slice's own commits are those after the merge `2891e773`, up to `c4f3069f`.

## Method

- In a scratch worktree with its own target directory, the test lists (`cargo test -- --list`, every target, doc tests included) of `gotoes-sqlite` at `6a3a6c7f` and at `c4f3069f` were compared name by name.
- At `c4f3069f`, `cargo test -p gotoes-sqlite -p gotoes-durableobject -p gotoes-localstore --all-features` was run under a timeout: every target passed, with 0 ignored and 0 filtered (`gotoes-sqlite` lib 260, contracts 10, sequences 8, public_api 2, doc tests 6; `gotoes-durableobject` 70; `gotoes-localstore` 48).
- `git diff 6a3a6c7f c4f3069f` was read for every test file and test module declaration in `gotoes-sqlite`, `gotoes-memorystore`, `gotoes-localstore` and `gotoes`. No `#[path]` line was removed, and no file in `gotoes-memorystore` or in `gotoes-sqlite/tests/` changed.
- Each test the slice adds was read against the Go source and the `MAPPING.md` rows: Area O, Area A's `EventBatch::earliest_expiry`, Area L's `Lifecycle::live_only` and Area Q's schema version.

## The SQLite store's tests across the move into `common/`

Comparing the test lists before and after, nothing was removed. The only names that changed are:
- the 5 `sql::row_tests::*` tests, now `row_tests::*`;
- the 17 `sql::select_tests::*` tests, now `select_tests::*`;
- the 4 doc tests (`StartError`, `OpenError`, `OpenOptions`, `SqliteStore`), whose line numbers moved.

`row_tests.rs` moved unchanged (similarity 100%). In `select_tests.rs` the one change is an import: `rusqlite::types::Value` became `crate::common::Value`. No assertion changed. The memory store's test files compiled by `#[path]` are unchanged and still declared in the same places: `append`, `query`, `live`, `erasure`, `lifecycle`, `traits`, `error`, `filter_contract_tests` and `limit_tests`. `tests/contracts.rs` is unchanged.

Tests added to `gotoes-sqlite`:
- `common::append::tests::*` (2);
- `open::tests::version_tests::*` (6).

The Go files named for this check (`memorystore/store_test.go`, `batch_test.go` and `idempotency_conflict_test.go`) are ported in `gotoes-memorystore`'s `append/*`, `query/*` and `traits/*` test files, which `gotoes-sqlite` compiles. All of them are still in its list at `c4f3069f`, under the same names as at `6a3a6c7f`. Status: **ported, unchanged**.

## Go tests and their status

| Go test | Status | Rust test |
|---|---|---|
| `memorystore/erase_expired_test.go` `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` | ported | `gotoes-memorystore` `erasure::expired_tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go`, run on the SQLite store as `erasure::expired_tests::…` over `common::erase_expired_at`. That function is also what `DurableObjectStore::run_alarm` erases with. Also `gotoes` `store::expired_erasure::tests` (the rule). On the Durable Object store it cannot run natively: no storage exists outside workerd (`MAPPING.md` Area O, "The kit's contract on this store's logic"; `TIDY.md` "2026-12-31, slice DO2", item 5). |
| `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | ported | `erasure::expired_tests::given_a_removed_event_then_its_id_can_be_appended_again` (memory store; SQLite store over `common`). On the Durable Object store, as above. |
| `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder` | ported | `erasure::expired_tests::given_a_live_stream_behind_a_removed_event_then_it_delivers_the_rest_in_order` (memory store; SQLite store over `common`). On the Durable Object store, as above. |
| `memorystore/erase_expired_sweep_test.go` `TestErasureLoop_GivenAnEventExpiredPastTheMargin_WhenAMinutePassesAfterStart_ThenItIsRemoved` | ported (memory and SQLite stores); not applicable (Durable Object store) | `lifecycle::tests::given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed`, unchanged on both native stores. The Durable Object store has no loop: `MAPPING.md` Area O, `run_alarm` row ("The native stores' one-minute loop does not run here", decision 99, GO-FINDINGS entry 35). The alarm that replaces the loop is checked by `alarm::tests::*`: an event is erasable at the alarm time and not one millisecond before, the alarm time is rounded up, a time past the latest instant gives no alarm, and a failed run is retried one `INTERVAL` later. The alarm's storage calls are checked by `alarm::state_tests::*` and `alarm::calls_tests::*`. |
| `TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsRemoved` | ported (memory and SQLite stores); not applicable (Durable Object store) | `lifecycle::tests::given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed`. The Durable Object store has no `start` or `close` (`MAPPING.md` Area O, `DurableObjectStore` row). |
| `memorystore/store_lifecycle_test.go` `TestStoreLifecycleContract` | ported (memory and SQLite stores); not applicable (Durable Object store) | `gotoes-sqlite` `tests/contracts.rs` `given_the_store_lifecycle_contract_then_the_store_keeps_it`, unchanged. Not applicable to the Durable Object store: it serves live queries from `open` on and has no `start` or `close` (Area O, `DurableObjectStore` row), and the kit's suites do not run on it natively (Area O; `TIDY.md` item 5). |
| `internal/store/lifecycle_test.go` `TestLifecycle_GivenANewLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsNotStarted` | ported, unchanged | `gotoes-localstore` `lifecycle/tests.rs` (line 105). |
| `TestLifecycle_GivenAClosedLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsClosedAndNotClosedByClose` | ported, unchanged | `gotoes-localstore` `lifecycle/tests.rs` (line 106, the same test). |
| `TestLifecycle_GivenTrackedStreams_WhenClosed_ThenEachIsClosedOnceAndTheFirstErrorIsReturned` | ported, unchanged | `gotoes-localstore` `live/tests.rs` (line 120). |
| `TestLifecycle_GivenAnUntrackedStream_WhenClosed_ThenItIsNotClosed` | ported, unchanged | `gotoes-localstore` `live/tests.rs` (line 161). |
| `TestLifecycle_GivenAStartedLifecycle_WhenStartedAgain_ThenTheErrorNamesTheState` | ported, unchanged | `gotoes-localstore` `lifecycle/tests.rs` (line 140). The new `Lifecycle::live_only` test makes the same checks on a lifecycle that is already started: a second start gives `AlreadyStarted`, and live queries are not refused. |
| `memorystore/store_test.go`, `batch_test.go` and `idempotency_conflict_test.go` (every test) | ported, unchanged | see the section above: no test removed, renamed or changed in `gotoes-sqlite` or `gotoes-memorystore`. |

Missing: none. Weakened: none.

## Tests the slice adds, against what supports them

Go has no source for any of these, so each was checked against its `MAPPING.md` row:

- `gotoes` `batch::tests::given_events_with_and_without_erasure_times_then_the_earliest_expiry_is_the_earliest_time`: Area A row `EventBatch::earliest_expiry` ("an `erasure` with no time is passed over").
- `gotoes-localstore` `given_a_live_only_lifecycle_then_it_serves_live_queries_and_has_no_loop`: Area O row `Lifecycle::live_only`.
- `gotoes-sqlite` `open::tests::version_tests::*`: Area O "Schema version". Version 1 is written. A database with no version row is taken as version 1. Versions 2, `i64::MAX`, 0, -1 and text are refused with the texts the row gives. Nothing is written on a refusal, `SeedMismatch` included.
- `gotoes-sqlite` `common::append::tests::*`: Area O `Error` row (`SequencesExhausted` for a batch past the last sequence).
- `gotoes-durableobject`:
  - `alarm::*` and `alarm::state_tests::*`: the `run_alarm` row. The interleaving cases follow the row's findings C to G.
  - `alarm::calls_tests::*`: the `run_alarm` row. One case is worth recording: after a refused set, the next call sets the earlier time asked for. That follows from the row, under which only `run_alarm` forgets the times asked for.
  - `limits::*`: `EVENT_SIZE_LIMIT`/`SEQ_LIMIT` row and `OpenOptions` row.
  - `binding::*`: Area O "The binding to the SQL storage".
  - `error::*` and `open_error::*`: the `Error` and `OpenError` rows. Their texts match the SQLite store's with `durable object:` in place of `sqlite:`.
  - `store::*`: the `run_alarm` row (earliest expiry).
  - `stream::*`: `QueryStream` row (as the SQLite store's).
  - `open::*`: `OpenOptions` row.
  - `clock::*`: `WorkersClock`/`WorkersSleep` rows.

One observation, not a finding: `clock::tests::given_a_sleep_of_zero_then_it_is_ready_when_first_polled` checks that a zero sleep is ready natively. The `WorkersClock` row says, without exception, that natively "`sleep`'s future panics when first polled". The code's `# Panics` says "for a duration above zero". The `WorkersSleep` row's "ready once its duration has passed, as `Clock::sleep` asks" supports the test. The `WorkersClock` row's wording could add "for a duration above zero" to match.

No Rust test the slice adds asserts behaviour that its rows do not support.
