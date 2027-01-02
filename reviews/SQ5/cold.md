Commit: 98a305f4cac649d2624c6ac952301aa2807a9bff
Verdict: pass

Cold review of slice SQ5, confirm pass. Base 1a7382a54adb475fbca77c8f2aa499d368efa545; Go reference main 8fb72a1 (Go has no SQLite store; the behaviour is settled by founder decision 115 (a) and by the lead's ruling recorded in TIDY "2027-01-02, slice SQ5"). The first pass was at 541b2abf (fail, two findings).

Gate: `scripts/check full` in a scratch worktree at 98a305f4, with its own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4` and `npm ci` run first, exited 0 ("full gate passed"). The worktree has been removed.

Earlier findings, checked against 98a305f4:

1. `block_in_place` panics inside a `LocalSet` or under an entered multi-thread handle: resolved. `crates/gotoes-sqlite/src/runtime.rs` is gone, and `git diff 1a7382a5 98a305f4 -- crates/` touches no code in `src/`, only documentation (`lib.rs`, `open.rs`, `traits.rs`). No `block_in_place` is left in the workspace. The store's calls behave as they did at the base, and the statements the finding called untrue (the doc on `blocking`, `OpenOptions::open`, `traits.rs`, TIDY point 2) have been removed or rewritten. TIDY SQ5 point 2 now describes the attempt and its revert.
2. `start` and `close` block behind an erasure run, against TIDY's claim: resolved by withdrawal. `lifecycle.rs` is unchanged from the base, and TIDY no longer claims that every entry point is covered. The new crate docs ("Runtimes", `lib.rs`) say that a call waiting for the store's lock behind such a wait also holds its thread, and that is true of `start` and `close` (plain `Mutex::lock`). The doc on `close` ("the wait is for the store's lock, which the run holds") is true.

This pass:

- No public item changes. There are no new or changed `pub` items. The MAPPING.md change is one sentence added to the Notes of the `SqliteStore` traits row, stated to change nothing promised, and it matches the code: the store runs SQLite under its lock on the polling thread (`traits.rs` already says each future other than `append_event_from_snapshot`'s completes at its first poll). There are no new dependencies and no changes to `Cargo.lock`. No `#[allow]` or `#[expect]` was added, and no test is skipped or loosened. `tests/served/shutdown.rs` is as SQ4 left it, as TIDY point 2 says.
- The docs say nothing I found untrue:
  - The "1 s" wait matches `open.rs:236` `BUSY_TIMEOUT` and decision 115 (a).
  - On the runtime's driver, "may not be polled until the wait ends, if no other worker is polling them" is hedged, and it fits Tokio's multi-thread scheduler. Only one worker parks on the driver at a time; a worker that has left it to run the store's call does not hand it on.
  - "its other tasks wait" is as precise as Tokio's own documentation on blocking a worker. Tasks in that worker's run queue can be stolen by a woken worker, but its LIFO slot cannot.
  - The link `[OpenOptions::open]` resolves (the gate's doc build passed).
- TIDY claims checked:
  - The SQ4 point (d) text is kept, with "Done by slice SQ5" appended.
  - `HELD` is 100 ms in `tests/served/shutdown.rs:34`.
  - The "under 9 ms" checkpoint figure is TIDY line 2104 (SQ3: 8.6 to 8.9 ms).
  - `SHORTEST_WAIT` (900 ms) and the 5 s rusqlite timeout match `src/open/tests/lock_tests.rs:15,19`, and rusqlite's `Connection::open` does set a 5 s busy timeout.
  - The count of "about 112" `ready_now` calls is plausible once the memory store's test files compiled in through `#[path]` are counted. I count 17 call sites in `gotoes-sqlite`'s own files. The figure is context for the founder and changes nothing.
  - Point 4 records option (A) (`spawn_blocking` or a thread of the store's own) as the fix if several processes per file are ever supported, as the lead instructed.
- The new test, `tests/served/locked.rs`: the wait is measured with `std::time::Instant`, not the runtime's clock, and asserted to be at least 900 ms and under 5 s, so an early refusal (SQ4's apparent defect) fails it. It is bounded by `tokio::time::timeout` at 5 s, with nextest's 10 s as the outer deadline, and the sources of both numbers are in the code. The refusal's status (500), kind (`internal`) and message (`sqlite: database is locked`) are asserted, and an append after the release is stored at seq 2. I ran it 8 times: 8 passed, each in 1.01 s.

Findings

None.
