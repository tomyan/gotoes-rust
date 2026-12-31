Commit: 8b9b838a301291ce24d3838a50fd41011c660626
Verdict: fail

This is the confirm pass of the cold review of slice SQ2. The first round was at `7bad5a9` and its verdict was fail. I checked the fixes in `git diff 7bad5a9 8b9b838` and read each file the fixes touched:

- `TIDY.md`
- `sql/select.rs`
- `sql/row.rs`
- `sql/row_tests.rs`
- `sql/select_tests.rs`
- `reads_tests.rs`

The Go reference is `gotoesdev/gotoes` at 8fb72a1, in `/home/user/gotoes`.

Gate: I ran `scripts/check full` in a scratch worktree at 8b9b838, with its own target directory and `CARGO_BUILD_JOBS=2`. It exited 0.

## Each first-round finding at 8b9b838

1. **Closed.** The header of `sql/select.rs` claimed that no statement was kept and no cache was needed. Lines 6-13 now say that the text is the same for every read of a shape, and that this store takes each statement from rusqlite's cache (`read::run`). That is what `read.rs` `run` does.
2. **Closed.** "At most 11 parameters" is now "at most 12", in `select.rs:9` and in `TIDY.md` SQ2 item 4 (b). Twelve is the count of the binds in `Builder`. The test `given_every_condition_and_a_limit_when_run_then_sqlite_prepares_it_once` builds that 12-parameter statement and now asserts `<= 12`.
3. **Partly closed. A new false statement remains (finding A below).**
   - The boundary test no longer cites Go's tail-query test.
   - Go's two tail-query tests are now ported by `given_a_boundary_and_two_filters_then_the_tail_of_each_starts_after_it` and `given_a_boundary_and_no_filters_then_the_tail_is_every_row_after_it`. They correspond to `query_builder_latest_schema_test.go:10` and `:27`. Go's `seq >= boundary` is written here as `seq > boundary - 1`, which the helper `tail` states. The no-boundary Go test (`:40`) is covered by the existing filter-only statement tests.
   - Fidelity's addition: Go's `TestQueryBuilder_SingleFilter` and `TestQueryBuilder_MultipleAggregateIDs` are also ported as store reads in `reads_tests.rs`, with correct citations.
4. **Closed.** `row.rs:132-133` now refuses a row with `erasure = 0` and any expiry column set, with `Storage` ("an expiry stored without an erasure"). The case table of `row_tests.rs` checks it. The store writes expiry columns only when an erasure is `Some` (`Written::of`), so no row the store writes is refused.

The note on the erasure run, which now decodes only the rows that are due, is now stated in `TIDY.md` SQ2 item 4 (e), and its text is true. The adversary's new tests in `reads_tests.rs` are read-level checks of conditions already reviewed, and they pass in the gate. I found nothing wrong in them: boundary with `to_seq`, boundary with an owner filter, limit with a filter, limit with a `Time` start, and a `Time` start on a clock west of UTC.

## Finding

A. **`crates/gotoes-sqlite/src/sql/select_tests.rs:242-245` cites a Go file that does not exist.** The fix for finding 3 says the boundary test comes from "Go 8fb72a1, `postgresstore/query_builder_latest_schema.go`, the boundary query".

- At 8fb72a1 there is no such file. `postgresstore/` holds `query_builder.go`, `query_builder_latest_schema_test.go` and `latest_schema.go`.
- The boundary query of one filter, which leaves out the filter's schema types, is `latestOfSchemaTypeInBranch` in `postgresstore/latest_schema.go:60`. It calls `filterConditions(branch, false, args)` and then adds `schema_type = …`.

I checked this with `ls /home/user/gotoes/postgresstore` and `grep -n "func " postgresstore/latest_schema.go`. Fix: cite `postgresstore/latest_schema.go`, `latestOfSchemaTypeInBranch`.

This finding changes no behaviour or public API. It is a false statement, so the verdict stays fail until it is corrected.
