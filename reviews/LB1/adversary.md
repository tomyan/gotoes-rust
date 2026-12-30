Commit: 22924b5436c4649709d83e2aa9c4831becacd897
Verdict: pass

# Adversary review, slice LB1, confirm pass (round 2)

I reviewed `git diff 6d069c5 22924b5` (`TIDY.md` LB1 item 7) in a scratch
worktree at 22924b5, with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=2`. The commit changes kit tests only: new fault tests in
`contract/fault_tests/latest_schema_tests.rs`, four runners made
`pub(in crate::contract)`, and the event `c-tail` added to
`filter_list::a_filter_without_a_boundary`. No library code changes, so every
library variant of rounds 1 and 2 meets the same library code and the same
or more tests. Without changes the commit passes
`cargo nextest run --workspace --all-targets`: 3122 tests passed. I applied
each variant below alone, ran it against the whole workspace
(`--no-fail-fast`), then reverted it.

No class (a) or (b) variant of the library passed, in this pass or in the
earlier rounds.

## Variants of the kit's test code

These edit the kit's cases and runners, not a store, so they change no
store's results. I ran them to check whether the new tests hold.

| Variant | Change | Result |
|---|---|---|
| u2 | `rewound` reads with no filters, whatever the case passes | refused: `latest_schema_type_keeps_the_memory_store` (new), the latest_schema contract on every store and the client |
| u4 | `reproduced` skips `live_too` | refused: `boundary_refused_by_every_filter_refuses_live_as_historical` (new), and only that test |
| u1 | `resumed::start_of` queries `two_carriers()` whatever the `Shape` (the round-2 observation) | passes |
| u3 | `filter_list::each_case` leaves out `a_filter_without_a_boundary` | passes |
| u7 | `filter_list::each_case` leaves out `later_boundary` | passes |
| u6 | `delivery::each_case` leaves out `live_requested_quote_not_delivered` | passes |
| u5 | `resumed::each_case` leaves out `one_filter_refusing_the_boundary` (the case added in round 2) | passes |

The new fault tests refuse what `TIDY.md` item 7 names: a runner emptied
whole, and a resumed case whose live half or historical start is not
checked. They do not refuse a runner that leaves out one case. Each new
runner test uses a fault that more than one of the runner's cases refuses.
Each case also has its own fault test that calls it directly. So a case can
be dropped from its runner, and so from `assert_latest_schema_type`, which
the stores and the client run, with no test failing.

u1 passes for the reason given in round 2. Both filter lists resolve the
same boundary (`b-requested`), so `start_of` reports the same start for
either list.

How I class them: none is class (a) or (b) as this review defines them. No
store returns a different result, and no application that uses the crates
breaks: a correct store still passes a suite with one case fewer. They do
weaken the contract that the memory store, the PostgreSQL store and the
client are checked against. u5 combined with round 2's r05 (the PostgreSQL
start rule for one filter) would let r05 through. That takes two edits. u3,
u5, u6 and u7 each delete one line, which can happen without intent. u1
needs a deliberate edit. They do not affect the verdict. I list them so the
founder can see what the rule let through. Tests that would refuse them:

- u3, u5, u6, u7: for each runner, one fault that only the left-out case
  refuses among the cases before it, run through the runner. Or a fault
  store that a case's own steps can single out. Running the runners under the
  faults already used for the single cases does not do this, because an
  earlier case fails first.
- u1: give `one_filter_refusing_the_boundary` (or `ACCEPTED_ONLY`) steps where
  the accepted-only filter's boundary differs from the boundary of
  `two_carriers()`. For example, a requested quote of a third carrier after
  `b-requested`: `two_carriers()` does not accept it, and the accepted-only
  filter accepts it with its schema types left out.

## Diffs of the confirm-pass variants

All diffs are against 22924b5. Only the lines that change are shown.

### u1_start_of_ignores_shape
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/resumed.rs
-    let mut stream = store.query_events((shape.filters)(), options).await;
+    let _ = shape;
+    let mut stream = store.query_events(two_carriers(), options).await;
```
### u2_rewound_drops_filters
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
-    read_ids(&store, filters, from(rewind())).await
+    let _ = filters;
+    read_ids(&store, Vec::new(), from(rewind())).await
```
### u3_filter_list_skips_case
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/filter_list.rs
-    a_filter_without_a_boundary(factory).await;
```
### u4_resumed_skips_live
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/resumed.rs
-    live_too::<F::Store>(store, shape, expected, start).await;
+    let _ = (shape, expected, start);
```
### u5_resumed_skips_new_case
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/resumed.rs
-    one_filter_refusing_the_boundary(factory).await;
```
### u6_delivery_skips_live
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/delivery.rs
-    live_requested_quote_not_delivered(factory).await;
```
### u7_filter_list_skips_later
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/filter_list.rs
-    later_boundary(factory).await;
```

---

# Round 2 (commit 6d069c5aaf148091b7add3fe915a5d7a8bc818a6, verdict pass)

# Adversary review, slice LB1, round 2

I reviewed the fixes in `git diff 8192da5 6d069c5` in a scratch worktree at
6d069c5, with its own `CARGO_TARGET_DIR`. Without changes the commit passes
`cargo nextest run --workspace --all-targets`: 3115 tests passed. I applied
each variant alone, ran it against the whole workspace (`--no-fail-fast`),
then reverted it.

## Results

| Variant | What it does wrong | Caught by |
|---|---|---|
| r01 | the round-1 survivor: deletes the guard in `OrderedReader::resolve_boundary`, so a historical read resolves its boundary again at the first poll | `selection_tests::given_no_at_least_then_the_boundary_is_read_when_the_query_is_made_not_at_the_first_poll` |
| r04 | a historical PostgreSQL read always defers its boundary to the first poll (the `at_least` test in `traits.rs` inverted) | the new `selection_tests` test, and `given_at_least_then_the_boundary_is_read_at_the_first_poll_not_when_the_query_is_made` |
| r02 | memory store: reports a start only when every filter's schema types are empty or hold the type (base behaviour), otherwise `None` | `start_tests::..._for_every_filter_list`, query_start and resolved_start contracts, server resume test |
| r03 | PostgreSQL: the same rule in `boundary_start` | latest_schema contract on PostgreSQL, direct and served |
| r05 | PostgreSQL: reports 0 only for one filter whose schema types leave the type out (the shape of the new kit case alone) | latest_schema contract and tests of every store on PostgreSQL, direct and served |
| r06 | memory store: the same one-filter rule | `start_tests::..._for_every_filter_list`, query_start, resolved_start and every-store contracts, client |
| r07 | round-1 p06 again: boundary query drops the expiry condition | `query_sql::tests::given_a_branch_and_a_bound_then_the_boundary_query_is_gos` |
| r08 | the boundary's parameter sent as text, not `int8` | the builder tests' new type checks, and the PostgreSQL read tests (12 tests) |
| r09 | round-1 m04 again: the boundary event always selected | `latest_schema_tests`, `boundaries_tests`, server resume test, latest_schema contract |

The fixes change tests and doc comments only. The one change in library code
is the doc comment of `boundary_query`. The changed builder tests only add
checks. So the round-1 variants stay caught. I re-ran r07 and r09 as samples
to confirm.

No class (a) or (b) variant passed.

## Class (c) variants that passed

None in the library code.

## Variants of the new test code

These change the kit's tests, not the library. I ran them against the
library as it is, to see whether the new case depends on its `Shape`.

| Variant | Change | Result |
|---|---|---|
| t2 | `live_too` expects `TWO_CARRIERS.accepted_live` whatever the shape | fails: latest_schema contract on every store and the client |
| t3 | `historical` reads with `two_carriers()` whatever the shape | fails: the same tests |
| t1 | `start_of` queries `two_carriers()` whatever the shape | passes |

t1 passes because both filter lists resolve the same boundary
(`b-requested`, which the carrier_b filter accepts as it is and the
accepted-only filter accepts with its schema types left out). So the
reported start is the same either way. Under t1 the new case would no longer
check the start that the accepted-only filter list reports. As written, the
case does check it: r05 shows that. This is a weakness only if the helper is
edited later. It lets no wrong library implementation through and does not
affect the verdict. If wanted, the case could use a filter list whose
boundary differs from `two_carriers()`' boundary.

## Diffs of the round-2 variants

All diffs are against 6d069c5. Only the lines that change are shown.

### r01_reresolve
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
-        if self.selection.boundary.is_some() {
-            return Ok(());
-        }
```
### r02_core_resumable_rule
```diff
+++ b/crates/gotoes/src/store/query_rules.rs
-            Rule::FromBoundary(boundary) => boundary.start_after(),
+            Rule::FromBoundary(boundary)
+                if self.filters.iter().all(|filter| {
+                    filter.schema_types.is_empty()
+                        || matches!(&self.start, Start::LatestOfSchemaType(t) if filter.schema_types.contains(t))
+                }) =>
+            {
+                boundary.start_after()
+            }
```
### r03_pg_resumable_rule
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
+        let Start::LatestOfSchemaType(schema_type) = &self.selection.start else { return 0; };
+        if !self.selection.filters.iter().all(|f| f.schema_types.is_empty() || f.schema_types.contains(schema_type)) { return 0; }
```
### r04_hist_always_deferred
```diff
+++ b/crates/gotoes-postgres/src/store/traits.rs
-        if let (Start::LatestOfSchemaType(schema_type), None) = (&selection.start, at_least) {
+        if let (Start::LatestOfSchemaType(schema_type), Some(_)) = (&selection.start, at_least) {
```
### r05_pg_one_filter_rule
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
+        let Start::LatestOfSchemaType(schema_type) = &self.selection.start else { return 0; };
+        if let [only] = self.selection.filters.as_slice() && !only.schema_types.is_empty() && !only.schema_types.contains(schema_type) { return 0; }
```
### r06_core_one_filter_rule
```diff
+++ b/crates/gotoes/src/store/query_rules.rs
-            Rule::FromBoundary(boundary) => boundary.start_after(),
+            Rule::FromBoundary(boundary)
+                if !matches!((self.filters.as_slice(), &self.start), ([only], Start::LatestOfSchemaType(t)) if !only.schema_types.is_empty() && !only.schema_types.contains(t)) =>
+            {
+                boundary.start_after()
+            }
```
### r07_p06_again
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-    conditions.push(NOT_EXPIRED.to_owned());
```
### r08_boundary_text_param
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-    let placeholder = add_seq(args, boundary.get());
+    let placeholder = args.add(&boundary.get().to_string());
```
### r09_m04_again
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        self.0.is_none_or(|boundary| metadata.seq >= boundary) && matches_filters(metadata, filters)
+        self.0.is_none_or(|boundary| metadata.seq >= boundary) && (Some(metadata.seq) == self.0 || matches_filters(metadata, filters))
```
### t1_start_of_ignores_shape
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/resumed.rs
-    let mut stream = store.query_events((shape.filters)(), options).await;
+    let _ = shape;
+    let mut stream = store.query_events(two_carriers(), options).await;
```
### t2_live_ignores_shape
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/resumed.rs
-    wanted.extend(shape.accepted_live);
+    wanted.extend(TWO_CARRIERS.accepted_live);
```
### t3_reads_ignore_shape
```diff
+++ b/crates/gotoes-testkit/src/contract/latest_schema/resumed.rs
-    let read = read_ids(store, (shape.filters)(), historical.clone()).await;
+    let read = read_ids(store, two_carriers(), historical.clone()).await;
```

---

# Round 1 (commit 2773a666c4ecdd5e7e659d21d97f1cb06d104714, verdict pass)

# Adversary review, slice LB1, round 1

Base 0142cbf. Worked in a scratch worktree at the reviewed commit with its own
`CARGO_TARGET_DIR`. The unmodified commit passes `cargo nextest run --workspace
--all-targets`: 3111 tests passed. Each variant was applied alone and run
against the whole workspace (`cargo nextest run --workspace --all-targets
--no-fail-fast`), then reverted.

## Results

| Variant | What it does wrong | Caught by (one or more of the failing tests) |
|---|---|---|
| m01 | memory boundary ignores the filters (any event of the type) | `boundaries_tests::given_a_later_revision_outside_every_filter_then_the_boundary_is_the_latest_one_inside`, query_start contract, 16 in all |
| m02 | memory boundary keeps the filters' schema types | `boundaries_tests::given_a_boundary_that_no_filter_accepts_with_its_schema_types_then_it_is_not_selected`, `resume_latest_schema_tests`, 16 in all |
| m03 | boundary event left out (`>` for `>=`) | latest_schema contract, 38 in all |
| m04 | boundary event always selected (Go `d9c89c7` behaviour) | `latest_schema_tests::given_a_filter_whose_schema_types_leave_out_the_boundarys_then_the_boundary_is_not_returned`, latest_schema contract on memory store and client |
| m05 | memory boundary ignores `to_seq` | `boundaries_tests::given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary`, contract |
| m06 | memory boundary ignores expiry | `boundaries_tests::given_a_revision_expired_at_the_read_then_the_one_before_it_is_the_boundary`, `latest_schema_tests::given_the_last_boundary_expired_then_the_read_starts_from_the_boundary_before_it` |
| m07 | reported start is the boundary, not one below | query_start and resolved_start contracts, server start tests |
| m08 | only the newest event of the type is tried; if the filters refuse it, no boundary | `boundaries_tests::given_no_revision_any_filter_accepts_then_every_event_is_read`, start_tests |
| m09 | boundary from the first filter only | `boundaries_tests::given_two_filters_then_the_read_starts_at_the_latest_revision_either_accepts`, contract, server resume test |
| m13 | no filters gives no boundary | 23 tests |
| c10 | no boundary selects nothing | `boundaries_tests::given_a_filter_with_no_revision_then_the_filter_alone_decides`, contract |
| c14 | boundary at sequence 1 reports 1, not `None` | `start_tests::given_a_latest_schema_type_start_then_it_reports_one_below_the_boundary_for_every_filter_list`, client contract |
| p01 | PostgreSQL boundary from the first filter only | latest_schema contract on PostgreSQL, direct and served |
| p02 | PostgreSQL keeps the last filter's answer, not the highest | same |
| p03 | PostgreSQL keeps the first filter that has an answer | same |
| p20 | PostgreSQL, no filters gives no boundary | `selection_tests`, kit on PostgreSQL, 9 in all |
| p04 | boundary query keeps schema types | `query_sql::tests::given_a_branch_and_a_bound_then_the_boundary_query_is_gos`, contract on PostgreSQL |
| p05 | boundary query drops `to_seq` | `selection_tests::given_an_upper_bound_then_the_boundary_is_the_latest_of_its_type_at_or_below_it`, live start_rule tests |
| p06 | boundary query drops the expiry condition | `query_sql::tests::given_a_branch_and_a_bound_then_the_boundary_query_is_gos` (only that test) |
| p08 | table read `seq >` boundary | query_sql tests, query_match predicate/SQL test, contract |
| p09 | table read selects the boundary row whatever the filters | `query_sql::tests::given_one_boundary_and_two_filters_...`, `basic_tests`, contract |
| p10 | table read with no filters drops the boundary | `query_sql::tests::given_one_boundary_and_no_filters_...`, `selection_tests` |
| p11 | live predicate `>` boundary | `query_match::tests::given_the_fixture_...`, live start_rule tests, contract |
| p12 | live predicate ignores the boundary | same |
| p21 | live predicate selects nothing when there is no boundary | `query_match::tests::given_the_fixture_...`, `start_rule_tests::given_a_type_whose_only_event_is_above_the_watermark_...` |
| p13 | PostgreSQL reports the boundary, not one below | start_position and latest_schema contracts on PostgreSQL |
| p14 | live boundary not lowered to the open's bound | `not_ready_tests`, `start_rule_tests`, contract |
| p15 | live stream that opened on no sequence resolves a boundary at its first poll | `stream_tests::given_a_reader_that_covers_no_sequence_when_latest_streams_open_then_they_deliver_every_later_event`, `not_ready_tests` |
| p16 | live stream reports its position (0), not `boundary_start` | latest_schema contract on PostgreSQL |
| p17 | historical read reports its position (0), not `boundary_start` | same |
| p24 | historical PostgreSQL boundary ignores `to_seq` | `selection_tests::given_an_upper_bound_...`, contract |
| p25 | PostgreSQL boundary at sequence 1 reports 1 | served latest_schema contract |
| p18 | server start frame has no sequence for `LatestOfSchemaType` | server start, query_start and resume tests, client contract |

Every variant of the behaviours the slice adds was refused. No class (a) or
(b) variant survived.

## Class (c) variants that passed

None.

## Outside the slice: one survivor in code the slice renamed

p22 (diff below) removes the guard in `OrderedReader::resolve_boundary` that
keeps a boundary already resolved. A historical `LatestOfSchemaType` read with
no `at_least` then resolves its boundary again at its first poll, so an event
of the type appended between `query_events` and the first poll becomes the
boundary. All 3111 tests pass. The same deletion on the base commit 0142cbf
(`boundaries.is_some()`) also passes the PostgreSQL and testkit tests (the one
failure in that run was the timing test
`listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`,
which hit its deadline under load and has nothing to do with the boundary).
So the gap was there before this slice and does not come from what LB1
adds. It does not count towards the verdict. Had it been in scope it would be
class (a): an author could delete the guard without meaning to, and
applications append while they read. Test that would refuse it: a PostgreSQL
`database_tests` case that makes a historical `LatestOfSchemaType` query
with no `at_least`, appends a later event of the type before the first poll,
and asserts that the boundary, the reported start and the events delivered
are the ones that held when the query was made (the counterpart of
`selection_tests::given_at_least_then_the_boundary_is_read_at_the_first_poll_not_when_the_query_is_made`).
Suggested for `TIDY.md`.

## Diffs of the variants

All diffs are against 2773a666. Only the lines that change are shown.

### c10_no_boundary_selects_nothing
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        self.0.is_none_or(|boundary| metadata.seq >= boundary) && matches_filters(metadata, filters)
+        self.0.is_some_and(|boundary| metadata.seq >= boundary) && matches_filters(metadata, filters)
```
### c14_boundary_one_reports_one
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        Seq::try_from(boundary.get() - 1).ok()
+        Seq::try_from((boundary.get() - 1).max(1)).ok()
```
### m01_ignore_filters
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-                && matches_filters(metadata, &any_schema_type)
+                
```
### m02_keep_schema_types
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-                && matches_filters(metadata, &any_schema_type)
+                && matches_filters(metadata, filters)
```
### m03_gt_boundary
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        self.0.is_none_or(|boundary| metadata.seq >= boundary) && matches_filters(metadata, filters)
+        self.0.is_none_or(|boundary| metadata.seq > boundary) && matches_filters(metadata, filters)
```
### m04_boundary_always
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        self.0.is_none_or(|boundary| metadata.seq >= boundary) && matches_filters(metadata, filters)
+        self.0.is_none_or(|boundary| metadata.seq >= boundary) && (Some(metadata.seq) == self.0 || matches_filters(metadata, filters))
```
### m05_resolve_ignores_to_seq
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-            if within(metadata, to_seq, now)
+            if !metadata.is_expired(now)
```
### m06_resolve_ignores_expiry
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-            if within(metadata, to_seq, now)
+            if to_seq.is_none_or(|to_seq| metadata.seq <= to_seq)
```
### m07_start_at_boundary
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        Seq::try_from(boundary.get() - 1).ok()
+        Some(boundary)
```
### m08_only_latest_of_type
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
+            if within(metadata, to_seq, now) && metadata.schema_type == schema_type {
+                return Ok(Self(None));
+            }
```
### m09_first_filter_only
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-                && matches_filters(metadata, &any_schema_type)
+                && matches_filters(metadata, &any_schema_type[..any_schema_type.len().min(1)])
```
### m13_no_filters_no_boundary
```diff
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
+        if filters.is_empty() { return Ok(Self(None)); }
```
### p01_first_filter_only
```diff
+++ b/crates/gotoes-postgres/src/store/read.rs
-            boundary = boundary.max(first_seq(&context, &rows)?);
+            boundary = boundary.max(first_seq(&context, &rows)?); break;
```
### p02_last_answer
```diff
+++ b/crates/gotoes-postgres/src/store/read.rs
-            boundary = boundary.max(first_seq(&context, &rows)?);
+            boundary = first_seq(&context, &rows)?;
```
### p03_first_some
```diff
+++ b/crates/gotoes-postgres/src/store/read.rs
-            boundary = boundary.max(first_seq(&context, &rows)?);
+            boundary = boundary.or(first_seq(&context, &rows)?);
```
### p04_boundary_schema_types
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-    let mut conditions = filter_conditions(filter, false, &mut args);
+    let mut conditions = filter_conditions(filter, true, &mut args);
```
### p05_boundary_no_to_seq
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-    if let Some(to_seq) = to_seq {
-        conditions.push(format!("seq <= {}", add_seq(&mut args, to_seq.get())));
-    }
+    let _ = to_seq;
```
### p06_boundary_no_expiry
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-    conditions.push(NOT_EXPIRED.to_owned());
```
### p08_from_boundary_gt
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-        None => format!("seq >= {placeholder}"),
-        Some(filters) => format!("(seq >= {placeholder} AND {filters})"),
+        None => format!("seq > {placeholder}"),
+        Some(filters) => format!("(seq > {placeholder} AND {filters})"),
```
### p09_from_boundary_or
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-        Some(filters) => format!("(seq >= {placeholder} AND {filters})"),
+        Some(filters) => format!("(seq = {placeholder} OR (seq > {placeholder} AND {filters}))"),
```
### p10_no_filters_no_boundary
```diff
+++ b/crates/gotoes-postgres/src/query_sql.rs
-        None => format!("seq >= {placeholder}"),
+        None => { let _ = placeholder; "TRUE".to_owned() }
```
### p11_match_gt
```diff
+++ b/crates/gotoes-postgres/src/query_match.rs
-        .is_none_or(|boundary| metadata.seq >= boundary)
+        .is_none_or(|boundary| metadata.seq > boundary)
```
### p12_match_ignore_boundary
```diff
+++ b/crates/gotoes-postgres/src/query_match.rs
-        .is_none_or(|boundary| metadata.seq >= boundary)
+        .is_none_or(|_| true)
```
### p13_boundary_start_no_minus
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
-            .map_or(0, |boundary| boundary.get() - 1)
+            .map_or(0, gotoes::Seq::get)
```
### p14_live_unlowered
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
-            (Start::LatestOfSchemaType(_), Some(bound)) => self.start_below(bound).await?,
+            (Start::LatestOfSchemaType(_), Some(_)) => { self.resolve_boundary().await?; self.resolve_start().await? }
```
### p15_live_none_unbounded
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
+            (Start::LatestOfSchemaType(_), None) => { self.resolve_boundary().await?; self.resolve_start().await? }
```
### p16_live_reports_position
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
-            Start::LatestOfSchemaType(_) => self.boundary_start(),
```
### p17_hist_reports_start
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
-        if matches!(self.selection.start, Start::LatestOfSchemaType(_)) {
-            return Ok(self.boundary_start());
-        }
```
### p18_no_sequence_for_latest
```diff
+++ b/crates/gotoes-server/src/routes/window.rs
-    !matches!(start, Start::Time(_) | Start::Interval(_))
+    !matches!(start, Start::Time(_) | Start::Interval(_) | Start::LatestOfSchemaType(_))
```
### p20_no_filters_none
```diff
+++ b/crates/gotoes-postgres/src/store/read.rs
-        let branches = if filters.is_empty() {
-            &every_event[..]
-        } else {
-            filters
-        };
+        let _ = &every_event; let branches = filters;
```
### p21_match_no_boundary_nothing
```diff
+++ b/crates/gotoes-postgres/src/query_match.rs
+    if selection.boundary == Some(crate::ordered_reader::Boundary(None)) { return false; }
```
### p22_reresolve
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
-        if self.selection.boundary.is_some() {
-            return Ok(());
-        }
```
### p24_hist_ignores_to_seq
```diff
+++ b/crates/gotoes-postgres/src/store/traits.rs
-                .latest_schema_boundary(&selection.filters, schema_type, selection.to_seq)
+                .latest_schema_boundary(&selection.filters, schema_type, None)
```
### p25_pg_boundary_one
```diff
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
-            .map_or(0, |boundary| boundary.get() - 1)
+            .map_or(0, |boundary| (boundary.get() - 1).max(1))
```
