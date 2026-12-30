Commit: 2773a666c4ecdd5e7e659d21d97f1cb06d104714
Verdict: fail

Cold review of slice LB1, first round. Base `0142cbf`; Go reference
`gotoesdev/gotoes` `8fb72a1` (the merge of `dba19de`).

## What was checked

- `scripts/check full`, run in a scratch worktree of `2773a66` with its own
  target directory: exit 0 ("full gate passed"; 3111 tests run, 3111
  passed, 0 skipped).
- Behaviour against Go `8fb72a1`:
  - `memorystore/latest_schema.go` `resolveLatestSchemaBoundary` and
    `eventMatchesQuery` against `crates/gotoes/src/store/query_rules/boundaries.rs`.
    Rust reads newest first and returns the first qualifying event; Go reads
    oldest first and keeps the last. The result is the same. Expiry and
    `to_seq` are applied (`within`) as Go's `eventMatchesRange` with only
    `ToSequence` applies them. `selects` is Go's
    `Seq >= boundary && eventMatchesFilters`, and Go's 0 is `None`.
  - `postgresstore/latest_schema.go` `resolveLatestSchemaBoundaryExcluding`
    and `latestOfSchemaTypeInBranch` against
    `crates/gotoes-postgres/src/store/read.rs:141-162`: one query for each
    branch, with one empty branch when there are no filters, and the
    highest answer taken (`Option::max`, where `None` is lowest). The error
    text is Go's. Go's `excluded` list (replica only) is not ported; TIDY
    LB1 item 5 records this, and the store has one endpoint.
  - `postgresstore/query_builder.go` `selectionCondition` and
    `filtersClause` against `crates/gotoes-postgres/src/query_sql.rs:83-126`:
    the same text and the same parameter order (the filters' parameters,
    then the boundary's). The three tests from Go's
    `query_builder_latest_schema_test.go` are ported with Go's expected
    text.
  - `postgresstore/query_match.go` `matchesSelection` against
    `crates/gotoes-postgres/src/query_match.rs:35-41`: the same.
  - `live_start.go` `startLive` against
    `crates/gotoes-postgres/src/ordered_reader/live.rs:54-74`: the boundary
    is resolved with `to_seq` lowered to the bound. A bound of `None` gives
    no boundary, as Go's bound of 0 does.
- Go's contract cases from `dba19de` (filters, delivery, resolution, and
  the two changed cases) are each ported under Go's name. Go's
  `sse/handler_resume_latest_schema_test.go` is ported with all four
  subtests.
- Two mutations, each made in the scratch worktree and then reverted:
  - PostgreSQL boundary taken as the lowest answer, not the highest: the
    latest-schema kit contract fails on the PostgreSQL store and on the
    served store.
  - PostgreSQL `matches_selection` ignoring the boundary: 9 tests fail,
    among them the predicate/SQL equivalence test on a real database.
- `MAPPING.md` is unchanged between `93ac894` (the approved rows) and
  `2773a66`. No public signature changes. The new public behaviour matches
  rows 256, 259, 261, 262, 264, 274, 277, 293, 322, 945, 959, 960, 1013,
  1298 and 1340.
- The slice adds no `#[expect]`, `#[allow]` or ignored test, and no wait
  without a deadline. The new kit and server tests read under `DEADLINE`,
  `START_DEADLINE` or the support's frame deadline.

I found no behaviour that differs from Go `8fb72a1` or from decisions 103
and 106. The verdict is fail on three statements that the slice made
untrue.

## Findings

1. **`crates/gotoes/src/query_options.rs:57-58`: the public documentation
   of `Start::LatestOfSchemaType` no longer describes what the stores do.**
   It says: "From the newest matching event of this schema type, then the
   matching events after it." Under decisions 103 and 106, as this slice
   builds them, the start is the newest event of the type that a filter
   accepts *with its schema types left out*. That event is delivered only
   if the filters accept it with their schema types. Read literally, the
   text gives a different stream. Take the kit case
   `latest_schema::resumed::boundary_refused_by_every_filter`
   (`crates/gotoes-testkit/src/contract/latest_schema/resumed.rs`):
   - The newest event of the type that the filters fully match is
     `b-requested-old`, so the text says the stream starts there and
     delivers it.
   - The stores deliver only `a-accepted`, starting at the boundary
     `a-requested`.

   With one filter of `schema_types` `["quote_accepted_v1"]`, no event of
   the type matches at all, so the text names no start. The slice records
   this as TIDY LB1 item 2 and leaves it because the file is outside
   `query_rules`. The statement is still false on a public item from this
   commit on. Fixing it needs the lead to widen the brief to
   `query_options.rs`, or the founder to accept the doc as it is.

2. **`crates/gotoes-server/src/frame.rs:74-77`: the documentation of
   `StartAt::NoSequence` lists `from_latest_schema_type`.** It says "`id:`
   with an empty value: the stream does not start at a sequence
   (`from_time`, `from_interval`, `from_latest_schema_type`; founder
   decision 78)". Since this slice, `starts_at_sequence`
   (`crates/gotoes-server/src/routes/window.rs:195-197`) is true for every
   `LatestOfSchemaType` start. A `from_latest_schema_type` stream therefore
   never gets `NoSequence` (rows 261 and 262). The test
   `given_from_latest_schema_type_with_any_filters_then_the_frame_has_the_sequence_the_store_reports`
   asserts this. The file is in `gotoes-server`, which the lead allowed
   this slice to change. Before LB1 the list was at least true for some
   filter lists; now it is never true for this start.

3. **`TIDY.md`, section "2026-12-23, slice R1", item 1, the new "Done in
   slice LB1" sentence, is not true.** It says "the kit's
   `latest_schema::resumed` cases are the two examples above".
   - The first example is one filter with `schema_types`
     `["quote_accepted_v1"]`. It is not a `resumed` case. Every `resumed`
     case uses the two-carrier filters (`two_carriers()`,
     `crates/gotoes-testkit/src/contract/latest_schema/resumed.rs`).
   - The one-filter example appears only as
     `delivery::requested_quote_not_delivered` and
     `delivery::live_requested_quote_not_delivered`. Neither checks a
     resume from the start reported.
   - `resolved_start::latest_of_schema_type` checks the start value for
     `vec![of::<Boundary>()]` but does not reopen from it.
   - The server test `resume_latest_schema_tests.rs` resumes a grant that
     leaves the type out, but over two filters.

   Either the sentence names only the second example, or a resumed case
   for the one-filter example is added.

## Notes (not findings)

- `crates/gotoes-postgres/src/query_sql.rs:141-143` (`boundary_query`)
  still names Go's `resolveLatestSchemaBoundaries`. At `8fb72a1` that
  query is in `latestOfSchemaTypeInBranch`. The name was true at
  `d9c89c7` and the text of the query did not change, so the statement is
  not false. `store/read.rs` already cites `8fb72a1`.
- The working tree at `/home/user/gotoes-rust` has an uncommitted change
  to `crates/gotoes-postgres/src/query_sql/tests.rs`, which adds type
  assertions to the three boundary builder tests. It is not part of
  `2773a66` and I did not make it. This review is of `2773a66` as
  committed.
