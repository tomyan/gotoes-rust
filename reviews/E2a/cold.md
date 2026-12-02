Commit: e1bf7e35055a4b807c5a5f3c63329e29fd77cef3
Verdict: fail

Cold review of slice E2a (c68b533, e1bf7e3 on e1d4614), against Go
gotoesdev/gotoes d9c89c7.

Gate: `scripts/check full` exited 0 on the first run (858 tests passed in
16.1 s; doc tests, docs and dependencies ok). No rerun was needed.

## Findings

### 1. An append dropped while a statement is being prepared leaves a named prepared statement on the connection. Nothing records this, and two comments say a drop leaves nothing behind.

- `crates/gotoes-postgres/src/append.rs:169` runs the append with
  `self.client.prepare_typed(&text.sql, &types)`. In tokio-postgres 0.7.18
  (`src/prepare.rs`, `prepare`), the client names the statement `s<N>` and
  sends Parse, Describe and Sync on the first poll. Only after every reply
  has arrived does it build the `Statement` whose `Drop` sends Close. If the
  future is dropped between the send and the last reply, the server still
  creates the statement and the client never closes it. It stays until
  the connection ends.
- The same happens for every other text query the append runs through the
  driver's implicit prepare: `catalogue.rs:221` (`query_one`), `:248`
  (`query_opt`), `failure.rs:49` (`query`) and `notify.rs:221`
  (`execute`).
- Go has no such leftover. lib/pq runs an unprepared query with arguments
  through the unnamed statement (`prepareTo(query, "")`), and the next
  Parse replaces it. Go's cached path (`append_statement_cache.go`) holds
  prepared statements on purpose and bounds them at 32. Here a dropped
  append adds one statement per drop and nothing bounds them. That matters
  once slice E2b puts the append on long-lived pooled connections.
- I checked this. In a scratch copy of the worktree (since deleted), I
  ended
  `given_an_append_dropped_while_its_statement_is_prepared_then_nothing_is_stored`
  (`database_tests/append_tests/drop_tests.rs:141`) by reading
  `pg_prepared_statements` on the append's own client. Apart from the
  probe's own statement, it held `s5` with the text
  `"\n\t\tWITH input(idx, id, owner, created..."`, which is the append
  statement from the dropped prepare.
- What the slice says instead:
  - `drop_tests.rs:10-12`: "The reads change nothing, so a drop at one
    leaves nothing to see".
  - `drop_tests.rs:136-139`: "The driver had sent only the prepare, so
    nothing ran".
  - `append.rs:15-20` and the `Appender::append_batch` row of
    `MAPPING.md`: "Dropping the future stops it at its next `await`".

  None of them names this leftover. `PLAN.md` section 4 ("Cancellation")
  requires "a test of what a drop at each await leaves behind". The test
  for the prepare await checks rows and identity values but not this.
- This is a behaviour difference from Go after a drop. The slice records
  it nowhere: not in MAPPING, not in TIDY E2a item 6. Either remove the
  leftover or record it as a difference for the founder, and correct the
  two comments.

## Checked and found consistent with Go (no finding)

- The retry: 5 attempts, a new `created` on each, and Go's exhaustion
  text with the details joined by "; " (`append.go:44-56`;
  `append.rs:85-98`).
- `runAppendStatement`'s order: empty batch, prepare and repeat check,
  sequence-name read, clock, statement (`append_statement.go:121-142`).
- `prepareBatch` and `inBatchDuplicateError`. The earlier positions are
  compared on the data with its markers. The repeat is compared with its
  earlier copy on the as-written form, at sequence 0
  (`append_statement.go:180-217`; `prepared.rs:234-274`;
  `failure.rs:76-98`).
- `readAppendResult`: range check before kind, the first `existing` row
  gives the duplicate, and the inserted-count check.
- `statementFailure`. A non-23505 error is "append statement". A 23505
  reads the primary key; a failed read gives the classify text; a
  violation on the primary key is a taken sequence, with the detail
  parsed as Go's regular expression does; any other 23505 gives the
  stored-row lookup in batch order, then "event key conflicted ..."
  (`append_statement.go:272-293`, `sequence_taken.go:339-355`;
  `failure.rs:105-182`).
- Catalogue reads: Go's queries byte for byte. A NULL or empty name is
  refused. A failed read is not kept; for the primary key, no rows gives
  the `sql.ErrNoRows` text. The difference that Go holds a mutex across
  the read is recorded (TIDY E2a 6.2).
- `notifyCommitted`: nothing is sent for an empty batch, one
  `pg_notify(channel, max)` is sent otherwise, and a failure leaves the
  append standing and is returned with the fields Go's warning names.
  The log is deferred to E2c, as recorded.
- `pq_timestamp` against lib/pq v1.10.9 `FormatTimestamp`: the year-≤0
  `AddDate` and " BC", 29 February, the zone sign from whole minutes,
  the extra seconds, and the trimmed fraction. Each is consistent and is
  checked against `golden/gen/pq_format_timestamp.go.txt`.
- The recorded differences in TIDY E2a items 2 to 7 are true as stated.
  I checked item 4 (the `isUniqueConstraintViolation` text fallback): the
  fallback cannot be reached by a Go server error, and the slice reports
  it rather than settling it silently. Item 7 is true too: Go compares
  the prepared data with markers.
- Public surface: no `pub` item added. `public-surface.txt` gains only
  derive and impl lines of crate-private types. No new dependency; tokio
  gains only its `sync` feature.
- `#[expect(dead_code)]` on `mod append` under `not(test)`: the reason
  holds, since only tests call it.
- No test-only behaviour in library code: the `now` argument is the
  recorded stand-in for the clock (design choice 6).
- Waits in the tests are all bounded by `WAIT` (5 s), whose source is
  stated (`append_tests.rs:31-36`). The race test's filler fails the
  test on an error, as Go's does.

## Notes (not findings)

- `withContextError` (`context_error.go`) has no row in `MAPPING.md`. It
  belongs with `AddEvent` and `AddEventBatch` (slice E2c), not this
  slice, but no row says so yet. `PLAN.md` section 8 lists it among the
  lib/pq workarounds whose guarantee needs restating.
