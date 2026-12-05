Commit: a5995525df700b938b8bbc894e0ab73cc0495539
Verdict: fail

# Test adversary, slice M1, round 1

Base 795ec5c, reviewed a599552. Go reference: `gotoes` at d9c89c7, `memorystore/`.
Each attempt was applied alone in a scratch worktree and tested with
`cargo nextest run -p gotoes-memorystore` (108 tests). The baseline passes.

Seven wrong implementations passed. Six are class (a) and one is class (b),
so the verdict is fail. Two more attempts passed but are not wrong: they are
equivalent for every input that can reach them (see "Equivalent attempts").

## Wrong implementations that passed

### 1. AfterSeq start ignores the filters. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
@@ fn select<'a>(
         Start::AfterSeq(after) => in_range
             .filter(|event| {
-                event.metadata.seq > *after && matches_filters(&event.metadata, filters)
+                event.metadata.seq > *after
             })
```

No test caught it. A read after a sequence returns every aggregate's events,
whatever the filter asks for. Every start test for `AfterSeq` uses no
filter, or a filter that every stored event matches.
Test needed: a read with `Start::AfterSeq` and a filter (for example
`with_aggregate_ids(["delivery-1"])`) over a store that also holds events the
filter leaves out after that sequence. The read must return only the
matching ones.

### 2. Time start ignores the filters. Class (a)

```diff
         Start::Time(from) => in_range
             .filter(|event| {
-                event.metadata.created >= *from && matches_filters(&event.metadata, filters)
+                event.metadata.created >= *from
             })
```

No test caught it. This also covers `Start::Interval`, which is resolved to
`Start::Time` before the read.
Test needed: a read with `Start::Time` (and one with `Start::Interval`) and a
filter that leaves out some of the events created after the time.

### 3. LatestN cuts before filtering. Class (a)

```diff
         Start::LatestN(latest) => {
-            let matching: Vec<&Event> = in_range
-                .filter(|event| matches_filters(&event.metadata, filters))
-                .collect();
+            let matching: Vec<&Event> = in_range.collect();
             let keep = usize::try_from(latest.get()).unwrap_or(usize::MAX);
             let skip = matching.len().saturating_sub(keep);
-            matching.into_iter().skip(skip).collect()
+            matching.into_iter().skip(skip).filter(|event| matches_filters(&event.metadata, filters)).collect()
         }
```

No test caught it. Go (`store.go`, `QueryEvents`) collects the matching
events and then keeps the last N. This variant keeps the last N stored
events and then filters them, so it returns fewer than N, or none, when other
aggregates' events come last. The crate's own doctest (`lib.rs`) passes only
because every event in it matches.
Test needed: `Start::LatestN(n)` with a filter, over a store where events the
filter leaves out are among the last n stored. The read must return the last
n matching events.

### 4. Latest-schema read uses one boundary for every filter. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/latest_schema.rs
+++ b/crates/gotoes-memorystore/src/latest_schema.rs
     pub(crate) fn selects(&self, event: &Event) -> bool {
         let seq = event.metadata.seq;
-        self.branches.iter().any(|(filter, boundary)| {
+        let min = self.branches.iter().filter_map(|(_, b)| *b).min();
+        self.branches.iter().any(|(filter, _)| { let boundary = &min;
```

No test caught it. This variant starts every filter at the earliest of the
filters' boundaries, where it should start each filter at its own.
`given_scopes_with_different_boundaries_then_each_filter_contributes_its_own_boundary_and_tail`
does not refuse it: its only event that must be left out (`a-before`) comes
before both boundaries. I confirmed it with a probe test, which passes on
a599552 and fails on this variant:

```rust
boundary(&store, "b-boundary", "scope-b", "rollup");
tail(&store, "a-between", "scope-a", "domain");
boundary(&store, "a-boundary", "scope-a", "rollup");
tail(&store, "a-tail", "scope-a", "domain");
// expected ["b-boundary", "a-boundary", "a-tail"]; the variant also returns "a-between"
```

Test needed: the probe above. It is a scope-a event placed between scope-b's
boundary and scope-a's boundary.

### 5. A repeat of a stored key is compared as written, not as patched. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/append.rs
+++ b/crates/gotoes-memorystore/src/append.rs
         if let Some(stored) = self.stored(&prepared.key) {
-            return Err(duplicate(&prepared.schema_type, &patched, stored));
+            return Err(duplicate(&written.schema_type, &written.data, stored));
         }
```

No test caught it. Go (`append.go`) compares a stored key with the patched
data, in which each reference holds the sequence it was given. This variant
compares it with the batch positions. The two forms differ only when the
repeated event holds a sequence reference. The one test of a stored repeat
with a reference
(`given_a_repeat_of_a_stored_referencing_event_whose_literal_equals_its_stored_sequence_then_it_already_exists`)
retries with a literal, which is the same in both forms. When a batch position
equals the stored sequence, a retry whose reference now names a different
event is reported as an identical retry (`EventAlreadyExists`), and the
caller takes its event as stored. Sequences are small in a test or
development store, which is what this crate is for, so the case is
realistic. I confirmed it with a probe test, which passes on a599552 and
fails on this variant:

```rust
store.add_event_batch([
    params(any(AnyRef::Literal(json!("first")))),
    params(any(AnyRef::Reference(EventSeqRef::new(0)))).with_id("repeated"),
])?;                                                    // stored ref = 1
let retry = store.add_event_batch([
    params(any(AnyRef::Literal(json!("c")))).with_id("c"),
    params(any(AnyRef::Literal(json!("d")))).with_id("d"),
    params(any(AnyRef::Reference(EventSeqRef::new(1)))).with_id("repeated"),
]);                                                     // as written ref = 1, patched ref = 4
assert!(matches!(retry, Err(Error::IdempotencyConflict { .. })));
```

Test needed: the probe above, in `append/seq_ref_tests.rs`.

### 6. A live query from now returns an empty read in place of refusing. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
     ) -> Result<Vec<Event>, Error> {
-        if !matches!(options.delivery, Delivery::Historical(_)) {
-            return Err(refuse_delivery(&options.delivery));
-        }
         let now = OffsetDateTime::now_utc();
         let options = options.clone().resolve_time_start(now);
         if options.start == Start::Now {
             return Ok(Vec::new());
         }
+        if !matches!(options.delivery, Delivery::Historical(_)) {
+            return Err(refuse_delivery(&options.delivery));
+        }
```

No test caught it. Go (`store.go`, `QueryEvents`) refuses a live query
(`LiveRefusal`) before it answers `FromNow`. In this variant
`Delivery::Live` with `Start::Now`, a subscription from now, returns
`Ok(vec![])` where it should return `Error::StoreNotStarted`. The caller then
takes the subscription as served.
Test needed: `query_events` with `Delivery::Live` and `Start::Now` returns
`Err(Error::StoreNotStarted)`.

### 7. An event that expires at the read's instant is still visible. Class (b)

```diff
 fn expired(event: &Event, now: OffsetDateTime) -> bool {
     event
         ...
-        .is_some_and(|expires_at| expires_at <= now)
+        .is_some_and(|expires_at| expires_at < now)
 }
```

No test caught it. Go hides an event unless its expiry is after now
(`!ExpiresAt.After(now)`). This variant also returns an event whose expiry
equals the clock reading of the call, to the nanosecond, from
`query_events`, `event_by_seq` and the latest-schema boundary. Applications
cannot aim for that instant, so the variant is class (b). It is not class
(c), because writing `<` for `<=` needs no intent. Testing it needs no clock
knob: `expired` is a private function in `query.rs`, and its tests module
can call it.
Test needed: in `query/tests.rs`, `super::expired(event, t)` is true for an
event whose `expires_at` is `t`, and false for `t - 1ns`. This is the same
pattern as `given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept`
for erasure.

## Class (c) variants that passed

None.

## Equivalent attempts (passed, not wrong)

- `refuse_delivery`, all non-live deliveries mapped to `StoreNotStarted`.
  `Delivery` has only `Historical` and `Live`, so the `_` arm cannot be
  reached.
- `select`, the `_` arm returns `Ok(vec![])` in place of
  `NotSupported`. After `resolve_time_start` and the early `Start::Now`
  return, every `Start` variant has its own arm, so the `_` arm cannot be
  reached.
- `add_event` returns the `next_seq` result after the append, not before.
  The error is the same, because the append refuses with
  `SequencesExhausted` too.
- `PreparedEvent::prepare` is given a clock reading per event, not one per
  batch. `now` only seeds the ULID of an event with no ID, so there is no
  observable contract.
- `SequenceNotCommitted` Display with `{:?}` on the `i64`. It prints the same
  text.

## Attempts that were caught

| Attempt | Caught by (one of) |
|---|---|
| AfterSeq `>=` for `>` | `query::start_tests::given_a_start_after_a_sequence_when_read_then_only_later_events_are_returned` |
| Time `>` for `>=` | `query::start_tests::given_a_start_at_an_events_creation_time_in_another_zone_when_read_then_it_and_later_events_are_returned` |
| LatestN keeps the first n | `query::start_tests::given_more_events_than_the_latest_window_when_read_then_the_last_n_selected_are_returned` |
| LatestN capped at 100 | `query::start_tests::given_a_latest_window_above_a_hundred_when_read_then_it_is_not_capped` |
| to_seq `<` for `<=` | `query::start_tests::given_only_an_upper_bound_when_read_then_events_up_to_it_are_returned` |
| refuse_uncommitted `<=` for `<` | `query::at_least_tests::given_a_sequence_the_store_holds_then_the_read_returns_its_events` |
| refuse_uncommitted passes an empty store | `query::at_least_tests::given_an_empty_store_then_a_read_for_at_least_sequence_1_is_refused_with_no_highest` |
| refuse_uncommitted before the `Now` return | `query::at_least_tests::given_a_read_from_now_asking_for_an_unassigned_sequence_then_it_returns_nothing` |
| event_by_seq ignores expiry | `query::tests::given_an_expired_event_when_read_by_sequence_then_it_is_not_found` |
| `within` ignores expiry | `query::latest_schema_tests::given_the_last_boundary_expired_then_the_read_starts_from_the_boundary_before_it` |
| latest schema: filter schema types not cleared | `..._schema_types_leave_out_the_boundarys_then_the_boundary_and_tail_are_returned` |
| latest schema: to_seq ignored for the boundary | `..._upper_bound_below_the_last_boundary_then_the_read_starts_from_the_last_boundary_within_it` |
| latest schema: boundary must also match the filter | `..._schema_types_leave_out_the_boundarys_then_later_tails_are_returned` |
| latest schema: no boundary selects nothing | `..._a_scope_without_a_boundary_then_the_read_starts_from_the_beginning` |
| latest schema: first boundary, not last | `..._given_two_boundaries_then_the_read_starts_from_the_last` |
| latest schema: branch filter not applied to the boundary | `..._scopes_with_different_boundaries_then_each_filter_contributes_its_own_boundary_and_tail` |
| latest schema: tail not filtered | `..._another_owners_events_after_the_boundary_then_the_tail_holds_only_the_filtered_owners` |
| latest schema: no filters gives no branches | `..._given_two_boundaries_then_the_read_starts_from_the_last` |
| in-batch repeat compared as patched | `append::seq_ref_tests::given_a_referencing_events_key_repeated_with_the_same_payload_then_it_already_exists_at_no_sequence` |
| in-batch repeat not checked | `append::batch_tests::given_an_id_repeated_with_the_same_payload_within_the_batch_when_appended_then_it_already_exists_at_no_sequence` |
| in-batch repeat compared on key only | `append::batch_tests::given_an_id_repeated_with_another_payload_within_the_batch_when_appended_then_it_conflicts_at_no_sequence_and_nothing_is_stored` |
| default owner `""` | `append::tests::given_parameters_without_owner_namespace_or_id_when_appended_then_the_defaults_are_stored` |
| erasure expiry dropped | `append::tests::given_parameters_with_every_field_when_appended_then_each_is_stored` |
| next_seq ignores position | `append::batch_tests::given_a_reference_to_an_earlier_event_when_appended_then_it_reads_back_as_that_events_sequence` |
| created read per event | `append::batch_tests::given_a_batch_when_appended_then_its_events_share_one_created_time` |
| stored repeat reports no sequence | `append::idempotency_tests::given_an_identical_key_and_content_when_retried_then_it_already_exists_at_the_original_sequence` |
| erasable `<=` for `<` | `erasure::expired_tests::given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept` |
| margin added, or no margin | `erasure::expired_tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go` |
| saturation branches swapped | `erasure::tests::given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time` |
| erase ignores owner / namespace / type | `erasure::aggregate_tests::given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go` |
| erase keeps the keys | same, and `..._only_those_before_the_margin_go` |
| erase lowers `highest` | `append::tests::given_events_erased_when_another_is_appended_then_its_sequence_follows_the_highest_assigned` |
| erase count always 0 | `erasure::expired_tests::given_events_expired_long_ago_when_erased_on_demand_then_they_are_removed_and_counted` |
| scope checked out of order | `erasure::aggregate_tests::given_a_scope_with_an_empty_part_when_erased_then_it_is_refused_naming_it_and_nothing_goes` |
| error kinds (NotCommitted, NotSupported, SeqRef, EraseScope, Exhausted) | `error::tests::given_each_error_then_its_text_and_kind_are_gos` and others |
| error sources (SeqRef, Prepare) | `error::tests::given_a_refused_reference_then_the_text_names_the_position_and_the_source_is_the_refusal`, `append::tests::given_a_payload_that_cannot_be_encoded_then_the_error_passes_the_preparations_text_source_and_kind_through` |
| `go_seq` writes -1 for none | `error::tests::given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0` |
| Display texts (NotCommitted as `Option`, Exhausted, PatchedData, SeqRef, NotFound) | `error::tests::given_each_error_then_its_text_and_kind_are_gos` |

## Tests needed

1. AfterSeq with a filter that leaves out later events (attempt 1).
2. Time and Interval starts with such a filter (attempt 2).
3. LatestN with a filter, where events the filter leaves out are among the
   last n stored (attempt 3).
4. Latest schema type with two filters, where an event of the later-boundary
   filter lies between the two boundaries (attempt 4).
5. A stored key repeated in a later batch, with a reference whose batch
   position equals the stored sequence but which names another event. It
   must be `IdempotencyConflict` (attempt 5).
6. A live query from now, refused with `StoreNotStarted` (attempt 6).
7. `expired` at its boundary: expiry equal to `now` is expired (attempt 7).
