Commit: 7ab369da35f5445ace1a4b35ad5f4a8a460bc0e5
Verdict: fail

Cold review of slice T17 (`gotoes-postgres` tidy), base 8f08b83, Go reference d9c89c7.

`CARGO_BUILD_JOBS=4 scripts/check full` on this commit: exit 0 (2500 tests run, 2500 passed).

## What was checked and holds

- Library diff: the only changes are moves, doc comments, the core's constructor, and `Store::timestamp`.
  - `postgres_store/builder.rs` is the old `store/construct.rs:44-182` word for word. The one difference is in `build`, which now makes `Connector::new(self.config, self.tls)` and calls `Store::from_connector`. Before, `from_source` made that same `Connector`, so the store built is the same.
  - `Connector::new` is now bound by `WithTls<T>: Connect + 'static` (`connector.rs:96-98`). That is the same set of bounds as the `impl Connect for WithTls<T>` (`connector.rs:46-51`); `'static` was in the old bound as well.
  - `Store::timestamp` (`store/read.rs:62-64`) calls `Timestamp::read`, which reads `now()` and `instant()` as the removed code did (`reader_problem.rs:50-55`).
- The ten core doc comments that were removed each have their full text on the public method (`postgres_store.rs:89-228`), and each core method now points to it.
  - The new module comment in `store/traits.rs:1-8` matches the code: a live query is refused before `start` and after `close`, and `createLiveStream` is at `postgresstore/store.go:262`.
- Public surface:
  - `public-items.txt` is unchanged.
  - `public-surface.txt` changes only in file paths, plus the `pub use` lines that now re-export `PostgresStoreBuilder` from `postgres_store`; the public path `gotoes_postgres::PostgresStoreBuilder` is kept.
  - The docs, examples, bounds, `#[must_use]` and `#[expect]` of the moved items are unchanged.
  - `MAPPING.md` changes only in the prose path at line 870.
- Tests: 828 test attributes before and 829 after. The one new test is `reader_problem::tests::given_a_manual_clock_then_both_readings_are_the_clocks_own`. No test name was removed.
  - No assertion was removed or loosened. `ulid_millis` was replaced by `ulid::Ulid::timestamp_ms` with the same comparison. The drop tests still assert the waiting statement's text, now found by the append session's pid.
  - `backend_pid` reads the pid of `AppendTable::client`, which `spawn_append` uses through `appender()`. It reads it with a simple query, so `prepared_statements` is not affected.
  - The new unit test does refuse a `Timestamp::read` that reads `Instant::now()`, because the `ManualClock` has been moved forward 90 s.
- TIDY T17 item 3 is correct. Before, the slow-relay cancel test added `127.0.0.1:port` after the cluster's Unix socket, so its connections went to the socket. Through `relayed_config` they now go through the relay. This makes the test check more, not less.
- Commit kinds follow `FACTORY.md` lines 59-67:
  - each `refactor:` changes no test file except renames and imports (the `query_stream` move);
  - the two `test:` commits change only `*_tests.rs` and `tests.rs` files;
  - `factory:` changes only `FACTORY.md` and `.claude/`;
  - `docs:` changes only `TIDY.md`.
  - `from_connector` was added beside `from_source` in efb3c13, the tests moved to it in 6d5a431, and `from_source` was removed in 0b3c2e3. The order is sound.

## Findings

1. **TIDY.md, "2026-12-08, slice T17", introduction: "Every item is the lead's." is false.**
   - Item 7 of the same section is marked "(founder, low; finding 127)".
   - So is the exception in the rewritten factoring-review entry 5 ("`gotoes-memorystore`'s decoder ... (founder, low; left)").
   - This is a statement in the slice's record that is not true. Fix: say every item but 7 is the lead's.

2. **`database_tests.rs:118-128` (`relayed_config`) sets no `connect_timeout`; low severity, test code only.**
   - `cancel_tests.rs:274-275` now builds its pool from `relayed_config`.
   - Before, it cloned `cluster_config()`, which carries `CONNECT_DEADLINE` (5 s, `database_tests.rs:66`).
   - So a connection through the relay has no deadline of its own. `POOL_WAIT` does not cover it: deadpool's `wait_timeout` bounds the wait for a free slot, not the creation of a connection. The only bound left is nextest's 10 s kill.
   - The two configurations `relayed_config` replaced (`watermark_read_tests.rs`, `reader_tests.rs`) had no connect timeout either, so the shared helper kept the weaker form. CLAUDE.md: "Every wait has a deadline".
   - Fix: add `.connect_timeout(CONNECT_DEADLINE)` in `relayed_config`.
   - This does not change library behaviour or the public API.

## Notes (not findings)

- `FACTORY.md:115` says the expectation is "on a `mod` line". The attribute is written on the lines above the `mod` line, as the `lib.rs` code shows. The wording is loose but does not mislead.
- I did not rerun the mutant run behind TIDY "2026-12-07, slice E6" item 16's claim that "twelve started-store tests ... fail". I checked only, by reading the code, that the new unit test refuses that mutant.
