Commit: 7c0c599f9cb793c3e7ff72386df5b0e9538da52d
Verdict: capped

# Test adversary, slice M1, round 2 (the last), confirm pass

Reviewed 7c0c599. This pass is not a new search. From 352e30c to 7c0c599,
`crates/` changes in two places: `impl Default for MemoryStore` now builds
the store itself where it used to call `MemoryStore::new`, and the two
interval tests use a 1 s window after a 1.5 s wait. The pass re-runs attempts
1 to 14 and checks the changed lines. Each attempt was applied alone in a
scratch worktree and tested with `cargo nextest run -p gotoes-memorystore`
(122 tests). The baseline passes.

Attempts 1 to 14 are all still refused, and the wider interval window opens
nothing in this crate. The new `Default` body does open a gap. Before this
commit it called `new`, so every test of `new` covered it. Now it repeats
`new`'s construction, and the only test of it
(`append::tests::given_a_default_store_then_it_is_empty_and_appends_from_sequence_1`)
appends one event without a reference to one default store. Three wrong
bodies pass, all class (a), so under the two-round cap the verdict is
`capped`.

## Wrong implementations of the changed lines that passed

### 15. `Default` builds the store with a marker source that fails. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/store.rs
+++ b/crates/gotoes-memorystore/src/store.rs
@@ impl Default for MemoryStore {
         Self {
             state: Arc::default(),
-            markers: Arc::new(random_seq_ref_marker),
+            markers: Arc::new(|| Err(DrawMarkerError::MarkerSourceRepeats)),
         }
```

No test caught it. A default store refuses every event that carries a
sequence reference. An application that builds its store with
`MemoryStore::default()`, or that derives `Default` on a type holding one,
cannot append a batch that uses references. It is not class (c): the body is
now a hand-written copy of `new`'s construction, and giving it the wrong
source takes no intent.

### 16. `Default` builds the store with a constant marker. Class (a)

```diff
-            markers: Arc::new(random_seq_ref_marker),
+            markers: Arc::new(|| Ok(gotoes::MIN_SEQ_REF_MARKER)),
```

No test caught it. This is the fixed-marker source that the tests use,
copied into `Default`. On a default store, a batch in which two events each
carry a reference is refused with `MarkerSourceRepeats`. So is a payload
that holds the marker's digits elsewhere.

### 17. `Default` hands out one shared store. Class (a)

```diff
     fn default() -> Self {
+        static SHARED: std::sync::LazyLock<Arc<RwLock<State>>> = std::sync::LazyLock::new(Arc::default);
         Self {
-            state: Arc::default(),
+            state: Arc::clone(&SHARED),
             markers: Arc::new(random_seq_ref_marker),
         }
```

No test caught it. Every default store then holds the same events, so two
tests or two components that each take `MemoryStore::default()` see each
other's appends and idempotency keys. Only one test makes a default store,
so nothing sees the sharing. The edit is deliberate, but it does not single
out an input, hide behind an unreachable check, or know a test's values, so
it is not class (c).

Test needed for attempts 15 to 17, one test: two stores from
`MemoryStore::default()` are independent (an append to one is not read from
the other), and a default store appends a batch in which two events each
carry a reference, and each reads back as the sequence it names.

## Changed lines: attempts that were caught or are equivalent

| Attempt | Result |
|---|---|
| `new` calling `Self::default()` | Equivalent: `default` now builds the same store. |
| Time start `>` for `>=` (the arm an interval read takes after `resolve_time_start`) | Refused by `query::start_tests::given_a_start_at_an_events_creation_time_in_another_zone_when_read_then_it_and_later_events_are_returned` |
| Interval not resolved (`resolve_time_start` dropped) | Refused by `query::start_tests::given_events_outside_and_inside_an_interval_when_read_then_only_the_window_is_returned` and `..._given_an_interval_start_and_a_filter_...` |

The wider window weakens no check in this crate. The interval's arithmetic
is `gotoes`'s `resolve_time_start`, and this crate's only code on the path
is the `Start::Time` arm, which the exact creation-time test pins.

## Attempts 1 to 14, re-run

| Attempt | Class | Refused by |
|---|---|---|
| 1. AfterSeq ignores the filters | (a) | `query::start_tests::given_a_start_after_a_sequence_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned` |
| 2. Time and Interval starts ignore the filters | (a) | `query::start_tests::given_a_time_start_and_a_filter_when_read_then_only_later_events_the_filter_accepts_are_returned`, `..._given_an_interval_start_and_a_filter_...` |
| 3. LatestN cuts before filtering | (a) | `query::start_tests::given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts` |
| 4. One latest-schema boundary for every filter | (a) | `query::latest_schema_tests::given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned` |
| 5. Stored repeat compared as written | (a) | `append::seq_ref_tests::given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts` |
| 6. Live query from now returns an empty read | (a) | `query::tests::given_an_unstarted_store_when_a_live_query_is_read_with_each_start_then_it_is_refused_as_not_started` |
| 7. Expiry `<=` changed to `<` | (b) | `query::tests::given_an_expiry_then_an_event_is_hidden_from_that_instant_and_shown_before_it` |
| 8. Erasure: aggregate ID matched by prefix | (a) | `erasure::aggregate_tests::given_neighbours_whose_parts_extend_or_differ_in_case_from_the_targets_when_erased_then_each_is_kept` |
| 9. Erasure: owner, namespace or aggregate type matched by prefix (each alone) | (a) | same test |
| 10. Erasure: aggregate ID matched without regard to case | (b) | same test |
| 11. Latest-schema boundary: schema type matched by prefix | (a) | `query::latest_schema_tests::given_later_events_whose_schema_types_extend_or_differ_in_case_from_the_boundarys_then_neither_is_a_boundary` |
| 12. Latest-schema boundary: schema type matched without regard to case | (b) | same test |
| 13. `BatchContext` given `UNIX_EPOCH` in place of the batch time | (a) | `append::tests::given_events_without_ids_when_appended_then_each_ids_time_is_the_appends` |
| 14. A `BatchContext` made for each event | (b) | `append::seq_ref_tests::given_a_marker_source_that_repeats_when_two_events_of_a_batch_each_carry_a_reference_then_the_second_is_refused` |

## Class (c) variants that passed

None, in any round.

## Entries for TIDY.md

1. `reviews/M1/adversary.md`, attempt 15, class (a): a `Default for
   MemoryStore` whose marker source fails passes, so a default store
   refuses every sequence reference. The test that would refuse it: a
   default store appends a batch in which two events each carry a
   reference, and each reads back as the sequence it names.
2. `reviews/M1/adversary.md`, attempt 16, class (a): a `Default for
   MemoryStore` with a constant marker source passes. The test that would
   refuse it: the same test as entry 1.
3. `reviews/M1/adversary.md`, attempt 17, class (a): a `Default for
   MemoryStore` that hands out one shared state passes. The test that would
   refuse it: two stores from `MemoryStore::default()` are independent; an
   append to one is not read from the other.
