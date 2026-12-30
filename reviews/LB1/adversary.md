Commit: 2773a666c4ecdd5e7e659d21d97f1cb06d104714
Verdict: pass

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
