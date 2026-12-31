Commit: d6b8293f48128c2fc1e0b59f2c07ed05f6a915c3
Verdict: pass

Re-pointed from `b8937112` to `d6b8293f` after a commit subject was reworded: both commits have the same tree (`a0797c71`), so `git diff b8937112 d6b8293f` is empty and the review stands unchanged.

# Fidelity review, slice DO2

Base `6a3a6c7f` (origin/main). Go reference `/home/user/gotoes` at `8fb72a1`. The slice's own commits are those after the merge `2891e773`, up to `fd322772`. The first round reviewed `c4f3069f`; this round adds the changes from `c4f3069f` to `fd322772` (commits `e319461b`, `3a06e944` and `bbeba63b`'s tests, with `c623fb1e` and `fd322772`, which change no test), in the section "Since `c4f3069f`" below. The third round adds the changes from `fd322772` to `704455ce` (commit `499b5c3b`'s tests and code, with `87ebe28f` and `704455ce`, which change records only), in the section "Since `fd322772`". The fourth round adds the changes from `704455ce` to `a76853ea`, in the section "Since `704455ce`". The fifth round adds the changes from `a76853ea` to `3a0ca33b`, in the section "Since `a76853ea`". The sixth round adds the changes from `3a0ca33b` to `b8937112`, in the section "Since `3a0ca33b`". The brief for the third round gave the commit's full hash as `704455ce0567fe5b…`, which is not in the repository; `git rev-parse 704455ce` gives `704455cea19acb9c2241e2b1f98f6df06213aa85`, the branch's HEAD, and that is the commit reviewed.

## Method

- In a scratch worktree with its own target directory, the test lists (`cargo test -- --list`, every target, doc tests included) of `gotoes-sqlite` at `6a3a6c7f` and at `c4f3069f` were compared name by name.
- At `c4f3069f`, `cargo test -p gotoes-sqlite -p gotoes-durableobject -p gotoes-localstore --all-features` was run under a timeout: every target passed, with 0 ignored and 0 filtered (`gotoes-sqlite` lib 260, contracts 10, sequences 2, public_api 2, doc tests 6; `gotoes-durableobject` 70; `gotoes-localstore` 48). The first round's report gave sequences as 8, in error: `tests/sequences.rs` holds 2 tests, unchanged from `6a3a6c7f` to `fd322772`.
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

The Go files named for this check (`memorystore/store_test.go`, `batch_test.go` and `idempotency_conflict_test.go`) are ported in `gotoes-memorystore`'s `append/*`, `query/*` and `traits/*` test files, which `gotoes-sqlite` compiles. All of them are still in its list at `c4f3069f` and at `fd322772`, under the same names as at `6a3a6c7f`. Status: **ported, unchanged**.

## Since `c4f3069f`

Method: in a scratch worktree with its own target directory, the test lists (`cargo test -- --list`, every target, doc tests included, line numbers removed) of `gotoes-sqlite`, `gotoes-durableobject` and `gotoes-localstore` were taken at `c4f3069f` (411 tests) and `fd322772` (424) and compared name by name. Nothing was removed or renamed; 13 tests were added. At `fd322772`, `cargo test -p gotoes-sqlite -p gotoes-durableobject -p gotoes-localstore --all-features` passed under a timeout, with 0 ignored and 0 filtered: `gotoes-sqlite` lib 264, contracts 10, sequences 2, public_api 2, doc tests 6; `gotoes-durableobject` lib 79, doc tests 8; `gotoes-localstore` lib 48, doc tests 5. `git diff c4f3069f fd322772 -- crates` was read in full. No `#[path]` line was removed, and no file in `gotoes-memorystore` or `gotoes-sqlite/tests/` changed.

Changes to existing tests:
- `row_tests.rs`: the fixture `database()` makes its tables with `crate::common::prepare(&mut connection, None)` in place of `create_tables` and `insert_counter`. `prepare` makes the tables, the version row and the counter, then checks the columns and makes the indexes, so the fixture's database holds what it held before, plus the version row, which no row test reads. No assertion changed.
- `select_tests.rs`: `plan` and `given_every_condition_and_a_limit_when_run_then_sqlite_prepares_it_once` make their tables with `prepare` in place of `create_tables`, which no longer makes the indexes (`check_tables` does). The plans these tests assert depend on the indexes, so `prepare` keeps the tables as they were. No assertion changed.
- `version_tests.rs` `REFUSED`: the text for a version of text changes from `Invalid column type Text at index: 0, not an integer` to `Invalid column type Text at index: 0, name: version`. The comparison is still exact. The Area O "Schema version" row gives "the column's text, as for a counter of the wrong type". At `6a3a6c7f` the SQLite store read the counter and its rows with rusqlite's `Row::get`, whose `InvalidColumnType` text names the column; Area O's "How the SQL is shared" row requires no change of behaviour. The new text restores that one; the old one did not match it.
- `gotoes-durableobject` `store/tests.rs`: the fake `Answering` builds each `Row` with the query's two column names. No assertion changed.
- `gotoes-durableobject` `error/tests.rs`: `given_the_variants_this_store_words_differently_then_their_texts_and_kinds` gains a case (`SequenceNotAvailable`, text `sequence 9 not yet available`, Go `memorystore/store.go:158`); `given_a_refused_reference_then_its_source_is_the_refusal` gains assertions on the text and `batch_position`. Both assert more.

Tests added, and what supports them:
- `gotoes-sqlite` `row_tests::given_a_column_of_the_wrong_type_then_its_read_names_the_column` (text in `erasure`, a real in `erasure`, text in `expires_seconds`; each an exact `Storage` text): the same support as the version text above (rusqlite's `Row::get` text at `6a3a6c7f`, columns 10 and 11 of the row read; "no change of behaviour").
- `gotoes-sqlite` `open::tests::version_tests::given_a_later_version_whose_tables_lack_a_column_when_opened_then_its_version_is_refused`: the "Schema version" row ("a version above 1 is refused with `OpenError::Storage` (`the database's schema is version {n}; this store reads version 1`)", with no exception for its tables, and a later version may change them, as the row's migration sentence says).
- `gotoes-sqlite` `append::order_tests::*` (2): Area O `Error` row of `gotoes_durableobject` ("Order of an append's refusals: ... `EventTooLarge` ... then `SequencesExhausted`"; "nothing of the batch is stored"), run on the shared append with a small last sequence and a size check that refuses. The second test's follow-up append receiving sequence 1 checks that nothing was stored.
- `gotoes-durableobject` `alarm::calls_tests::given_a_rearm_that_passes_while_an_ask_reads_then_the_ask_still_sets_its_time`, `alarm::calls_tests::given_a_set_pending_then_a_later_ask_does_not_rely_on_it_and_sets_again`, `alarm::state::tests::given_a_set_that_succeeds_after_a_read_that_finds_no_alarm_then_the_next_ask_does_not_rely_on_it`, `alarm::state::tests::given_a_set_before_a_rearm_whose_read_finds_no_alarm_then_the_next_ask_does_not_rely_on_it`: the `run_alarm` row (an ask sets its time unless an alarm at or before it is known to be set; `run_alarm` forgets the times asked for; findings C to G on interleaving).
- `gotoes-durableobject` `alarm::tests::given_a_failed_run_before_1970_then_the_retry_is_rounded_up_too`: the `run_alarm` row (a failed run is retried one `INTERVAL` later, the time rounded up to the millisecond), for a time before 1970.
- `gotoes-durableobject` `alarm::storage::tests::given_a_refused_call_then_its_error_is_storage_with_the_exceptions_text`: the `Error` row (`Storage`'s `detail` is a JavaScript exception's text) and the `run_alarm` row (a refused alarm is `Storage`).
- `gotoes-durableobject` `error::tests::given_an_event_refused_while_prepared_then_it_gives_the_prepare_error`: the `Error` row ("every variant the SQLite store has keeps its meaning, text, `source`, kind, `held_store_error` and `batch_position`"), as the memory store's test it names.
- `gotoes-durableobject` `error::tests::given_a_patched_payload_that_is_not_json_then_its_text_kind_and_position`: the same row; the text, kind, `None` position and no source are those of the SQLite store's `PatchedData`.
- `gotoes-durableobject` `limits::tests::given_texts_of_different_lengths_then_each_is_counted_once`: the `EVENT_SIZE_LIMIT` row (each text column's bytes once, plus 8 for each of the eight integer columns).

None of the Go tests in the table below lost its Rust test or had it changed, except where noted above, and every change asserts the same or more.

## Since `fd322772`

Method: `git diff fd322772 704455ce -- crates MAPPING.md TIDY.md` was read in full. No line holding `#[test]` or a test function was removed from any file, and no `#[path]` line changed. In a scratch worktree at `704455ce` with its own target directory, `cargo test -p gotoes-sqlite -p gotoes-durableobject -p gotoes-localstore --all-features` passed under a timeout, with 0 ignored and 0 filtered: `gotoes-sqlite` lib 269 (264 at `fd322772`, plus the 4 tests of `common/database/tests.rs` and 1 in `version_tests.rs`), contracts 10, sequences 2, public_api 2, doc tests 6; `gotoes-durableobject` lib 83 (79, plus the same 4 tests, which it compiles through its `#[path]` to `gotoes-sqlite/src/common/mod.rs`), doc tests 8; `gotoes-localstore` lib 48, doc tests 5. No file in `gotoes-memorystore`, `gotoes-localstore` or `gotoes-sqlite/tests/` changed.

Changes to existing tests:
- `row_tests.rs` `given_a_column_of_the_wrong_type_then_its_read_names_the_column`: its three cases are unchanged, and four are added (text that is not UTF-8 in `erasure`; text in `erasure` with a blob in a later column, `actor`; a blob in `actor`; text that is not UTF-8 in `owner`, read as text). Each is still an exact comparison of the `Storage` text. It asserts more.
- `gotoes-durableobject` `store/tests.rs`: the fake `Answering` wraps each value in `Ok`, as the shared `Row` now takes cells. No assertion changed.

Tests added, and what supports them:
- The four new `row_tests` cases: the same support as the first three (rusqlite's `Row::get` text before the refactor, columns refused in the order the store reads them; Area O's "How the SQL is shared" row requires no change of behaviour). This round checked that claim by running: the test at `704455ce`, all seven cases, was added to `sql/row_tests.rs` in a scratch worktree at `2891e773` (before the move into `common/`), and passed there. So each expected text is the one the store gave before the refactor.
- `common::database::tests::*` (4: a `NULL` where an integer or text is wanted; an integer where text is wanted; text where an integer is wanted; an unreadable real, and text that is not UTF-8 read as an integer and as text): the shared reader's texts, rusqlite's `InvalidColumnType` text naming the type, index and column, and rusqlite's UTF-8 error for text read as text. They are the texts the store gave before the refactor (the same support as above; the `Null`, `Integer` and `Text` kinds are rusqlite's `Type` names, which the `2891e773` run shows for `Text`, `Real` and `Blob`). Each comparison is exact.
- `open::tests::version_tests::given_no_counter_and_a_missing_column_when_opened_then_the_column_is_refused`: at `6a3a6c7f` the open's `create_tables` prepared `EVENT_COLUMNS`, which fails for a missing column with `SQLite`'s `no such column` text, before `prepare` read the counter or refused "events and no sequence counter" (`open.rs:188-200`, `sql.rs` `create_tables`). The order is therefore the store's before the slice, and "no change of behaviour" keeps it. The test compares the start of the text (`no such column: expires_offset`) rather than all of it, as `SQLite` appends where in the statement the column was missing; the variant it refuses (the counter refused first, N8b) gives a different text, so the comparison is enough for what it checks. No Go test is involved.

`MAPPING.md`: the `WorkersClock` row now says that natively a sleep of zero is ready at once and only a sleep above zero panics. This settles the observation of the earlier rounds: `clock::tests::given_a_sleep_of_zero_then_it_is_ready_when_first_polled` now matches the row's own wording. The `EventBatch::earliest_expiry` row's change records the cold review's pass, and changes no behaviour.

None of the Go tests in the table below lost its Rust test or had it changed in this round.

## Since `704455ce`

Method: `git diff 704455ce a76853ea -- . ':!reviews'` was read in full. It changes `MAPPING.md` (the `WorkersSleep` row), `TIDY.md` (item 14) and one test file, `gotoes-sqlite/src/common/sql/row_tests.rs`; no library code and no `#[path]` line changed. In a scratch worktree at `a76853ea` with its own target directory, `cargo test -p gotoes-sqlite -p gotoes-durableobject -p gotoes-localstore --all-features` passed under a timeout, with 0 ignored and 0 filtered: `gotoes-sqlite` lib 269, contracts 10, sequences 2, public_api 2, doc tests 6; `gotoes-durableobject` lib 83, doc tests 8; `gotoes-localstore` lib 48, doc tests 5. These are the counts at `704455ce`, so no test was removed or added.

Changes to existing tests:
- `row_tests.rs` `given_a_column_of_the_wrong_type_then_its_read_names_the_column`: its cases move from a local array into the constant `WRONG_TYPE`. Each of the seven earlier cases is kept with the same change and the same expected text, and the loop's assertion is unchanged (an exact comparison of the `Storage` detail). One case is added: `UPDATE events SET expires_seconds = CAST(X'FF' AS TEXT)`, expected `Invalid column type Text at index: 11, name: expires_seconds`. The test asserts more.

What supports the added case: before the refactor the store read `expires_seconds` with rusqlite's `Row::get::<Option<i64>>`. rusqlite's `FromSql` for an integer refuses any text value as `InvalidType` without decoding it, so text that is not UTF-8 gives the same `InvalidColumnType` text as any other text. This round checked that by running it: the test at `a76853ea`, all eight cases, was added to `sql/row_tests.rs` in a scratch worktree at `2891e773` (before the move into `common/`), and it passed there. Area O's "How the SQL is shared" row requires no change of behaviour, so the expected text is backed. No Go test is involved.

`MAPPING.md`: the `WorkersSleep` row now says that a sleep of zero is ready when first polled, with no `setTimeout`, and that natively a sleep never holds a `Delay`. This matches the `WorkersClock` row and `clock::tests::given_a_sleep_of_zero_then_it_is_ready_when_first_polled`. It changes no test. `TIDY.md` item 14 records the adversary's capped pass and changes nothing.

None of the Go tests in the table below lost its Rust test or had it changed in this round.

## Since `a76853ea`

Method: `git rev-parse HEAD` gives `3a0ca33b203ed64120c0050431a782e4f7374d70`. `git diff --name-only a76853ea 3a0ca33b` lists `MAPPING.md` and three files under `reviews/DO2/`, and nothing else. `git diff a76853ea 3a0ca33b -- . ':!reviews'` was read in full: it changes one line of `MAPPING.md`, the `WorkersSleep` row's `Send` note. No Rust file, no test and no library code changed, so the test counts are those of `a76853ea`, and nothing was built this round.

The note now says that natively a sleep above zero panics on its first poll, in its first `Delay`'s `setTimeout`, on the thread that polls it, with nothing left running, and that a sleep of zero makes no `Delay`. In place of "natively it never holds a `Delay`", it says where the panic happens. The source agrees: `WorkersSleep::poll` makes its first `Delay` and polls it in the same call (`clock.rs`), and `worker` 0.10.0 calls `setTimeout` in `Delay::poll`, not in `Delay::from` (`worker/src/delay.rs`, lines 50 to 82). The `clock::*` tests remain backed:
- `given_a_sleep_of_zero_then_it_is_ready_when_first_polled`: the row still says a sleep of zero is ready when first polled with no `setTimeout`, and the note says it makes no `Delay`.
- `given_a_sleep_not_yet_polled_then_it_shows_its_milliseconds_and_no_timer`: a sleep not yet polled has made no `Delay`, which the note's "on its first poll" now states.
- `given_a_duration_then_it_is_rounded_up_to_a_whole_millisecond`, `given_a_wait_longer_than_a_timeout_takes_then_it_is_waited_in_steps` and `given_the_workers_clock_natively_then_its_times_are_read`: the parts of the `WorkersSleep` and `WorkersClock` rows they rest on did not change.

No test asserts the native panic, and the note adds no behaviour that a test would need. No test is left without a row to support it.

None of the Go tests in the table below lost its Rust test or had it changed in this round.

## Since `3a0ca33b`

Method: `git rev-parse HEAD` gives `b89371129bcef0e959d00e2fd35d0deea88180d0`. `git diff --stat 3a0ca33b b8937112` lists `MAPPING.md`, `crates/gotoes-durableobject/src/clock.rs` and three files under `reviews/DO2/`, and nothing else. `git diff 3a0ca33b b8937112 -- . ':!reviews'` was read in full. In `clock.rs` the one change is the doc comment of `WorkersClock::sleep`: its `# Panics` section becomes `# Aborts`, saying that outside wasm32 a sleep above zero aborts the process when first polled (its first `worker::Delay` builds its JavaScript callback, and `wasm-bindgen`'s native stand-in panics inside an `extern "C"` function, which cannot unwind), and that a sleep of zero makes no `Delay` and is ready at once. No line of code changed. In `MAPPING.md` the `WorkersClock` and `WorkersSleep` rows say the same in place of "panics"; nothing else in either row changed. No test file changed, so the test counts are those of `a76853ea`, and nothing was built this round.

The `clock::*` tests remain backed:
- `given_a_sleep_of_zero_then_it_is_ready_when_first_polled`: both rows and the doc comment still say a sleep of zero is ready at once, with no `Delay`.
- `given_a_sleep_not_yet_polled_then_it_shows_its_milliseconds_and_no_timer`: the abort happens only on the first poll, so a sleep not yet polled still shows its milliseconds and no timer.
- `given_a_duration_then_it_is_rounded_up_to_a_whole_millisecond`, `given_a_wait_longer_than_a_timeout_takes_then_it_is_waited_in_steps` and `given_the_workers_clock_natively_then_its_times_are_read`: the parts of the rows they rest on (rounding, steps of at most `i32::MAX` milliseconds, `now` and `instant` working natively) did not change.

No test in the crate asserts the native panic or abort (no `should_panic` and no `catch_unwind` in `gotoes-durableobject`), so the change from a panic to an abort leaves no test asserting the old behaviour. No test is left without a row to support it.

None of the Go tests in the table below lost its Rust test or had it changed in this round.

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

The observation of the first two rounds, on `clock::tests::given_a_sleep_of_zero_then_it_is_ready_when_first_polled` against the `WorkersClock` row's wording, is settled: since `704455ce` the `WorkersClock` row says that a sleep of zero is ready at once natively (see "Since `fd322772`"), and at `a76853ea` the `WorkersSleep` row says the same (see "Since `704455ce`"); the note changed at `3a0ca33b` keeps it (see "Since `a76853ea`").

No Rust test the slice adds asserts behaviour that its rows do not support.
