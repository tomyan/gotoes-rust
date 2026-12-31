Commit: 7bad5a9801d1dee216cd44aafcbe5a8b2f6b4b90
Verdict: fail

Cold review of slice SQ2 (the SQLite store's reads in SQL), `git diff 0a3b67e 7bad5a9`. Go reference: `gotoesdev/gotoes` at 8fb72a1 (`/home/user/gotoes`). Go has no SQLite store. The reference is the store contract, `gotoes::query_rules` and the memory store. The SQL-level tests are checked against `postgresstore/query_builder*_test.go`.

Gate: `scripts/check full` exited 0 in a scratch worktree at 7bad5a9, with its own target directory and `CARGO_BUILD_JOBS=2`.

What I checked and found to hold:

- Each SQL condition in `sql/select.rs` against the rules it stands for:
  - `Filter::matches` and `Owners::listed`: the wildcard gives no condition, and an empty list matches nothing.
  - `Some("")` namespace matches only `""`.
  - `matches_filters`: one statement per filter, or one with no filter condition.
  - `EventMetadata::is_expired`: an expiry at or before `now` hides the event. The SQL compares `(seconds, nanos)` by instant. `time`'s `unix_timestamp`/`nanosecond` split is floor-based, so the comparison also holds before 1970.
  - `Selection::accepts` for `After`, `CreatedFrom` and `FromBoundary`.
  - `Boundary::resolve`: per filter, schema types left out. With no filter, any row of `t`.
  - `ResolvedStart::latest`: the newest `n` per filter, and the union cut by the rules.
- The live read's lower bound, `position.max(start)`.
- The `LIMIT` per statement, followed by the merged `take(limit)`.
- The dedup in `sql/merge.rs`. A sequence present in another statement must be at that statement's front when it is the minimum.
- Lossless metadata in `sql/row.rs`: `agent` `NULL` against `''`, `erasure` 0/1, three integers per time, and `at` for an instant whose UTC form is out of range.
- The open order in `create_tables`. A SQ1 file fails on the column read before any index is made.
- TIDY SQ1 item 15's new test.

A throwaway test in the scratch copy (not committed) ran aggregate IDs containing NUL, `"`, `\`, U+2028, non-ASCII and astral characters through the `json_each` path, with `Beginning` and `LatestN(1)` starts. No row was lost.

No public item is added or changed, and there is no new `#[expect]`.

## Findings

1. **`crates/gotoes-sqlite/src/sql/select.rs:10-12` says something the code does not do.** The module header says: "No statement is prepared ahead or kept, so the text needs no cache; a Durable Object's `SqlStorage` can run it as it is." Since 7bad5a9, `sql/read.rs:146` `run` takes every read statement from `connection.prepare_cached`. Rusqlite keeps them in its per-connection LRU cache between calls. TIDY SQ2 item 4 (h) says the same: "A read takes its statements from rusqlite's cache of prepared statements". The statements are kept, and the header must say so. Whether keeping them meets the brief's "no dependence on a statement cache" is left to the lead in TIDY 4 (h). The header must not state the opposite either way.

2. **`crates/gotoes-sqlite/src/sql/select.rs:8-10` and `TIDY.md:1862` (SQ2 item 4 (b)) state "at most 11 parameters", which is false.** `Builder` can bind 12:
   - `now`: 2
   - `after`: 1
   - `to_seq`: 1
   - `created_from`: 2
   - schema types: 1
   - owners, namespace, aggregate type, aggregate IDs: 4
   - limit: 1

   This shape is reachable. A live stream with a `Time` start sets `created_from`. After its first delivery it also has `after = position`, and each poll has `LIMIT 1` (`live.rs` `next_selected`). With `to_seq` and every filter field set, it binds all 12. To confirm, I printed the parameters in the scratch copy for `select_tests::given_every_condition_and_a_limit_when_run_then_sqlite_prepares_it_once`. Its first statement has 12 parameters and ends `LIMIT +?12`. This is still well under the brief's limit of 100 parameters, so no behaviour changes. The stated bound is wrong in two places.

3. **`crates/gotoes-sqlite/src/sql/select_tests.rs:242` names a Go test that checks something else.**
   - The comment cites `TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQuery...` for `given_a_boundary_then_each_filter_leaves_out_its_schema_types_for_the_one_type`.
   - That Go test (`postgresstore/query_builder_latest_schema_test.go:10-25`) checks the tail query. In it the boundary `seq >= $5` applies to the OR of the filters, and each filter keeps its schema types (`schema_type IN ($2)`).
   - The Rust test checks the boundary query of each filter with its schema types left out. That is the subject of the cited gotoes-postgres test, `given_a_branch_and_a_bound_then_the_boundary_query_is_gos`, not of this Go test.

   CLAUDE.md requires a ported test to name the Go test it came from. The two other Go tests in that file, for the tail query with no filters and with no boundary, are not cited by any test. Name the Go source correctly, or drop the Go citation and keep only the gotoes-postgres one.

4. **`crates/gotoes-sqlite/src/sql/row.rs:130` accepts a row it does not recognise (minor; only for rows the store did not write).** `decode` reads the expiry columns only when `erasure` is 1. Take a row with `erasure = 0` and `expires_*` set:
   - it decodes to an event with no erasure;
   - every read's SQL condition (`select.rs` `bounds`) hides it once that expiry has passed;
   - the erasure run's `DUE` selects it, and `erasable` then leaves it.

   So the store's SQL and its decoded metadata disagree about the same row. An expiry stored in part is already refused with `Storage`, at `row.rs:141`. An expiry stored beside `erasure = 0` is the same kind of inconsistency and is accepted silently. On its own this would not fail the review, because the store never writes such a row. Refusing it there with `Storage`, as the partial expiry is refused, would make the check complete.

## Not findings (recorded for the lead)

- TIDY SQ2 item 4 (h) reads the brief's "no dependence on a statement cache" as a rule on correctness and keeps `prepare_cached`. It is marked as the lead's to overrule. I checked that correctness does not depend on the cache: the text and parameters are built the same way for every call, and `prepare_cached` prepares on a miss.
- The erasure of expired events now decodes only the rows that are due (`DUE`). An unreadable row that is not yet due no longer fails a run, where in SQ1 every row with an expiry was decoded. TIDY 4 (e) states the rows due, so the text matches.
