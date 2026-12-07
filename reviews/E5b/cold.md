Commit: dc82ca8217a48a0581c9f8d4829113c31d25529e
Verdict: fail

This is the cold review of slice E5b, round 2. It confirms the round-1 finding (made at `80f82137fb5923fe754b25d94b865b32620140cf`, report committed at 7cee797) against dc82ca8, and reads all of `git diff 80f8213 dc82ca8`. Requirements: `PLAN.md` decisions 67 and 68. Rows: `MAPPING.md`, "The store on its pool alone (slice E5b)". Go reference: `gotoesdev/gotoes` at d9c89c7.

## Gate

- `scripts/check full` ran three times on dc82ca8, under the load of the other reviewers (load average 8). Each run exited 1 at the "tests" stage's 30 s limit, with tests the slice does not touch killed by SIGTERM at the limit:
  - 1631 of 2399 tests run (the `system::` and `schema_check::golden_tests` tests);
  - 1772 of 2399 run;
  - 2398 of 2399 passed, and the last, `gotoes-testkit contract::fault_tests::snapshot_append_refuses_a_lock`, was killed at 29.4 s.
- The full suite without the 30 s limit ran 2399 tests. 2398 passed; the one other, `gotoes idempotency::table_tests::..._share_2_of_6`, hit nextest's 10 s timeout. That is the same load-only timeout as round 1, and that test passed when run alone then.
- Doc tests, docs, feature forms, feature docs and dependencies each passed (exit 0).
- So no run of the gate passed for me. The caller reports a passing deep gate on the push. The suite now sits close to its budget, and this round adds a test that waits 2 s (finding 2).

## Round-1 finding

1. **The public stream's `Debug` wrote `StoreStream` (resolved).**
   - The core writes `debug_struct("QueryStream")` again (`src/query_stream.rs:214`), and the unit tests expect `QueryStream { .. }` again (`src/query_stream/tests.rs:64,83,97,105`).
   - `public_store_tests.rs:82` checks the public stream's text, `QueryStream { state: "reading" }`.
   - The store, which round 1 did not flag, now has a written `Debug` on the core. It writes `PostgresStore { parts: .. }` (`src/store.rs:52-60`), as the store wrote before the slice. The wrapper hands its `Debug` to the core (`src/postgres_store.rs:74-78`), with the bound `C: Debug` that row 954 states. `S: Debug` holds for `Pool`. `public_store_tests.rs:80` checks the text. `public-surface.txt` records the change.

## The rest of the change

- **The dropped-table test** (`live_tests/failure_tests.rs:73-75`) now checks that one `LISTEN` backend is open before the drop, as Go's `awaitListenOn` does. That makes the later check that the connection has closed meaningful.
- **The refused-fill test** (`public_store_tests.rs:155-181`) reaches the handler set by `with_warning_handler` through `PostgresStore::new` on a read-only connection. It expects exactly one `Warning::FillRefused`, which matches Go's `warnFillRefusedOnce`.
- **The snapshot test** (`public_store_tests.rs:186-210`) checks that the filters reach the stream that `build` is given.
- Neither test adds behaviour to the wrappers, and the wrappers are otherwise unchanged since round 1. Round 1's other checks still hold: the five kinds of pass-through, the bounds, the documentation, the removals and decision 68.

## Findings

2. **A comment states what the code does not do** (`src/database_tests/public_store_tests.rs:21`). It reads "The longest either test may take; each ends in milliseconds here." Neither half is true at dc82ca8:
   - The file now has four tests, not two.
   - `given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill` uses `DEADLINE` as a quiet window: `next_within(..).is_none()` at line 172 holds only after the full 2 s has passed. So that test always takes 2 s. Measured: 2.076 s, against about 0.06 s for each of the other three.
   - Fix: say what the constant is for in each use. It is the deadline for an item that must come, and the window in which none may come. Better, give the quiet window a constant of its own, with where its number came from (CLAUDE.md, "Every wait has a deadline, and the code says where the number came from"). A shorter window would also take 2 s less from a suite that is near its 30 s budget.

No other finding.
