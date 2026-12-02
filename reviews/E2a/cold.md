Commit: 7f45a380138ba241a5b80a6cf7eab677f07e8049
Verdict: pass

Cold second confirm review of slice E2a at 7f45a38 (on a408631, which
holds the cf8de7c reviews), against Go gotoesdev/gotoes d9c89c7 and
lib/pq v1.10.9.

Gate: `timeout 300 scripts/check full` exited 0 ("full gate passed";
874 tests started).

## Earlier findings

### Round 1, finding 1 (named prepared statement left after a drop): still fixed

7f45a38 does not change the library calls. Every statement is still
unnamed (`query_typed`, `query_typed_one`, `query_typed_opt`,
`execute_typed`). The drop tests still check `pg_prepared_statements`.

### Confirm 1, finding 1 (the false claim about lib/pq, and an unrecorded difference): fixed

- `append.rs:15-29` and `:160-163` now say what lib/pq v1.10.9 does: it
  sends the parse, waits for its reply, and only then sends the bind and
  execute (`conn.go:830-849`, `:916-917`). They contrast that with the
  single message sent here.
- The cancel-versus-drop difference is now recorded in four places:
  - the module documentation (`append.rs`);
  - the comment on `drop_tests.rs:238-247`;
  - the `Store.appendBatch` row of `MAPPING.md` (line 381);
  - `TIDY.md`, slice E2a, item 10.

  Each says that a Go call cancelled while the parse waits or while the
  statement runs is cancelled with 57014, while a dropped Rust append runs
  to its end. Each refers the choice to the founder with
  `withContextError` in E2c.
- TIDY item 10 names the two ways out (a cancel token in E2c, or named
  statements and what they cost). Both are true of tokio-postgres 0.7.18.
  `query_typed` sends Parse(""), Bind, Describe, Execute and Sync together
  (`src/query.rs:62-118`), and `prepare` always makes a named statement.

## New in 7f45a38 (no finding)

- `unnamed_tests.rs`:
  - The tests shadow `pg_get_serial_sequence`, `to_regclass` and
    `pg_notify` through the search path, in the same way as the drop
    tests. The shadow records `pg_prepared_statements` while the
    statement runs.
  - `pg_prepared_statements` lists only named statements. Under the
    round-1 code (`query_one`, `query_opt`, `execute`, which prepare a
    named `s<N>`), the record would hold that name and the assertion would
    fail. So the tests check what they say.
  - The emptiness check is guarded: `assert_called_unnamed` first asserts
    that the function was called.
- `drop_tests.rs:16-20`: the identity sequence read, the primary key read
  and the notification cannot be held in their parse. That holds: they
  name no user table, and their parse takes no lock that another session
  can hold in the ordinary course.
- `classify_tests.rs`, CHECK refusal (23514) is "append statement: ..."
  and not classified further. This matches Go:
  - `sequenceTaken` returns for any code other than 23505;
  - `statementFailure` then returns "append statement: %w" because
    `isUniqueConstraintViolation` is false (`append_statement.go:182-191`).
- `classify_tests.rs`, 23505 raised by a trigger with no constraint name.
  This also matches Go:
  - the empty name is not the primary key's, so the sequence is not taken;
  - no stored row is found;
  - the text is Go's at `append_statement.go:202`.

  The cause is printed without the `pq: ` prefix. That is the recorded
  `cause_text` row of `MAPPING.md` (line 333).
- `MAPPING.md` and `TIDY.md` change only as described above. No public
  item, `#[expect]`, dependency or library behaviour changed.

## Note (not a finding)

- The new texts say that a Go call cancelled while its statement runs
  "stores nothing". lib/pq's cancel request is sent asynchronously, so an
  autocommit statement that finishes before the server acts on the
  cancel is still stored. The texts describe the case where the cancel
  arrives in time, and the difference they record stands either way. It
  could say "normally stores nothing" when E2c settles the store's
  cancellation.
