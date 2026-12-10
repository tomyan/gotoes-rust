Commit: 19c4c6b818a4e0d9205ef79caae5b466bcfd56db
Verdict: fail

# Test adversary review, slice E9, round 1

Base c3e09e3, reviewed commit 19c4c6b. Worktree at 19c4c6b under the scratch
directory, its own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`. Each variant was
run against the whole `gotoes-postgres` test set (`cargo nextest run -p
gotoes-postgres --no-fail-fast`, 944 tests, about 15 s; all pass at
19c4c6b). No other crate depends on `gotoes-postgres`, so no other crate's
tests can refuse a variant of the store. Served-fixture variants were also
run with `-E 'test(/served_kit_tests/)'`.

The slice changes no library code. What it adds is test coverage of the
PostgreSQL store: `assert_all_stores` on the store embedded and through the
server, the kit's suites on `RunningClock`, the served factory, and five
ported Go stream ordering cases in `live_tests/ordering_tests.rs`. The
variants below are wrong versions of the store that those runs ought to
refuse, and wrong versions of the new fixtures.

## Variant that passed: class (a)

### P1b: the reader takes no rows from an advance that stopped below a held sequence

```diff
--- a/crates/gotoes-postgres/src/store/reader.rs
+++ b/crates/gotoes-postgres/src/store/reader.rs
@@ -86,6 +86,9 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
                 .advance_watermark(from, Some(&self.hole_recorder()))
                 .await;
             let reached = advanced.advance.watermark;
+            if advanced.advance.unfilled.is_some() && advanced.failure.is_none() {
+                return Ok(());
+            }
             if reached > from {
                 self.take_rows(reader, from, reached).await?;
             }
```

Result: **all 944 tests pass**, including the slice's port of Go's
`runPartialProgressCases`,
`live_tests::ordering_tests::given_events_below_a_held_sequence_then_a_live_reader_delivers_them_before_it_waits`.

A variant P1 that only skips `take_rows` when `unfilled` is set (the reader
then loops on the same advance until the hold ends) passed all 944 tests
too.

Why the ported test does not refuse it: in Rust the reader always gets
notifications. Each append in the test (`first`, `second`, the hold,
`later`) wakes the reader on its own, so the reader is already at `second`
before the hold begins. The held sequence is then directly above the
watermark, where the advance waits in its fill. The test never reaches the
state it is named for, in which one advance finds committed rows, then a
held sequence that a fill without waiting cannot take, then a committed row
above it. Go runs the live mode with `DisableNotifications: true`
(`stream_ordering_progress_cases.go:16`), so Go's polling reader meets
`first`, `second`, the hold and `later` in one advance. That is the case Go
checks. TIDY "2026-12-10, slice E9" item 7 records that the Rust port runs
"once with notifications", but not that this takes away what the case checks.

Class (a). Holding back a partial advance until it can finish is a plausible
mistake ("publish only a complete advance"). An application meets it
whenever the reader catches up over several commits in one advance with a
slow transaction among them: a burst of appends, a missed notification, a
listener that is reconnecting, or polling. Live streams then deliver nothing
below the held sequence until its transaction ends. That breaks Go's
contract "delivers them before waiting for the held one".

Tests needed (either one refuses P1 and P1b, and both pass at 19c4c6b; each
ran five times on the unchanged store and passed every time, and failed
every time on P1b). Both were written and run in the scratch worktree only.

1. A live port that reaches the state without turning notifications off:
   `first` and `second` are inserted in one open transaction, then the hold
   is taken, then `later` is appended, then the first transaction commits.
   The reader's one advance now meets 1 and 2 committed, 3 held and 4
   committed. In `live_tests/ordering_tests.rs`:

   ```rust
   let table = LiveTable::started().await;
   let below = crate::database_tests::connect().await;
   below.batch_execute("BEGIN").await.expect("begin");
   // INSERT ... RETURNING seq, as read_tests::hold does, for "first" and "second"
   let held = hold(&table.table, "held", "delivery-1").await;
   let later = table.append("later").await;
   below.batch_execute("COMMIT").await.expect("commit below");
   let mut stream = table.stream(Vec::new(), Start::Beginning).await;
   // first (1) and second (2) each within WINDOW, then quiet, then
   // held.commit(), then held and later, as the ported case does
   ```

2. A reader-step test in `reader_step_tests.rs`: two rows, a hold, one row.
   It joins `store.advance_to_tip(&reader)` with a check that the watermark
   reaches 2 and the buffer holds 2 entries within 1 s while the hold is
   open, then rolls the hold back, and asserts that the advance ends at
   watermark 4.

## Variants refused

| ID | Wrong implementation | Refused by |
|----|----------------------|------------|
| W1 | `sequence_exists_query`: `WHERE seq <= $1` (a wait for any sequence returns once a lower row exists) | `kit_tests::given_the_tests_of_every_store_...` (new), `served_kit_tests::given_the_tests_of_every_store_...` (new), `basic_tests::given_an_appended_sequence_then_the_wait_returns_...`, `read_sql::tests::...gos_text` |
| W2 | `wait_until_visible`: past its deadline returns `Ok(())` in place of `Timeout` | `public_store_tests::given_a_sequence_never_appended_...`, two `seam_tests` (the new `TestWaitForSequence` port cannot see it: its own 100 ms deadline ends first, as in Go) |
| T1+T2 | Time start exclusive: `created > from` in `query_match` and in the SQL | `kit_tests::given_the_start_position_contract_...`, `selection_tests`, `stream_tests`, unit tests. The `RunningClock` drift does not hide it |
| R1 | Advance passes a sequence a fill without waiting could not take (`Ok(false) => self.watermark = missing`) | `contract_tests` (2), `seam_tests`, `reader_step_tests`, `deferred_start_tests` |
| G1 | The buffer takes internal rows (`proven_rows_query` without `EXCLUDE_INTERNAL_ROWS`) | `reader_step_tests` (2), `lifecycle_tests`, `erasure_tests::buffer_tests`, `read_sql` unit test. None of the new rollback cases refuse it: the stream's match leaves out the marker |
| LA1 | A live `AfterSeq` (resume) starts from now | `kit_tests::given_the_behind_consumer_contract_...`. The new resume case does not refuse it: at its open the watermark is exactly the resume sequence |
| SN1 | Open bound for `Now`/`LatestN`/`LatestOfSchemaType` is the highest sequence assigned, not the reader's watermark | 7 `live_tests` (start-rule, retry, checkpoint, not-ready) and a timeout in `close_tests` |
| PG1 | Historical page: a full batch ends the read (`events.len() > READ_BATCH_SIZE`) | `kit_tests::given_the_stream_ordering_contract_...` (the kit's 250-event case, which replaces the removed duplicate), `kit_tests::given_the_behind_consumer_contract_...`, `basic_tests::given_250_events_...`, `contract_tests::given_a_rolled_back_sequence_at_a_page_boundary_...` and 5 more |
| CU1 | `Postgres::caught_up` returns at once | `kit_tests::given_the_stream_ordering_contract_...`, `kit_tests::given_the_start_position_contract_...` |
| SF1 | `Served::close` does nothing | `served_kit_tests::given_the_store_lifecycle_contract_...` (its `should_panic` message is exact, so a different failure fails the test) |
| SF2 | `Served::start` does nothing and returns `Ok` | same test |

## Class (c) and fixture variants that passed

These change no result of the store and hide no defect of it under the
suites as they run now. None of them fails the slice. They are listed so
that the founder can see what the tests leave open.

- **RC1**, `RunningClock::now` returns `self.manual.now()`, without the real
  time elapsed. All tests pass. The store's wall time is then exactly the
  suite's clock, as it was before the slice, so this hides nothing. No
  test is needed.
- **RC2**, `RunningClock::instant` ignores moves of the suite's clock
  (`self.made + self.made.elapsed()`). All tests pass.
- **RC3**, `RunningClock::sleep_until` waits only on Tokio's timer (the
  `self.manual.sleep(left)` arm dropped). All tests pass.

  RC2 and RC3 make the doc comment's claim untrue: "A case that moves the
  suite's clock moves this one as far" (TIDY item 3). No case run on this
  store moves the suite's clock to end a wait of the store, so no result
  depends on it. Neither variant can hide a store defect: a sleep or
  deadline that no longer follows a move of the suite's clock can only make
  a case wait longer and fail on its deadline. A unit test of `RunningClock`
  would refuse both: advance the `ManualClock` by 1 s and check that
  `instant()` moved by at least 1 s, and that a pending 1 s `sleep` ends
  promptly after the advance.
- **SF4**, the served factory no longer stops the earlier servers from
  accepting connections (the `abort()` loop removed). All tests pass, and
  the run stayed under the cluster's connection limit with the seven served
  tests. TIDY item 4 says this leak once exhausted the 100 connections. It
  is a resource property of the fixture, not a check of the store.
- **SF5**, `Served::caught_up` and `Served::buffer` are never called. The
  served run has neither the stream ordering, start-position nor
  behind-consumer suite, the only users of those hooks. Any body passes.
  They hide nothing today; they become live when TIDY items 1 and 2 add
  those suites through the server.
- **SF3** (reasoned, not run): `Served::served` returns the newest store
  whatever the client's base URL. Every kit case makes one store, so it
  behaves the same as the original. A test would need a case that makes
  two stores.

## Not tried

- A variant of the four-reader rollback case that wakes only one waiting
  stream. The streams wait on a `watch` channel, which always wakes every
  receiver. Waking one would take a rewrite of the wake path, not a
  careless edit.
- A variant of the case "a live reader already waiting inside Next, an
  earlier sequence in flight" that orders differently. The only way to put
  the later event first is to pass the held sequence (R1, SN1), and other
  tests refuse those.
