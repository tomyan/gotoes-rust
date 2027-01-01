Commit: bd425306fb8da62ba050881364a977de6a834f62
Verdict: pass

# Fidelity review, slice DO3

Base `3563ea94` (origin/main, merged in); the slice's changes are
`git diff 3563ea94 bd425306`. Go reference `gotoesdev/gotoes` at `8fb72a1`.
Go has no Durable Object store, so there is no Go test table. In its place,
the brief's list was checked against MAPPING Area O's rows and founder
decisions 97, 99 and 100 (PLAN.md section 13), plus the sequence cap at
2^53 − 1.

How it was checked: every check in the test Worker
(`crates/gotoes-durableobject/tests/worker/src/checks/*.rs`) and the runner
(`scripts/workers-check.mjs`) were read, and so was every native test of
`gotoes-durableobject`. `scripts/check full` ran in a scratch worktree at
`bd425306` with its own `CARGO_TARGET_DIR`. It exited 0, and the workers
stage passed all 17 checks, the two alarm records and reopen-write/read.
W1 of `reviews/DO2/adversary.md` was then applied in that worktree
(`SqlStorageValue::Blob(_) => "Real"` in `binding::read`). The workers
stage failed on it: `columns` gave `SET actor = X'00': ... "Invalid column
type Real at index: 14, name: actor", expected ... Blob ...`. The worktree
and its target directory were then removed.

## 1. MAPPING Area O and the decisions, against the checks

"workerd" means the Worker's check passed under the workers stage. "native"
means a `#[test]` in `crates/gotoes-durableobject/src`.

| Row or rule | Status | Where |
|---|---|---|
| Crate `gotoes-durableobject`, built for wasm32 | covered in workerd | every check; the Worker builds it with worker-build |
| `DurableObjectStore::open(storage)`: creates tables, serves live queries from `open` | covered in workerd | `append`, `live` (Delivery objects open with `DurableObjectStore::open`) |
| Second `open` on the same storage makes a second store | covered in workerd | `reopen-read` (`reopened`: same seed and no seed taken) |
| `Clone` shares the store; `Debug` writes `DurableObjectStore { .. }` | not covered | no check and no native test. Not on the brief's list; `Debug` is also excluded from mutants (see finding 3) |
| `OpenOptions::new/default/clock/seeded_after` | covered natively | `open::tests::given_new_options_then_they_have_no_seed_and_the_workers_clock`, `given_a_seed_then_the_options_hold_it_and_the_last_seed_given`; `seeded_after` also in workerd (`seed`, Fork/NearCap constructors) |
| Decision 97: first event is S + 1 | covered in workerd | `seed` (first = 121); `reopen-write` (121 to 123) |
| Decision 97: 1 to S read as erased (`EventNotFound`, `wait_for_sequence` Ok, `at_least(S)` not refused, `AfterSeq(s<S)` gives own events) | covered in workerd | `seed` (`before_the_seed`) |
| Seed checked, not applied, on an existing database; mismatch is `SeedMismatch { seed, stored }`, nothing changed | covered in workerd | `seed` (`refused_opens`, S − 1); `reopen-read` (S + 1, counter unchanged after the refusal; same seed and no seed taken) |
| Seed above `SEQ_LIMIT` refused as `SeedOutOfRange` | covered in workerd | `seed` (`refused_opens`, `SEQ_LIMIT + 1`); native `limits::tests::given_seeds_then_those_above_the_sequence_limit_are_refused` (also `i64::MAX`). `check_seed` runs before the storage is touched (`open.rs:101`), so the refusal does not depend on the storage's state |
| Seed of `SEQ_LIMIT` taken; its first append `SequencesExhausted` | taken: covered natively (same test, `check_seed(Some(SEQ_LIMIT)) == Ok`); exhaustion at `SEQ_LIMIT`: covered in workerd by `cap` (seed `SEQ_LIMIT − 3`, then a refused append once `SEQ_LIMIT` is given). No object is opened with seed `SEQ_LIMIT` itself |
| Schema version 1 written and read back on reopen | covered in workerd | `reopen-read` (`[[Integer(1)]]`) |
| Schema version above, below 1, not an integer refused | not covered for this store | covered only through the shared code's tests in `gotoes-sqlite`. Not on the brief's list |
| Counter and seed persisted across a new object instance | covered in workerd | `reopen-write`, `reopen-read` (workerd restarted on the persisted directory) |
| Resume from `AfterSeq(saved)`, historical and live, after reopen | covered in workerd | `reopen-read` (`resumed`) |
| `OpenError` texts (`durable object:`, `SeedOutOfRange` text) | covered natively | `open_error_tests::given_open_errors_then_their_texts_say_what_was_refused` |
| `Error` variants, texts, kinds, `batch_position`, held errors | covered natively | `error::tests::*` (9 tests) |
| Append and batch: next sequences in order, read back by seq | covered in workerd | `append` (1, then 2 to 4; event 3's fields and payload exact) |
| Identical retry is `EventAlreadyExists` with the stored seq; a changed one is `IdempotencyConflict` | covered in workerd | `duplicates` (`retries`) |
| Batch repeating a key is a conflict with `seq: None`; batch holding a stored event is refused whole; nothing stored | covered in workerd | `duplicates` (`refused_batches`, then read = `[1]`, next = 2) |
| `event_by_seq` of unassigned is `EventNotFound`; `wait_for_sequence` Ok / `SequenceNotAvailable` | covered in workerd | `append` (`assigned`); `integers` (`unassigned`) |
| Historical queries: each `Start` | covered in workerd | `queries` (Beginning, AfterSeq ×2, Time ×3, Interval, Now, LatestN, LatestOfSchemaType ×2) |
| Filters: each field, list of filters | covered in workerd | `filters` (8 cases) |
| `to_seq`, `limit`, `at_least`, alone and together | covered in workerd | `queries` (`bound_cases`, 6 cases; matches the kit's `Limit/LatestN` rule) |
| `at_least` ahead of the store is `SequenceNotCommitted` on every poll | covered in workerd | `queries` (`ahead`, two polls) |
| Live stream: historical part, new appends, filter, limit ends it, `FusedStream` | covered in workerd | `live` (offline 1, 2; nothing; online 4, 5 skipping another delivery; `None` and `is_terminated`; a second stream from `AfterSeq(1)` then waits) |
| `QueryStart::start_after` of this store's streams | not covered for this store | covered through the shared code's tests in `gotoes-sqlite` and the kit. Natively only the snapshot stream's `NotSupported` (`stream::tests`). Not on the brief's list |
| `ConsistentSnapshotStore::append_event_from_snapshot` | covered in workerd | `snapshot` |
| `EraserStore::erase_aggregate_events` (one aggregate, others kept, IDs reusable) | covered in workerd | `erase` |
| `HealthReporter`: `Ok` | covered in workerd | `append` (`HealthState::Ok`). Reasons and zero time are not checked |
| Decision 100: event of exactly `EVENT_SIZE_LIMIT` stored and read back | covered in workerd | `size` (8,000,000 bytes by the store's count, payload read back exactly) |
| Decision 100: oversized event refused with position, size, limit; nothing of the batch stored | covered in workerd | `size` (`one_over`: `EventTooLarge { position: 1, size: 8000001, limit: EVENT_SIZE_LIMIT }`; read = `[1, 2]`); native `limits::tests::*` (size rule, first oversized refused with position), `error::tests::given_an_event_too_large_then_its_position_is_the_batch_position` |
| Decision 100: Cloudflare's production limit enforced by the storage | not coverable locally | `size` reports that workerd takes strings of 8,388,609 bytes (TIDY "2027-01-01, slice DO3" item 4; decision 114 keeps the Worker unpublished) |
| Sequence cap at 2^53 − 1: batch past the cap refused whole; last three sequences given and read back exactly; next refused | covered in workerd | `cap` (with reads `AfterSeq(SEQ_LIMIT−1)`, `to_seq(SEQ_LIMIT−1)`, `Now`) |
| Integers above `SEQ_LIMIT` bound as text and compared exactly | covered in workerd | `integers` (`AfterSeq(2^53+1)` selects nothing with a row at 2^53 + 1); native `binding::tests::given_integers_beyond_the_limit_then_they_are_bound_as_their_decimal_text` |
| An integer read back beyond ±`SEQ_LIMIT` refused as `Real`, naming the column | covered in workerd | `rows` (`created_seconds = i64::MAX`: exact `Invalid column type Real at index: 7, name: created_seconds`); `integers` checks only `is_err` for the `seq` column (finding 1) |
| Decision 99 / `run_alarm`: an append with an erasure time sets the alarm (read with `getAlarm`), first ms after expiry + `MARGIN` | covered in workerd | `alarm-set`, `alarm-arm`; rounding native (`alarm::tests::*`) |
| Alarm moves only earlier; an append with no erasure time sets none | covered in workerd | `alarm-set` (none after open; none after an append with no expiry; hour; later kept; earlier moves) |
| Application's own alarm: an earlier one kept by an append; a later one brought back by `run_alarm` | covered in workerd | `alarm-own` |
| `run_alarm` with nothing due erases nothing, returns and keeps the alarm | covered in workerd | `alarm-set` (`nothing_due`) |
| `run_alarm` in `alarm()`: erases what is due, keeps the rest, returns and sets the next; with nothing left sets none; `getAlarm` inside `alarm()` | covered in workerd | `alarm-arm` + `alarm-record` (two objects: `before: None`, `returned`/`after` = next or none, erased event gone, kept found, alarm still set after the handler) |
| Alarm decisions under interleaving, refused reads/sets, dropped calls, stale reads | covered natively | `alarm::state_tests::*` (17), `alarm::calls_tests::*` (12) |
| Refused alarm call is `Error::Storage` with the exception's text | covered natively | `alarm::storage_tests::given_a_refused_call_then_its_error_is_storage_with_the_exceptions_text` |
| Failed erasure or failed next-expiry read: retry one `INTERVAL` on, `Error::Storage` | retry time covered natively (`alarm::tests::given_a_failed_run_*`, `given_a_retry_past_the_latest_time_then_there_is_none`); the failure path of `run_alarm` is not covered (it cannot be forced in workerd without a fault). Not on the brief's list |
| Next expiry query and its conversion | covered natively | `store::tests::*` (4) |
| Binding: storage exceptions caught as `Error::Storage` / `OpenError::Storage` | not covered in workerd | no check makes a statement throw. Not on the brief's list |
| Binding: real, blob, boolean handed over as unreadable and refused when the column is read, naming it (TIDY DO2 items 13, 14; W1–W3) | covered in workerd and natively | `columns` (Real in `erasure` and `expires_seconds`, Blob in `actor`, exact texts; a later blob does not refuse first); native `binding::tests::given_a_column_the_store_does_not_write_then_it_is_unreadable_as_its_kind`, `given_a_row_with_an_unreadable_column_then_the_read_refuses_it_when_it_reaches_it`, `given_a_row_whose_first_wrong_column_is_text_then_a_later_blob_does_not_refuse_it_first`. W1 applied: refused by `columns` (run above). W2 (`unwrap_or(Null)`): refused by the exact texts of the `erasure = 1.5` case. W3 (no column names): refused by every `Detail::Is` case |
| Rows the store did not write (row_tests' `NOT_WRITTEN_BY_THE_STORE`, 14 cases) | covered in workerd | `rows` |
| Column names from the cursor | covered in workerd | `columns`, `rows`, `integers` (the texts name the column) |
| `WorkersClock` `now`, `instant`, `sleep` on Workers | covered in workerd | `clock` (now within 1 s of `Date.now()`; 50 ms sleep waits ≥ 50 ms by instant and by `Date`, < 1.05 s) |
| `WorkersSleep`: zero ready when first polled; rounding up; steps of at most `i32::MAX` ms | covered natively | `clock::tests::given_a_sleep_of_zero_then_it_is_ready_when_first_polled`, `given_a_duration_then_it_is_rounded_up_to_a_whole_millisecond`, `given_a_wait_longer_than_a_timeout_takes_then_it_is_waited_in_steps` (the workerd check awaits a zero sleep but does not assert it is ready at once) |
| `SystemClock::now` and `instant` on wasm32 | covered in workerd | `system-clock` |
| `Lifecycle::live_only` | covered in workerd (live queries served from `open`, `live`); its own tests are in `gotoes-localstore` |

Every item on the brief's list is covered in workerd. Each one has an exact
assertion, in the check named above or in another check.

## 2. Existing tests changed by the slice

`crates/gotoes-durableobject/src/binding/tests.rs` is the only existing test
file the slice changes. Before the slice, no other test file in the
repository was changed (`git diff --stat 3563ea94 bd425306`).

| Base test | Status | Now |
|---|---|---|
| `given_integers_within_the_limit_then_they_are_bound_as_numbers` | unchanged | same |
| `given_integers_beyond_the_limit_then_they_are_bound_as_their_decimal_text` | unchanged | same |
| `given_text_and_null_then_they_are_bound_as_they_are` | unchanged | same |
| `given_the_columns_the_store_writes_then_they_are_read` | unchanged | same |
| `given_a_column_the_store_does_not_write_then_it_is_storage` | replaced, not weakened | `given_a_column_the_store_does_not_write_then_it_is_unreadable_as_its_kind`: the same four values (`Float(2^53)`, `Float(0.5)`, `Boolean(true)`, `Blob([1])`). It now uses exact `assert_eq!` against `Err(Unreadable { kind, utf8: None })` with the kind for each value, where the old test checked `detail.contains(..)`. Added: `given_a_row_with_an_unreadable_column_then_the_read_refuses_it_when_it_reaches_it`, which checks a real, a blob and a boolean: the column before is read, and the refusal has the exact text naming index and column. Also added: `given_a_row_whose_first_wrong_column_is_text_then_a_later_blob_does_not_refuse_it_first`. The replacement checks the new behaviour at least as strictly as the old test checked the old behaviour |

One limit of the native replacement: its helper `row()` rebuilds
`Sql::rows`'s mapping (`values.into_iter().map(read).collect()`) rather than
calling it, so natively the wrapping in `Sql::rows` is not exercised.
`Sql::rows` stays excluded from mutants, and the workers stage's `columns`
and `rows` checks exercise it. The W1 run above confirms that they refuse
a wrong mapping. No assertion was lost.

## 3. Checks that assert behaviour without support

- `columns`, last `WRONG_TYPE` case: `SET owner = CAST(X'FF' AS TEXT)`
  reads as `"\u{FFFD}"` with no refusal, where the SQLite store refuses it.
  TIDY "2027-01-01, slice DO3" item 2 records this as a difference the
  platform imposes, for the founder. It says "`MAPPING.md` Area O's note on
  the binding says so", but that note (at `bd425306`) covers only the
  integer beyond ±`SEQ_LIMIT` read as `Real`. It says nothing about text
  that is not UTF-8. So this assertion is supported only by a TIDY entry,
  and that entry misstates MAPPING (finding 2).
- `alarm-record` asserts that `getAlarm` gives none inside `alarm()` before
  `run_alarm`. This is workerd's behaviour, not the store's. The store's
  design relies on it, and TIDY DO2 item 11 / DO3 item 6 record it. It is
  acceptable as a platform check, and whether deployed Workers behave the
  same is not known.
- Everything else asserted is supported by Area O's rows, decisions 97, 99
  and 100, or the SQLite store's behaviour, whose code the store shares. The
  query and filter cases agree with the kit's rules, for example
  `Limit/LatestN` (3, 2) gives the first two of the window.

## Findings

None of these is missing or weakened under this review's rule, so the
verdict is pass.

1. **Loose assertion in `integers`.** `integers` checks that
   `AfterSeq(2^53)` is only `is_err()`. The run shows
   `Storage { detail: "Invalid column type Real at index: 0, name: seq" }`,
   but the check does not compare it, and the runner does not read the
   text. The behaviour itself is asserted exactly by `rows`
   (`created_seconds`). Recommend comparing the exact `Storage` detail
   here too.
2. **TIDY contradicts MAPPING.** TIDY "2027-01-01, slice DO3" item 2 says
   MAPPING Area O's binding note records both differences. It records only
   the `Real` one, not that text which is not UTF-8 arrives as U+FFFD and is
   read without refusal. Either the note gains that sentence or TIDY is
   corrected. It goes to the founder with item 2 in either case.
3. **Outside the brief's list, not covered.** These have no check in
   workerd and no native test in this crate:
   - the store's `Clone` and `Debug`;
   - the schema version's refusals (above 1, below 1, not an integer);
   - `QueryStart::start_after` on this store's streams;
   - storage exceptions caught as `Storage`;
   - `run_alarm`'s failure path.

   All but `Clone`/`Debug` are covered through the shared code's tests in
   `gotoes-sqlite`, or in part natively. The store's `Debug` is also
   excluded from mutants, so nothing checks it.
