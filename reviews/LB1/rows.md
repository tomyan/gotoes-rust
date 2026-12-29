Commit: 1674c9218e763c39516f89f14ddb4ecc5926bb6d
Verdict: fail

Rows-before-building review of slice LB1 (founder decisions 103 and 106).
Base `0142cbf`. I read every changed `MAPPING.md` row (256, 261, 262, 264,
274, 277, 293, 945, 960, 1298, 1340), the unchanged rows that describe the
same items, and Go at `d9c89c7` and `8fb72a1` (`dba19de`):
`memorystore/latest_schema.go`, `postgresstore/latest_schema.go`,
`postgresstore/query_builder.go`, `postgresstore/query_match.go`, and the
three new `internal/testutil/from_latest_schema_type_*_contract.go` files.
I did not run `scripts/check`, as instructed.

What checks out: the one-boundary rule and the delivery rule in rows 256,
274, 277 and 293 match Go `8fb72a1` (`resolveLatestSchemaBoundary`:
latest event of the type at or below `ToSequence`, not expired, accepted by
a filter with its `SchemaTypes` left out, any event of the type with no
filters; `eventMatchesQuery` / `selectionCondition`: `seq >= boundary` and
the filters accept it, everything the filters accept with no boundary).
Row 960's claims are true: one query a branch, the highest taken, the
`OR` plan reason quoted from `dba19de`'s message, the error text
`resolve latest schema boundary for branch %d` (still in
`postgresstore/latest_schema.go:51` at `8fb72a1`), and `seq >= $b AND
(<filters>)` / `seq >= $b` (`selectionCondition`). The Rust schema has the
`(owner, schema_type, seq DESC)` index the row relies on
(`crates/gotoes-postgres/src/schema.rs:101`). Row 1298's list of changed
and new cases matches Go `8fb72a1`'s contract diff. Row 264's "for every
filter list in the case" is true of the case as written
(`crates/gotoes-testkit/src/contract/resolved_start.rs:169-200`: two `Tail`
events, so every filter list there gets boundary 2 and start 1).
`GO-FINDINGS.md` 32 and 34 are the sections the rows mean; 34's Go
references are right (`memorystore/latest_schema.go:54` `Seq == boundary`,
`postgresstore/query_builder.go:31` `seq = $n OR ...` at `d9c89c7`). No
public signature changes, so item 4 (idiom) has nothing new to judge.

## Findings

### 1. Row 262 says the start line's `after` is null for `None`; it is 0, and null breaks the resume (behaviour, contradiction between rows)

`MAPPING.md:262` (new text): "`after` for `from_latest_schema_type` as the
start frame's `id` above: the store's start, for every filter list since
slice LB1 (null for `None`; before slice LB1, null also for a query with
several filters ...)".

- Row 261, which row 262 says it follows, writes `start_after` "0 for
  `None`".
- The server today writes 0 for `None` whenever the start is at a
  sequence: `crates/gotoes-server/src/routes/query.rs:65`,
  `after: at_sequence.then(|| opened.after.map_or(0, Seq::get))`. Null is
  written only when `starts_at_sequence` is false
  (`crates/gotoes-server/src/routes/window.rs:195-207`), which after LB1
  never happens for `from_latest_schema_type`. So "before slice LB1, null
  also for ..." is untrue too: before LB1 a resumable query with `None`
  got 0, not null.
- Row 263 (the client, unchanged) depends on the difference: `after` = 0
  means "no `since_sequence`, a start from the first event", and a null
  `after` means the request is sent again "as it was", with
  `from_latest_schema_type`. If the server is built to row 262, a
  historical query with no boundary (or a boundary at sequence 1) that is
  cut off before its first event is sent again with
  `from_latest_schema_type`, and the boundary is resolved again at that
  point. If an event of the type was appended in between, the retry
  delivers a different stream. That breaks the property LB1 exists to
  give (row 256: "A query of the same filters after the start therefore
  selects what the stream selects, whatever the filters").

Fix: "(0 for `None`, as the start frame writes it)", and drop the
"before slice LB1, null also ..." clause or restate it as "null for a
query ... (the start was not reported)".

### 2. Rows for items LB1 must change are left describing per-filter boundaries (rows inconsistent; they will be untrue once built)

The slice cannot be built to rows 945 and 960 without changing these
items, but their rows are unchanged:

- `MAPPING.md:959` (`query_sql::ReadQuery`, crate-private):
  `boundaries: Option<&'a [Option<Seq>]>` (one per branch) and "the
  branches (with `(seq = $n OR (seq > $n AND ...))` for a branch with a
  boundary)". Row 960 now says the read is `seq >= $b AND (<filters>)`.
  The two rows contradict each other. The Rust code they describe is
  per-branch today (`crates/gotoes-postgres/src/ordered_reader.rs:50`
  `boundaries: Option<Vec<Option<Seq>>>`, `query_match.rs:56`). Go
  `8fb72a1` renamed the builder to `buildQueryAndArgsWithBoundary` and
  takes one `boundary int64`.
- `MAPPING.md:1013` (`query_match::matches_query`, crate-private): its Go
  column names `matchesBranches`, `matchesBranch`, `boundaryOf`, and its
  note says "Go's predicate, in Go's order". After LB1 the Rust predicate
  is not `d9c89c7`'s. It is `8fb72a1`'s `matchesSelection`, and the
  `d9c89c7` functions the row names no longer apply.
- `MAPPING.md:259` (the public `impl QueryStart for
  gotoes_postgres::QueryStream`): "`LatestOfSchemaType` from 0, skipping
  the events below each boundary". After LB1 there is one boundary.
- `MAPPING.md:322` (the memory store's live `query_events`): "its
  boundaries fixed then", and an event is selected when "accepted by the
  filters or the schema-type boundaries". That second phrase is the old
  delivery rule (the boundary event selected whatever the filters), which
  decision 106 removes. After LB1 it is untrue.

Fix: revise these four rows in the slice's rows commit, as rows 945 and
960 were revised.

### 3. Row 1340 does not say what `assert_query_start` checks for `LatestOfSchemaType` after LB1 (truth of the row)

`MAPPING.md:1340`: "(and from `LatestOfSchemaType` with two filters,
`None` until slice LB1; since slice LB1, one below the latest event of the
type, a case of `ResolvedStart`)". The case is in
`crates/gotoes-testkit/src/contract/query_start.rs:104-132`
(`starts_with_no_sequence`, which asserts `None`). The row can be read two
ways:
- this suite now asserts `Some(1)`; or
- the case leaves this suite because `assert_resolved_start` covers it.

The row has to say which. Also, "one below the latest event of the type"
is true only because both of that store's events (`with_two`, `tail` in
`scope-a`/`domain`) are accepted by a filter. The rule is the latest event
of the type that some filter, with its schema types left out, accepts. The
row should say that, or name the fixture it relies on.

### 4. "accept it and it is at or above the boundary, or there is no boundary" has two readings (rows 274 and 293)

`MAPPING.md:274`: "the filters accept it and it is at or above the
boundary, or there is no boundary". `MAPPING.md:293`: "when the filters
accept it, schema types included, and it is at or above the boundary, or
there is no boundary".
- One reading: "(filters accept) and (at or above, or no boundary)". This
  is Go's `Seq >= boundary && MatchesFilters` with boundary 0 for none, and
  it is what the rest of row 256 implies.
- The other reading: "(filters accept and at or above) or no boundary".
  That selects every event when there is no boundary, whatever the
  filters.

Fix: write "the filters accept it, schema types included, and either
there is no boundary or it is at or above the boundary".

## Context outside the rows (not counted for the verdict)

- `LEDGER.md` new row `8fb72a1`: lists `memorystore`, `postgresstore`,
  `internal/testutil`. Go `8fb72a1` also adds
  `sse/handler_resume_latest_schema_test.go`
  (`TestHandler_GivenAFromLatestSchemaTypeStreamOverTwoFilters_WhenSubscriberResumesAfterADeliveredEvent_ThenTheResumedStreamDeliversTheSameLaterEvents`)
  and changes `sse/test_helpers_test.go`. `sse` resume is ported
  (`LEDGER.md`, "Ported from, by package": `sse` ... `Last-Event-ID`
  resume, `gotoes-server`). That test is owed, and the row does not say
  so.
- `GO-FINDINGS.md` 35 (erasure cadence) has nothing to do with LB1, and
  no row cites it. Its Go references are right
  (`internal/store/erase_expired.go:17` `ExpiredErasureInterval =
  time.Minute`; `memorystore/erase_expired.go`;
  `postgresstore/shared_reader_erasure.go:81`), and it matches founder
  decision 99 (`PLAN.md:303`).
