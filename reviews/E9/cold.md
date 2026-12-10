Commit: 19c4c6b818a4e0d9205ef79caae5b466bcfd56db
Verdict: pass

Confirm pass. This review covers 19c4c6b, the diff from 1f9062f to
19c4c6b, and Go d9c89c7 (`/home/user/gotoes`).

Gate: `scripts/check full` exited 0 on the first run. The test stage
reported `Summary [27.306s] 2645 tests run: 2645 passed, 0 skipped`, and
the stage took 29 s in all. That is within the gate's 30 s limit. It is
above the brief's soft figure of about 26 s; the fidelity reviewer may have
been running tests at the same time.

## Earlier findings

1. **`RunningClock::sleep`'s statement: answered.**
   `crates/gotoes-postgres/src/database_tests/kit_tests.rs:81-85` now says
   three things:
   - a sleep ends once real time alone, or a move of the suite's clock
     alone, takes it past its end, and never before;
   - when only the two together take it there, it ends when real time
     alone would, up to `duration` late;
   - the suite's clock wakes a sleep only at a move past its whole end.

   This matches `sleep_until` (`kit_tests.rs:55-66`) and
   `ManualClock::advance` (`crates/gotoes-testkit/src/clock.rs:103-122`).
   TIDY.md "2026-12-10, slice E9" item 3 now says the same.

2. **The served factory's statements: answered, and the code changed.**
   `served_kit_tests.rs` now keeps every served store in a `Vec<Serving>`
   of a base URL, a `Weak<KitStore>` and the accept task:
   - `serve` drops entries whose store is gone, aborts the earlier accept
     tasks and records the new one (`served_kit_tests.rs:53-77`);
   - `served(client)` finds the store by the client's `base_url()`, and
     panics if there is none or the store is gone (`:79-90`);
   - `caught_up`, `buffer`, `start` and `close` pass their client to
     `served`, so each reaches the store its client reaches (`:105-127`).

   The comment at `:21-36` and TIDY.md item 4 now say the following:
   - the server's tasks hold the store;
   - stopping accepting leaves the earlier store reachable through its
     open connections, and the store is dropped once its client's
     connections close;
   - a second store's case would find the first server refusing only new
     connections.

   I checked this against axum 0.8, which serves each connection on a task
   of its own, and against `gotoes-client`'s pooled hyper-util client. It
   is true.

## New diff

- **`live_tests/ordering_tests.rs:161-281`: Go's five live and resume
  ordering cases, each checked against Go.**
  - `runResumeOrderingCases`, commits and rolls back
    (`internal/testutil/stream_ordering_history_cases.go:12-43`). Same
    steps: read "first" and close; hold; append "later"; resume after
    `first`; nothing is delivered; commit or roll back; then "held" (on
    commit) and "later".
  - `runConcurrentOrderingCases`, the live readers
    (`stream_ordering_concurrent_cases.go:18-44`). Four readers, the
    300 ms `orderingWindow` (Rust's `WINDOW`, `live_tests.rs:49`), roll
    back, and each reader reads "first" then "later".
  - The reader already waiting inside `Next` (`:46-62`). It uses the same
    150 ms `livePollWindow` and the same order of hold, append, wait and
    commit, and wants "held" then "later".
  - `runPartialProgressCases`, live (`stream_ordering_progress_cases.go:11-38`).
    "first" and "second" each arrive within 300 ms, nothing more is
    delivered while the sequence is held, then "held" and "later".

  Go runs the live cases with `DisableNotifications`, which has no Rust
  form (`PLAN.md` section 2). Running each once with notifications is
  recorded in MAPPING.md and TIDY.md item 7. A read error in a spawned
  reader panics, and the `JoinHandle`'s `expect` then fails the test, so
  no failure is swallowed.
- **MAPPING.md (around line 886), the historical-cases row.** It now names
  the kit's run of the page case and the five cases ported in this slice.
  It adds no public item.

## Findings

None.
