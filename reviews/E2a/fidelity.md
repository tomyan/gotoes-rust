Commit: 7f45a380138ba241a5b80a6cf7eab677f07e8049
Verdict: pass

# Fidelity review of slice E2a, second confirm round

Reviewed: branch `slice-E2a-main` at `7f45a38` (`git diff a408631 7f45a38`), against Go `gotoesdev/gotoes` at `d9c89c7` and lib/pq v1.10.9 (`/root/go/pkg/mod/github.com/lib/pq@v1.10.9`, the version in Go's `go.mod`).
Tests run: `cargo nextest run -p gotoes-postgres append`, three times, each under `timeout 180`: 95 passed each time, in 3.5 to 4.0 s. That is the 90 tests of `cf8de7c` plus the 5 added here.

## The point of the `cf8de7c` report

Fixed. The false claim that lib/pq sends parse to sync in one message is gone from all three places that made it:
- the module doc of `append.rs`;
- the doc of `query_append_statement`;
- the MAPPING `Store.appendBatch` row.

Each now says that the Rust append sends one message, and that lib/pq sends the parse, waits for its reply, and then sends the bind and execute. Both use the unnamed statement.

The difference between Go's cancel and the Rust drop is now recorded in four places:
- the module doc;
- the comment of `drop_tests::given_an_append_dropped_while_its_statement_waits_to_be_parsed_then_it_is_stored_when_the_lock_goes`;
- the MAPPING row;
- TIDY item 10.

Each says that a Go call whose context ends while the parse waits, or while the statement runs, is cancelled and stores nothing, and that a Rust append dropped at either point may store the event. Each points to the E2c `withContextError` row and `PLAN.md` section 8. TIDY item 10 gives the choice to the founder. The replaced test therefore differs from Go's behaviour, and the difference is recorded where it differs.

## lib/pq citations

| Citation | Check |
|---|---|
| `conn.go:830-849` | True. `prepareTo` writes Parse with the statement name (`""` from `query`), then Describe and Sync, sends them, and reads ParseComplete, the descriptions and ReadyForQuery before it returns. |
| `conn.go:916-917` | True. With no `binary_parameters` (there is no such text in the Go repository), `query` calls `cn.prepareTo(query, "")` and then `st.exec(args)`. `exec` (1425 to 1465) sends Bind, Execute and Sync. |
| `watchCancel`, SQLSTATE 57014 | True. `conn_go18.go` 102 to 139: when the context ends, `watchCancel` marks the connection bad and calls `cn.cancel`, which sends a cancel request. The server ends the running command with `query_canceled` (57014), so an autocommit statement is rolled back. |

## New tests in `7f45a38`

| Rust test | Go test | Check against Go at `d9c89c7` |
|---|---|---|
| `classify_tests::given_a_check_constraint_that_refuses_the_event_then_it_fails_as_the_statement` | none | Supported. `sequenceTaken` returns at once for a code other than 23505. `isUniqueConstraintViolation` is false for a `*pq.Error` with 23514. So `statementFailure` returns `append statement: %w`. The message is the server's, without lib/pq's `pq: ` prefix, as MAPPING's `cause_text` row records. |
| `classify_tests::given_a_unique_violation_naming_no_constraint_then_it_is_not_a_taken_sequence` | none | Supported. For 23505, `sequenceTaken` reads the primary key's name, and the empty `Constraint` is not equal to it, so the error is not a taken sequence and is not retried. `isUniqueConstraintViolation` is true. No key of the batch is stored, so the error is `event key conflicted but no stored event under the batch's keys could be read: %w`, the text asserted. |
| `unnamed_tests.rs` (3 tests): the identity sequence read, the primary key read and the notification run with no prepared statement on the session | none | Supported. lib/pq runs every query with arguments as the unnamed statement (`prepareTo(query, "")`), and Go's `primaryKeyName`, `identitySequenceName` and `notifyCommitted` all pass arguments. |

## Go tests and their status

The table in the `cf8de7c` report (committed in `a408631`) stands unchanged. `7f45a38` changes no ported test and no deferral row except the `Store.appendBatch` text above. In summary:
- Ported: every test of `append_statement_order_test.go` (2), `append_statement_duplicate_test.go` (3), `append_statement_race_test.go` (1), `append_statement_as_written_test.go` (1) and `idempotency_conflict_test.go` (4).
- Ported: the bound-value half of `append_statement_sql_test.go`.
- Ported: the first four tests of `append_sequence_retry_test.go`.
- Ported: the database halves of the `AddEvent` and `AddEventBatch` tests of `notification_channel_test.go` and `notify_failure_test.go`.
- Ported: the empty-batch test and the three batch tests of `append_get_by_seq_test.go` (the citations were checked in the previous round).
- Not applicable, each with a MAPPING row whose reason is true: the cache, shape and pool tests (E2b); the snapshot, validation, `GetEventBySeq`, origin and context-error tests and the Warn logs (E2c); the live stream (E5); the catalogue-cancel and hold-window tests (E8).

Nothing is missing and nothing is weakened.

## Rust tests that assert behaviour no Go test asserts

Each Rust test added in this slice and in this round that has no Go test was checked against the Go source. The behaviour each asserts is supported by that source, by lib/pq v1.10.9, or by `PLAN.md` section 8 for the dropped futures. The one difference from Go, a dropped append that may still store its event, is recorded as described above.
