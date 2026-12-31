Commit: 85c21d65c9278c7acb531341e6a891108393e97a
Verdict: pass

## Fifth pass, at 85c21d6

The only change since `f0f23ea` is two new tests in `crates/gotoes-sqlite/src/storage_tests.rs`, for the adversary's S6 (`git diff f0f23ea 85c21d6 -- . ':!reviews'`). No library code changed.

Each test reads through two filters, one for each delivery, after the row of one of them has been spoilt. The two tests are:

- `given_two_filters_and_the_oldest_row_unreadable_when_one_event_is_read_then_storage`: a limit of 1, with sequence 1 unreadable;
- `given_two_filters_and_the_newest_row_unreadable_when_the_latest_is_read_then_storage`: `LatestN(1)`, with sequence 2 unreadable.

Both expect `Storage`. Each would catch a merge that ranked a failed row after the other filter's row. With such a merge, the readable row of the other filter would fill the limit of 1, and the read would return `Ok`. So each test checks what S6 asks for: a failed row is yielded before another filter's row. Under `Merged::first`, a failed row ranks `i64::MIN`. The test names and the helper's doc comment describe what the tests do.

Gate: `scripts/check full` exited 0 in a scratch worktree at `85c21d6`, with a separate target directory and `CARGO_BUILD_JOBS=2`.

There are no findings. The history of the earlier passes follows.


## Fourth pass, at f0f23ea

Since my pass at `f3e1543`, recorded in `c4bf89e`, one `refactor:` commit has changed one file: `crates/gotoes-sqlite/src/sql/merge.rs`.

- **What changed.** `Merged::first` used to scan the statements by hand with `Order::before`. It now ranks each statement's next row with `Order::rank` and takes the lowest with `min_by_key`. `rank` is `seq` for `Oldest` and `-seq` for `Newest`, and a failed row ranks `i64::MIN`.

- **The behaviour is the same.**
  - A sequence is at least 1 (`Seq::try_from` refuses anything below 1, `crates/gotoes/src/seq.rs:54`). So `-seq` is at least `i64::MIN + 1`, and every failed row ranks below every event, in both orders.
  - `Iterator::min_by_key` returns the first of several equal minima. When more than one statement's next row has failed, the first such statement is taken, as before: the old loop returned at the first `Err`.
  - Among `Ok` rows, the lowest rank is the lowest sequence for `Oldest` and the highest for `Newest`, as `before` gave. When two statements tie on a sequence, the first is taken, as before: the old loop replaced its pick only when strictly before. `skip` then drops the same event from the other statement.

- **The comments are true.** The new doc lines are the tie rule on `first` and the rank's bound on `rank`. Both describe what the code does.

- **Gate.** `scripts/check full` exited 0 in a scratch worktree at `f0f23ea`, with a separate target directory and `CARGO_BUILD_JOBS=2`.

There are no findings. The history of the earlier passes follows.

## Third pass, at f3e1543 (verdict pass)


This is the third pass of the cold review of slice SQ2. The first round, at `7bad5a9`, failed; the second, at `8b9b838`, also failed. Since `8b9b838` only tests have changed (`git diff 8b9b838 f3e1543 -- . ':!reviews'`): `reads_tests.rs`, `sql/row_tests.rs` and `sql/select_tests.rs`. Library code, `MAPPING.md` and `TIDY.md` are unchanged since the second round, so my findings on them still stand as recorded there.

Gate: I ran `scripts/check full` in a scratch worktree at f3e1543, with its own target directory and `CARGO_BUILD_JOBS=2`. It exited 0.

## Each earlier finding at f3e1543

1. **Closed (round 1).** The header of `sql/select.rs` now says what `read::run` does: it takes each statement from rusqlite's cache, which nothing depends on.
2. **Closed (round 1).** The parameter bound is stated as "at most 12", both in `select.rs` and in `TIDY.md` SQ2 item 4 (b). This matches the binds in `Builder`, and a test asserts it.
3. **Closed (round 1).** The boundary test no longer cites Go's tail-query test. Go's two tail-query tests are ported, with correct citations.
4. **Closed (round 1).** `row.rs` refuses an expiry stored without an erasure, with `Storage`. The case table in `row_tests.rs` checks it, including the variants where only part of the expiry is left.
5. **Closed (round 2, finding A).** The comment at `sql/select_tests.rs:244-247` now cites `postgresstore/latest_schema.go`, `latestOfSchemaTypeInBranch`. That function exists at Go 8fb72a1, line 60. It builds one filter's conditions without its schema types (`filterConditions(branch, false, args)`) and adds `schema_type = …`, which is what the test checks.

## The other changes since 8b9b838

- `select_tests.rs:98-99` and `:141-142` no longer say they are ports of `TestQueryBuilder_SingleFilter` and `TestQueryBuilder_MultipleAggregateIDs`. They point to the store-read ports in `reads_tests.rs`, where those Go tests are cited. Both statements are true.
- `row_tests.rs` moves its case table into the constant `NOT_WRITTEN_BY_THE_STORE` and adds two partial-expiry rows with `erasure = 0`. Each expects "an expiry stored without an erasure", and `decode` gives exactly that: any expiry column set beside `erasure = 0`.
- `reads_tests.rs` adds `given_a_limit_and_each_filter_field_leaving_out_the_first_event_then_the_limit_counts_its_events`. It covers owners, namespace, aggregate type and schema types. Each case's first event is one its filter leaves out, and the test passes in the gate. Its comments describe what it does.

## Findings

None.
