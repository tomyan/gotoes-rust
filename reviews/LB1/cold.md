Commit: 22924b5436c4649709d83e2aa9c4831becacd897
Verdict: pass

## Second confirm pass at `22924b5`

I read `git diff 6d069c5 22924b5`; TIDY LB1 item 7 describes the change. I
ran `scripts/check full` in a scratch worktree of `22924b5` with its own
target directory. It exited 0 ("full gate passed"; 3122 tests run, 3122
passed, 0 skipped). The test stage took 25.7 s on this loaded host, close to
its 30 s limit.

- The commit changes test code and `TIDY.md` only. It changes no library
  code, no public item and no `MAPPING.md` row.
- **Visibility.** `latest_schema::filter_list_cases`, `delivery_cases`,
  `filter_list::each_case` and `delivery::each_case` widen from private or
  `pub(super)` to `pub(in crate::contract)`. They stay inside the kit and
  are not public.
- **New fault tests**
  (`crates/gotoes-testkit/src/contract/fault_tests/latest_schema_tests.rs`).
  - Each runner is refused under a fault that its cases refuse:
    `IgnoreStart` for the filter-list runners and `IgnoreFilters` for the
    delivery runners.
  - `assert_latest_schema_type` is kept on a store that breaks nothing.
  - `resumed::boundary_refused_by_every_filter` is refused under
    `LiveAsHistorical`.
  - `a_resumed_case_checks_the_historical_start_first` expects
    "the start reported: Some(Seq(3)), want Some(Seq(2))". In that case the
    boundary `a-requested` is sequence 3, so the start is 2, and a start one
    too high is 3. "the start reported" is the text of the historical check
    (`historical`); the live check says "the start a live stream reports".
    The test therefore shows the historical half fails first, as its comment
    says.
- **`filter_list::a_filter_without_a_boundary` gains `c-tail`**, of
  `scope-c`, which no filter accepts. The expected ids stay
  `["a-boundary", "b-tail"]`, which is correct under Go `8fb72a1`'s rule.
  The extra event only makes the case refuse a store, or a filter list,
  that accepts everything. It does not change what the case asserts about
  the boundary. The case keeps Go's name, and the code comment and TIDY
  item 7 both say the event is not in Go's case. I do not count this as a
  finding: it adds to the case's checks and is disclosed. The
  `assert_latest_schema_type` row ("Go's cases, each ported") still holds,
  since every Go case is ported and none is weakened.

No finding. The first round's findings stay fixed (see the first confirm
pass below); the commit does not touch the lines involved.

## First confirm pass, at `6d069c5` (verdict then: pass)

Read `git diff 8192da5 6d069c5`. Ran `scripts/check full` in a scratch
worktree of `6d069c5` with its own target directory: exit 0 ("full gate
passed"; 3115 tests run, 3115 passed, 0 skipped).

- **Finding 1, fixed.** `crates/gotoes/src/query_options.rs:57-61`. The doc
  now says the start is the newest event of the type that a filter accepts
  with its schema types left out (any event of the type with no filters),
  that the event is delivered only if the filters accept it, and that every
  matching event is delivered when there is none. This is what
  `query_rules/boundaries.rs` and the PostgreSQL store do. The change is to
  the doc only. TIDY LB1 item 2 records the lead's permission.
- **Finding 2, fixed.** `crates/gotoes-server/src/frame.rs:75-78`. The doc
  of `StartAt::NoSequence` names only `from_time` and `from_interval`, and
  says a `from_latest_schema_type` stream starts at a sequence. This agrees
  with `starts_at_sequence`.
- **Finding 3, fixed.** The new kit case is
  `latest_schema::resumed::one_filter_refusing_the_boundary`. Its filter is
  `schema_types` `["quote_accepted_v1"]` and its boundary is `b-requested`.
  It expects `b-accepted` and `a-accepted`, and the start one below the
  boundary. It checks a historical read and a read after that start, then a
  kept live stream and a live stream reopened after the start. Both live
  streams must deliver `b-accepted-live` and `a-accepted-live` and nothing
  more: the `b-requested-live` appended after the open does not move a
  boundary fixed at the open, and the filter refuses it. I worked the case
  through against Go `8fb72a1`'s rule and the expected ids are correct.
  Three fault tests refuse a start one too high, no start, and an ignored
  start. The TIDY R1 item 1 sentence now names
  `one_filter_refusing_the_boundary` and `boundary_refused_by_every_filter`
  for the two examples, which is true.
- **Note on `boundary_query`, fixed.**
  `crates/gotoes-postgres/src/query_sql.rs:141-144` now names Go's
  `latestOfSchemaTypeInBranch` at `8fb72a1`, and says the boundary is the
  highest of the per-filter answers.
- **Builder tests' argument types.**
  `crates/gotoes-postgres/src/query_sql/tests.rs` now compares the whole
  type list in each of the three tests ported from Go's
  `query_builder_latest_schema_test.go`. The values match those lists.
- **The new PostgreSQL selection test.**
  `selection_tests::given_no_at_least_then_the_boundary_is_read_when_the_query_is_made_not_at_the_first_poll`.
  Go's `QueryEvents` resolves the boundary of a read without
  `AtLeastSequence` when it is called. The test appends `w6` after the
  query and before the first poll, and expects `["w4", "q5", "w6"]`. I
  deleted the `boundary.is_some()` guard in `OrderedReader::resolve_boundary`
  in the scratch worktree and reran: this test was the only one of 1000 in
  `gotoes-postgres` to fail. I then restored the guard.

No public item, row or behaviour changed apart from the docs above. No new
`#[expect]` or `#[allow]`, and no wait without a deadline. The scratch
worktree and its target directory are removed.

## First round, at `2773a66` (verdict then: fail)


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
