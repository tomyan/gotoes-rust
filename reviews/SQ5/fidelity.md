Commit: 98a305f4cac649d2624c6ac952301aa2807a9bff
Verdict: pass

# Fidelity review, slice SQ5

Base 1a7382a54adb475fbca77c8f2aa499d368efa545; Go reference gotoesdev/gotoes
main 8fb72a140c0208210129ad3ceffb2b3e501fd09d (/home/user/gotoes).

The slice changes no library code. Against the base it adds one test
(`crates/gotoes-sqlite/tests/served/locked.rs`), adds a `mod locked;` line
to `tests/served/main.rs`, and changes documentation, one `MAPPING.md` note
and `TIDY.md`. No existing Rust test is removed or changed
(`git diff --name-status` base..commit: the only test file modified is
`tests/served/main.rs`, and only its module list and doc comment change).

## Go tests that bear on the behaviour the slice touches

| Go test | What it checks | Status |
|---|---|---|
| (none) a store statement waiting on another connection's lock up to a busy timeout | Go has no SQLite store; no Go test exists | not applicable: Go has no SQLite store (MAPPING.md Area Q; decision 96; busy timeout decision 115 (a)) |
| (none) an append through the server refused 500 on a storage failure | No Go eventserver test makes `AddEvent` fail. Go's source answers 500 (`internal/eventserver/server.go:109`, `writeError(w, http.StatusInternalServerError, "failed to add event: %v", err)`) | no Go test to port; the Rust behaviour (500, kind `internal`, message the error's text) is already covered by `crates/gotoes-server/tests/errors/stand_in.rs` and `src/routes/error_body_detail_tests.rs`, from earlier slices, and SQ5 changes neither |
| `TestServer_WaitForSequence_Timeout` (`internal/eventserver/server_test.go`) | 500 on a wait failure, not on an append | out of scope for SQ5 (the wait route; not touched) |
| `TestQueryEvents_GivenTheLatestSequenceCannotBeRead_...` (`latest_sequence_error_test.go`) | 500 on a failed latest-sequence read | out of scope for SQ5 (the query route; not touched) |
| `postgresstore/shared_reader_retry_test.go`, `shared_reader_callback_test.go`, `reader_error_class_test.go` (55P03 rows), `gap_fill_hold_test.go`, `routing_replica_advance_test.go`, `counting_driver_test.go` (`SET LOCAL lock_timeout`), `erasure_run_failure_test.go` (`awaitDeleteWaitingOnALock`) | PostgreSQL `lock_timeout` on the shared reader, gap-fill hold and erasure run; SQLSTATE 55P03 classification | out of scope for SQ5: PostgreSQL store behaviour (Area P), with no SQLite counterpart in the approved rows; SQ5 changes no code of either store |

Nothing is missing or weakened.

## The new Rust test

`locked::given_another_connections_write_lock_when_appended_through_the_server_then_refused_after_the_busy_timeout`

- Its module comment says "No Go test: Go has no `SQLite` store.", as
  CLAUDE.md asks of a test with no Go origin.
- What it asserts and where that is supported:
  - 500, kind `internal`, message `sqlite: database is locked`: the status
    is Go's (`server.go:109`); the kind and the message being the store
    error's text (with no Go `failed to add event: ` prefix) follow the
    Rust server's existing `store_error_body` (`PROTOCOL.md` section 10),
    which this slice does not change.
  - a wait of at least 900 ms and under 5 s: no Go test or Go source
    supports it (Go has no SQLite store); it rests on founder decision 115
    (a) (busy timeout 1 s) and the `SqliteStore` row in `MAPPING.md`, and
    matches the bounds of the existing `src/open/tests/lock_tests.rs`
    (slice SQ3). Reported as asked; not a fidelity failure, since the
    behaviour is of an approved Rust-only row.
  - after `ROLLBACK`, the next append is stored as sequence 2: follows from
    the traits row (the counter gives sequences; a failed append gives
    none).
- Run in a scratch worktree at the reviewed commit with its own
  `CARGO_TARGET_DIR`: 1 passed, finished in 1.01 s. The worktree and target
  directory were removed afterwards.
