Commit: cf8de7c3d69056320c7d95ce8b42f19e0b953561
Verdict: fail

Cold confirm review of slice E2a at cf8de7c (rework of e1bf7e3, on main
e1d4614), against Go gotoesdev/gotoes d9c89c7 and lib/pq v1.10.9.

Gate: `timeout 300 scripts/check full` exited 0 ("full gate passed"; 869
tests started, including the new drop, drop-read and classify tests).

## Round-1 finding 1 (named prepared statement left after a drop): fixed and tested

- Every statement on the append path is now unnamed. `append.rs:178`
  uses `query_typed`. `catalogue.rs:46` uses `query_typed_one` and `:73`
  `query_typed_opt`. `failure.rs:50` uses `query_typed` and `notify.rs:40`
  `execute_typed`. A grep of `src/append.rs` and `src/append/` (outside
  the tests) finds no `prepare`, `query(`, `query_one(`, `query_opt(` or
  `execute(` left.
- tokio-postgres 0.7.18 `src/query.rs:62-118` (`query_typed`) and
  `:120-173` (`execute_typed`) write Parse(""), Bind, Describe, Execute
  and Sync into one buffer and send it as a single request. No named
  statement is created, so a drop leaves none. The one named statement
  `query_typed` can create is the typeinfo query in `get_type`, and only
  for a column type that is not built in. Every column the append reads
  is built in (int8, text, jsonb, name cast to text, and so on).
- The parameters are now declared `text`. lib/pq declares none, and the
  server infers them (`conn.go:836`, `b.int16(0)`). For these queries the
  two give the same result: `pg_get_serial_sequence(text, text)`,
  `to_regclass(text)` and `pg_notify(text, text)` take text, and the key
  columns are `TEXT` in Go's schema (`apply_schema_test.go:78-83`).
- Tests. `drop_tests.rs` and `drop_read_tests.rs` drop the future at
  each statement the append sends, and each test checks
  `pg_prepared_statements` through a simple query, which prepares
  nothing. The statements covered are the identity sequence read, the
  append statement waiting on a row lock and on ACCESS EXCLUSIVE, the
  primary key read, the stored-event read for a repeated key and after a
  duplicate key, and the notification. One test would have caught the
  round-1 defect: `given_an_append_dropped_while_its_statement_waits_to_be_parsed_...`
  (`drop_tests.rs:239`). There the parse itself waits on the table lock.
  Under the old `prepare_typed` the named statement would be left and no
  row stored, so both of its assertions would fail.
- The two comments the round-1 report named are corrected:
  `drop_tests.rs:1-15` and `drop_read_tests.rs:1-7`.

## Findings

### 1. The documentation says lib/pq sends parse, bind, execute and sync in one message. It does not. The behaviour that follows from the difference is recorded nowhere.

- `crates/gotoes-postgres/src/append.rs:15-17`: "its parse, bind,
  execute and sync go to the server in one message, as lib/pq sends a
  query with arguments". The same claim is at `append.rs:154-156`, on
  `query_append_statement`.
- lib/pq v1.10.9 sends a query with arguments in two round trips (Go's
  DSN does not set `binary_parameters`; a grep of the Go repository finds
  none):
  - `conn.go:916-917`: `cn.query` calls `cn.prepareTo(query, "")`, then
    `st.exec(args)`.
  - `conn.go:830-849`: `prepareTo` sends Parse(""), Describe and Sync,
    then waits for ParseComplete, the description and ReadyForQuery.
  - Only after that does `exec` send Bind, Execute and Sync.
  - `Exec`, which Go uses for `pg_notify` (`notification_channel.go:48`),
    does the same.
  
  The unnamed statement and "no prepared statement left" do match lib/pq.
  "In one message, as lib/pq" does not.
- The difference changes behaviour, and the false comparison hides it.
  - In Go, when an append's context ends while the parse waits on a lock
    (for example on ACCESS EXCLUSIVE), lib/pq sends a cancel request
    (`watchCancel`, `conn_go18.go`). The Bind and Execute were never sent,
    so nothing runs.
  - In Rust, a future dropped at that point leaves the whole statement
    queued on the server. It runs and commits once the lock goes, and
    `drop_tests.rs:239` asserts exactly that.
  - Before the rework, the prepare-first path ran nothing in that window.
    `PLAN.md` section 4 also describes `execute` as one that "prepares
    first, so a drop after one poll runs nothing".
  - The `Appender::append_batch` row of `MAPPING.md` (line 381) says only
    that "the statement sent before that await runs to its end on the
    server". It does not say that Go, cancelled at the same point, runs
    nothing. `PLAN.md` section 4 does accept that a dropped append "can be
    committed although its caller got no answer", but its stated reason
    is a drop after the statement is sent whole. This window is a new
    case that the rework adds.
- Fix: correct the two comments to say what lib/pq does. Record in
  `MAPPING.md` or `TIDY.md`, for the founder, that a drop while the parse
  waits now runs the statement where Go's cancellation runs none.
  `withContextError` and the store's cancellation are deferred to E2c,
  and the record should say so. tokio-postgres 0.7.18 offers no unnamed
  prepare-then-bind, so whether to keep this behaviour is not the port's
  to settle silently.

## Rest of the rework (no finding)

- MAPPING:
  - The `query_append_statement` row and the test rows match the code.
  - The rows for the three `append_get_by_seq_test.go` tests name the
    Rust tests that cover them, and those tests' comments name the Go
    tests.
  - The `pg_stat_activity` correction matches `await_lock_wait_in`.
  - The `withContextError` row defers it to E2c with a true reason: a
    dropped future returns no error.
  - The E8 row lists the drop points the tests actually cover.
- `classify_tests.rs`:
  - The closed-connection test, the 22P02 test on a table with no primary
    key, the both-keys-stored test, the three tests of a reference sent
    again and the renamed-primary-key test each follow the Go functions
    named (`statementFailure`, `sequenceTaken`, `inBatchDuplicateError`).
  - Every wait is bounded by `WAIT`.
- No public item added. No new `#[expect]` and no new dependency. No
  test-only behaviour in library code.
