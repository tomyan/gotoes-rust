Commit: 07bcfe8e6cf9d67910566778fbd4ea8028e0a24c
Verdict: fail

Cold review of slice T26, `git diff 0de3613e 07bcfe8e`. Go reference
`8fb72a1` (Go has no Durable Object store; the one Go-derived behaviour the
slice tests, the listener's connect time, was checked against `pq`'s
listener as `postgresstore/notification_listener.go:65` uses it, where the
next reconnect time is taken once `connect()` has returned, after the
handshake: the new L6 test agrees).

Gate: `scripts/check full` in a scratch worktree of 07bcfe8e with its own
`CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`, `node_modules` symlinked: exit 0
("full gate passed"; the workers stage ran 25 listed calls at the check
stage and the arm, record, write and reopen stages, `alarm-refused` among
them). Variant spot check: N16 (the next expiry read before the erasure)
applied to `run` in `store.rs` fails three tests of `store/run_tests.rs`, as
`TIDY.md` says. Worktree and target directory removed.

Public surface: the only public change is the removal of the
`#[expect(clippy::manual_async_fn)]` on `DurableObjectStore::run_alarm`
(`public-surface.txt`), now unneeded since the body calls an `async fn`;
its signature is unchanged. The `gotoes::Instant` row in `MAPPING.md` is
byte-for-byte the row approved in `reviews/T26/rows.md` at 4532e69. No
findings under items 3 and 4.

## Findings

1. **The version check can refuse a tool whose version it has not finished
   reading (`scripts/workers-check.mjs:89`, `:110-123`).** `requireTool` now
   races `exited`, which `spawnTracked` resolves on the child's `"exit"`
   event (`:89`), and then tests `output.includes(expected)` (`:120`) on
   what the `"data"` handlers have collected so far. Node documents that
   when `"exit"` fires the child's stdio streams may still be open, so the
   last (or only) chunk of `--version`'s output can arrive after the
   promise resolves; the check then throws "worker-build 0.10.0 is needed"
   or "wrangler 4.177.0 is needed" for a correctly installed tool. The
   `spawnSync` it replaces returned only once the output was read in full,
   so this is a change of the gate's behaviour introduced here (a
   possible spurious failure, not a silent pass). Waiting for `"close"`
   (which fires after the streams end) before testing the output, for this
   call, would remove the race; the deadline kill is unaffected.

2. **The corrected `.cargo/mutants.toml` comment still says something
   untrue (`.cargo/mutants.toml:10-13`).** Finding 189 asked for this
   comment to be corrected. It now says this crate's tests "run only the
   two test modules declared inside common/ (append/tests.rs and
   database/tests.rs) and this crate's own settings of it
   (table_names_tests.rs), not the reads, appends and erasure the SQLite
   store's tests run". Other tests of the crate run `common/` code too:
   `store/run_tests.rs` (new in this slice) runs `common::erase_expired_at`
   on a fake database, which reads due rows through `common::sql::due` and
   decodes each with `common::sql::row::read`, and deletes them, so the
   erasure is run; `table_names_tests.rs` runs `sql::insert`, the reads
   (`oldest`, `newest`, `boundary`) and `prepare`; `store/tests.rs` runs
   `Columns` and `row::at` through `earliest_expiry`; `stream/tests.rs` runs
   `SharedStream`; `binding/tests.rs` runs `Columns` and `Unreadable`
   (`git grep 'common::' crates/gotoes-durableobject/src` at 07bcfe8e). The
   exclusion's reason still holds (those tests do not cover `common/`'s
   code as `gotoes-sqlite`'s do), but the list of what runs it is wrong.
   `FACTORY.md`'s "Mutation gate" paragraph, (a), says the crate's tests
   "do not run the code", which was left as it was and is now further from
   true.

## Checked, no finding

- Factoring findings 177 to 182, 186, 187, 189: the `event_columns!` macro
  gives the same statement texts as before for `INSERT`, `COLUMNS` and
  `EVENT_COLUMNS` (line continuations checked); `sql::storage` gives the same
  detail as the two copies it replaces; `sql::accepted` is the closure the
  three call sites had; the `common/` docs now say what the code does.
- `earliest_expiry` through `row::at` at offset 0: the same instant for
  in-range rows; the refusal of nanoseconds outside 0 to 999,999,999 is the
  change finding 177 names and is recorded in `TIDY.md` ("2027-01-01, slice
  T26", item 2); the `Storage` prefix the tests check is kept. The SQLite
  store is unchanged in behaviour.
- `run` in `store.rs`: the same body as `run_alarm` had; `run_tests.rs`
  refuses N16, N2 (via `ask` cached state with the fired alarm deleted), N4
  and N17 as `TIDY.md` says.
- `table_names_tests.rs` reaches every statement constant and run-time
  statement in `common/sql*` and `EARLIEST_EXPIRY`.
- The Worker's `CHECKS` table and `list`: the runner's call order per stage
  matches the lists it replaces, with `alarm-refused` added; a missing or
  malformed list, an unknown stage, or no check at the stage `check` fails
  hard.
- `alarm-refused` requires the refusal as the code does it now and leaves
  the question of expiries past 2189 to the founder (`TIDY.md` T26 new
  entry 1), as item 2 of the definition asks.
- The L6 listener test and the proxy's `hold_replies`/`release_replies`
  (test code; the relay's wait ends with the test's runtime, as commented).
- The V11b kit test; the shared `fixture_tests::quote`.
