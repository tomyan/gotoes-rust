Commit: f3e15439f506c80e06e45ff9b70d1f1096314d12
Verdict: pass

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
