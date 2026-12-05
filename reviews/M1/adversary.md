Commit: f365067235189ae5ce45b1a3e6c00ea81936fd75
Verdict: capped

# Test adversary, slice M1, round 2 (the last)

Reviewed f365067. Round 1 reviewed a599552 (report committed at cc6738f).
Go reference: `gotoes` at d9c89c7, `memorystore/`. Each attempt was applied
alone in a scratch worktree and tested with
`cargo nextest run -p gotoes-memorystore` (118 tests). The baseline passes.

The seven round-1 survivors are now all refused. Five new wrong
implementations passed: three of class (a) and two of class (b). They come
from two gaps: erasure matches the aggregate scope exactly, and the
latest-schema boundary matches the schema type exactly, but no test holds a
neighbour that a weaker comparison would also match. Under the two-round cap
the verdict is `capped`.

## Round-1 survivors, re-run

| Round-1 attempt | Now refused by |
|---|---|
| 1. AfterSeq ignores the filters | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| 2. Time start ignores the filters | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned`, `..._given_an_interval_start_and_a_filter_...` |
| 3. LatestN cuts before filtering | `query::start_tests::given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts` |
| 4. One boundary for every filter | `query::latest_schema_tests::given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned` |
| 5. Stored repeat compared as written | `append::seq_ref_tests::given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts` |
| 6. Live query from now returns an empty read | `query::tests::given_an_unstarted_store_when_a_live_query_is_read_with_each_start_then_it_is_refused_as_not_started` |
| 7. Expiry `<=` changed to `<` | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |

## New wrong implementations that passed

### 8. Erasure matches the aggregate ID by prefix. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/erasure.rs
+++ b/crates/gotoes-memorystore/src/erasure.rs
@@ impl MemoryStore {
-                && metadata.aggregate_id == scope.aggregate_id
+                && metadata.aggregate_id.starts_with(scope.aggregate_id)
```

No test caught it. Erasing `delivery-1` also erases `delivery-10`,
`delivery-11` and so on, with their keys. That is another customer's events,
gone without being asked for. In
`erasure::aggregate_tests::given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go`,
the neighbours differ from the target by suffix (`child-1` against
`child-2`), so none of them starts with the target. Go compares with `==`.
Test needed: in that test, a neighbour whose aggregate ID extends the target's
(`child-10`). It must be kept.

### 9. Erasure matches every part of the scope by prefix. Class (a)

```diff
-            metadata.owner == scope.owner
-                && metadata.namespace == scope.namespace
-                && metadata.aggregate_type == scope.aggregate_type
-                && metadata.aggregate_id == scope.aggregate_id
+            metadata.owner.starts_with(scope.owner)
+                && metadata.namespace.starts_with(scope.namespace)
+                && metadata.aggregate_type.starts_with(scope.aggregate_type)
+                && metadata.aggregate_id.starts_with(scope.aggregate_id)
```

No test caught it. The neighbours' owner, namespace and aggregate type do not
start with the target's (`family-a`/`family-b`, `dino`/`other`,
`child_log`/`profile`). The variant erases another owner's events, for
example `team:acme` against `team:acme-eu`.
Test needed: one neighbour for each part whose value extends the target's
(`family-a2`, `dino2`, `child_log_v2`, `child-10`). Each must be kept.

### 10. Erasure matches the aggregate ID without regard to case. Class (b)

```diff
-                && metadata.aggregate_id == scope.aggregate_id
+                && metadata.aggregate_id.eq_ignore_ascii_case(scope.aggregate_id)
```

No test caught it. The variant erases an aggregate whose ID differs from the
target's only in case (`Child-1`). It is class (b): IDs that differ only in
case are not a realistic input for most applications, but writing this
comparison takes no intent.
Test needed: a neighbour `child-1` with a different case (`Child-1`). It must
be kept.

### 11. Latest-schema boundary matches the schema type by prefix. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/latest_schema.rs
+++ b/crates/gotoes-memorystore/src/latest_schema.rs
@@ impl LatestSchemaBoundaries {
-                            && event.metadata.schema_type == schema_type
+                            && event.metadata.schema_type.starts_with(schema_type)
```

No test caught it. Versioned schema types (`quote_rollup_v1`,
`quote_rollup_v10`) are what applications send. In this variant a read
`LatestOfSchemaType("quote_rollup_v1")` starts from the last
`quote_rollup_v10` when that is the later event, and so leaves out the
`v1` boundary and the events between them. No latest-schema test holds two
schema types where one is a prefix of the other.
Test needed: a store holding a boundary of type `T`, later events, then an
event whose type extends `T` (`T` + `0`). A read from the latest `T` must
start at the `T` boundary.

### 12. Latest-schema boundary matches the schema type without regard to case. Class (b)

```diff
-                            && event.metadata.schema_type == schema_type
+                            && event.metadata.schema_type.eq_ignore_ascii_case(schema_type)
```

No test caught it. Schema types that differ only in case are not a realistic
input, so it is class (b).
Test needed: as for attempt 11, with the later event's type spelt in a
different case.

## Class (c) variants that passed

None.

## Equivalent attempts (passed, not wrong)

- `add_event` takes the last sequence of its result, not the first. A batch
  of one has one sequence.
- `next_seq` with `wrapping_add` in place of `checked_add`. Adding a
  position below `i64::MAX` and 1 to a value at most `i64::MAX` wraps only
  to a negative value. `Seq::try_from` refuses that, which gives
  `SequencesExhausted` as before.

## New attempts that were caught

| Attempt | Caught by (one of) |
|---|---|
| `to_seq` ignored for every start | `query::start_tests::given_only_an_upper_bound_when_read_then_events_up_to_it_are_returned` |
| in-batch repeat reports the last batch sequence | `append::batch_tests::given_an_id_repeated_with_the_same_payload_within_the_batch_when_appended_then_it_already_exists_at_no_sequence` |
| commit keeps the first `highest` | `append::tests::given_events_appended_one_by_one_then_each_takes_the_next_sequence` |

Every attempt that round 1 caught is unaffected by this round's library
changes. The only library changes are `add_event`, which now takes its
sequence from the append's result, and documentation.

## Entries for TIDY.md

1. `reviews/M1/adversary.md`, attempt 8, class (a): erasure matching the
   aggregate ID by prefix passes. The test that would refuse it: a neighbour
   in
   `erasure::aggregate_tests::given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go`
   whose aggregate ID extends the target's (`child-10`), which must be kept.
2. `reviews/M1/adversary.md`, attempt 9, class (a): erasure matching owner,
   namespace and aggregate type by prefix passes. The test that would refuse
   it: neighbours in the same test whose owner, namespace and aggregate type
   each extend the target's (`family-a2`, `dino2`, `child_log_v2`), each of
   which must be kept.
3. `reviews/M1/adversary.md`, attempt 10, class (b): erasure matching the
   aggregate ID without regard to case passes. The test that would refuse
   it: a neighbour `Child-1` in the same test, which must be kept.
4. `reviews/M1/adversary.md`, attempt 11, class (a): the latest-schema
   boundary matching the schema type by prefix passes. The test that would
   refuse it: in `query::latest_schema_tests`, a boundary of type `T`
   followed by an event of type `T0`, where the read from the latest `T`
   must start at the `T` boundary.
5. `reviews/M1/adversary.md`, attempt 12, class (b): the latest-schema
   boundary matching the schema type without regard to case passes. The
   test that would refuse it: as entry 4, with the later event's type in a
   different case.
