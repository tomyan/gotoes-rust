Commit: 2df74e17a6a6dc95cff819d2095bb4dbdf678f3c
Verdict: pass

# Fidelity review, slice SQ5

Base 1a7382a54adb475fbca77c8f2aa499d368efa545; Go reference gotoesdev/gotoes
main 8fb72a140c0208210129ad3ceffb2b3e501fd09d (/home/user/gotoes).

This review covers the whole slice diff 1a7382a5..2df74e17. The previous
review passed 98a305f4. Since then, one commit (2df74e17) changes code: it
adds two tests and one constant and one helper to
`crates/gotoes-sqlite/src/open/tests/lock_tests.rs`, and one paragraph to
`TIDY.md`. The commits after 2df74e17 change only `reviews/` and `TIDY.md`.

The slice changes no library behaviour. `lib.rs`, `open.rs` and `traits.rs`
change only in documentation. No Rust test is removed or loosened: the only
lines the diff removes from `crates/` are doc comments.

## Go tests that bear on the behaviour the slice touches

| Go test | What it checks | Status |
|---|---|---|
| (none) a store statement waiting on another connection's lock up to a busy timeout, once | Go has no SQLite store, so no Go test exists | not applicable: Go has no SQLite store (MAPPING.md Area Q; decision 96; busy timeout decision 115 (a)) |
| (none) an open of the file refused after the busy timeout | Go has no SQLite store | not applicable: same reason as the row above |
| (none) an append through the server refused 500 on a storage failure | No Go eventserver test makes `AddEvent` fail. Go's source answers 500 (`internal/eventserver/server.go:109`) | no Go test to port. Earlier slices' tests already cover it (`crates/gotoes-server/tests/errors/stand_in.rs`, `src/routes/error_body_detail_tests.rs`), and SQ5 changes neither |
| `TestServer_WaitForSequence_Timeout` (`internal/eventserver/server_test.go`) | 500 on a wait failure | out of scope for SQ5: the slice does not touch the wait route |
| `TestQueryEvents_GivenTheLatestSequenceCannotBeRead_...` (`latest_sequence_error_test.go`) | 500 on a failed latest-sequence read | out of scope for SQ5: the slice does not touch the query route |
| `postgresstore` lock-timeout tests (`shared_reader_retry_test.go`, `shared_reader_callback_test.go`, `reader_error_class_test.go` 55P03 rows, `gap_fill_hold_test.go`, `routing_replica_advance_test.go`, `counting_driver_test.go`, `erasure_run_failure_test.go`) | PostgreSQL `lock_timeout` and SQLSTATE 55P03 | out of scope for SQ5: these are PostgreSQL store tests (Area P). No approved row gives them a SQLite counterpart, and SQ5 changes no store code |

Nothing is missing or weakened.

## Rust tests added by the slice, and what supports them

No Go test or Go source supports any of these tests, because Go has no
SQLite store. Each one says so: `tests/served/locked.rs` in its module
comment ("No Go test: Go has no `SQLite` store."), and the two new tests
through the module comment of `lock_tests.rs` ("Not in Go, which has no
`SQLite` store."). What they assert comes from approved Rust-only rows.
I report them as the brief asks. They are not fidelity failures.

- `tests/served/locked.rs`,
  `given_another_connections_write_lock_when_appended_through_the_server_then_refused_after_the_busy_timeout`
  (unchanged since 98a305f4). It expects 500, kind `internal`, with the
  message `sqlite: database is locked`. The 500 is Go's status
  (`server.go:109`). The kind and the message come from the Rust server's
  existing `store_error_body` (`PROTOCOL.md` section 10). The 900 ms to 5 s
  bound on the wait comes from decision 115 (a) and the `SqliteStore` row.
  After the lock is released, the next append is stored as sequence 2.
- `lock_tests.rs`,
  `given_another_connection_releasing_its_lock_after_the_timeout_when_appended_then_storage`
  (new). Another connection takes the lock, and a thread of its own
  releases it after 1.5 s. The append must fail with `Error::Storage`, and
  the next append is then stored as sequence 1. This follows from decision
  115 (a), which sets a busy timeout of 1 s that the statement waits out
  once, and from the traits row, under which a failed append gives no
  sequence. It adds an assertion and weakens none.
- `lock_tests.rs`,
  `given_another_connection_releasing_its_lock_after_the_timeout_when_opened_then_storage`
  (new). The same set-up, but for `SqliteStore::open`: the open must fail
  with `OpenError::Storage`, and the next open then succeeds. This follows
  from the same decision and from the `OpenError` row.

## Run

I ran the tests in a scratch worktree at 2df74e17, with its own
`CARGO_TARGET_DIR`:

- `cargo test -p gotoes-sqlite --lib lock_tests`: 11 passed, in 1.51 s;
- `cargo test -p gotoes-sqlite --test served locked`: 1 passed, in 1.01 s.

I removed the worktree and its target directory afterwards.
