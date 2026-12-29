Commit: 93ac894e0483ab65eb71cd0904ffe889758c03a2
Verdict: pass

Rows-before-building review of slice LB1 (founder decisions 103 and 106),
confirm pass. First round: `Verdict: fail` at
`1674c9218e763c39516f89f14ddb4ecc5926bb6d` (base `0142cbf`), four
findings, summarised below. I read `git diff 1674c92 93ac894 -- MAPPING.md
LEDGER.md` (rows 259, 262, 274, 293, 322, 959, 1013, 1340 and `LEDGER.md`
row `8fb72a1`), the unchanged rows 263 and 264, and Go at `d9c89c7` and
`8fb72a1` (`dba19de`): `postgresstore/query_builder.go`,
`postgresstore/query_match.go`, `memorystore/latest_schema.go`,
`sse/handler_resume_latest_schema_test.go`. I did not run `scripts/check`,
as instructed. The fix changes no public signature, so item 4 (idiom) has
nothing new to judge.

## Earlier findings

### 1. Row 262: the start line's `after` for `None` (first round: said null; it is 0). Fixed.

Row 262 now reads "the store's start, 0 for `None`, for every filter list
since slice LB1", which agrees with row 261 and with
`crates/gotoes-server/src/routes/query.rs:65`
(`at_sequence.then(|| opened.after.map_or(0, Seq::get))`). The clause on
before LB1 ("null for a query with several filters or whose filter's
`schema_types` left the type out, so that such a query cut off before its
first event was sent again as it was") is true: before LB1,
`starts_at_sequence` (`crates/gotoes-server/src/routes/window.rs:196-209`)
is false for exactly those filter lists, so `after` is null, and row 263's
client then resends the request as it was. (My first round's statement
that "before slice LB1, null also for ..." was untrue went too far: it is
true for those filter lists, whatever the start.)

### 2. Rows of items LB1 must change were left describing per-filter boundaries. Fixed.

- Row 959 (`query_sql::ReadQuery`): `boundary: Option<Seq>`, and the
  branches inside `(seq >= $n AND (...))` with a boundary, `seq >= $n`
  alone with a boundary and no filters. This matches Go `8fb72a1`
  `selectionCondition` (`postgresstore/query_builder.go`) and row 960.
- Row 1013 (`query_match::matches_query`): a `LatestOfSchemaType` row is
  selected when the filters accept it and, with a boundary, it is at or
  above it, as `matchesSelection` (`Seq >= boundary &&
  MatchesFilters`), which replaces `matchesBranches`, `matchesBranch` and
  `boundaryOf` at `8fb72a1`. True.
- Row 259: "skipping the events below its one boundary". True.
- Row 322: "its one boundary fixed then", and selection "accepted by the
  filters, and for `LatestOfSchemaType` at or above its boundary when it
  has one". The old "or the schema-type boundaries" phrase is gone. Matches
  Go `8fb72a1` `memorystore/latest_schema.go` (`eventMatchesQuery`,
  boundary fixed at creation in `createLatestSchemaLiveStream`).

### 3. Row 1340 did not say what `assert_query_start` checks for `LatestOfSchemaType`. Fixed.

Row 1340 now says LB1 takes `LatestOfSchemaType` out of the caught-up
`None` case, and the `ResolvedStart` cases of `assert_query_start` (row
264) assert its start for every filter list. True:
`crates/gotoes-testkit/src/contract/query_start.rs:33` runs
`resolved_start::resolved_start` inside `assert_query_start`. The
fixture-dependent "one below the latest event of the type" is gone.

### 4. Rows 274 and 293: "accept it and it is at or above the boundary, or there is no boundary" had two readings. Fixed.

Both rows now read "the filters accept it and, when there is a boundary,
it is at or above the boundary". Only one reading. Row 274 also names Go
`8fb72a1`'s `Seq >= boundary && MatchesFilters`, a boundary of 0 being
none, which is the Go text.

### Context item from the first round (`LEDGER.md` row `8fb72a1`). Fixed.

The row now lists `sse` and says what
`sse/handler_resume_latest_schema_test.go` checks: a resume from a
delivered event's sequence delivers the same later events. That is what
the Go test does (two grants, two cuts).

## New findings

None that change behaviour, public API or the truth of a statement.

Notes (not counted for the verdict):

- Row 959, the case with no filters and no boundary: at `d9c89c7` a
  `FromLatestSchemaType` read with no filters writes one branch, `(TRUE)`.
  At `8fb72a1` (`filtersClause` returns "", `selectionCondition` returns
  it) it writes no condition. The row's "the branches" with no filters
  reads as no condition, which is `8fb72a1`'s text. The selection is the
  same either way. If the SQL reference tables compare text, the builder
  should expect this text to change.
- Row 959's Go column still names `buildQueryAndArgsWithBoundaries` and
  `buildBatchedQueryAndArgsWithBoundaries` (`d9c89c7`). At `8fb72a1` these
  are `buildQueryAndArgsWithBoundary` and
  `buildBatchedQueryAndArgsWithBoundary`. The row's note cites `8fb72a1`'s
  `selectionCondition`, so it is not misleading. The doc comments in
  `crates/gotoes-postgres/src/query_sql.rs` that name the old functions
  will need updating when the slice is built.
