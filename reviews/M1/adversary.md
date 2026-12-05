Commit: ae93b3a613e42ca6cbd2045d850bba34a7ef1504
Verdict: capped

# Test adversary, slice M1, round 2 (the last), confirm pass on the merge

Reviewed ae93b3a, the merge of origin/main (2b013f6, slices E2b and I7) into
slice M1. This pass is not a new search. It checks the memory store's changed
lines (`git diff 9f51a75 ae93b3a -- crates/gotoes-memorystore`: the append now
prepares through `gotoes::BatchContext`, and expiries are built with
`ErasureConfig::at`), and it re-runs every survivor of rounds 1 and 2. Each
attempt was applied alone in a scratch worktree and tested with
`cargo nextest run -p gotoes-memorystore` (120 tests). The baseline passes.

Every earlier survivor is still refused. Two wrong implementations of the
batch context pass: one of class (a) and one of class (b). The class (a) gap
is older than the merge. Before it, the same time was passed as
`PreparedEvent::prepare`'s `now` argument, and no test checked it then; round
2 missed it. Under the two-round cap the verdict is `capped`.

## Wrong implementations of the changed lines that passed

### 13. The batch time is not passed to the context. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/append.rs
+++ b/crates/gotoes-memorystore/src/append.rs
@@ impl MemoryStore {
         let mut batch = Batch::new(state, OffsetDateTime::now_utc());
-        let mut context = BatchContext::new(DEFAULT_OWNER, batch.now, self.markers());
+        let mut context = BatchContext::new(DEFAULT_OWNER, OffsetDateTime::UNIX_EPOCH, self.markers());
```

No test caught it. The context's time is used only for the ULID of an event
appended without an ID. In this variant every such ID carries a 1970
timestamp, so IDs no longer sort by when the event was appended. That is
every append without an ID, an input applications send. The only test of the
default ID,
`append::tests::given_parameters_without_owner_namespace_or_id_when_appended_then_the_defaults_are_stored`,
checks its length (26) and nothing else.

I confirmed it with a probe test, which passes on ae93b3a and fails on this
variant. The probe decodes the ULID's first ten Crockford base-32 characters
as milliseconds and checks that the value lies between clock readings taken
before and after the append:

```rust
let alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
let ms = id[..10].chars().fold(0_i128, |acc, c| acc * 32 + alphabet.find(c).unwrap() as i128);
assert!((before_ms..=after_ms).contains(&ms));
```

Test needed: in that test, the ULID's time is within `before..=after`, to
the millisecond.

### 14. A batch context made for each event. Class (b)

```diff
-        let mut context = BatchContext::new(DEFAULT_OWNER, batch.now, self.markers());
+        let mut context = BatchContext::new(DEFAULT_OWNER, batch.now, self.markers());
+        let _ = &mut context;
         for (position, params) in events.into_iter().enumerate() {
+            let mut context = BatchContext::new(DEFAULT_OWNER, batch.now, self.markers());
             let prepared = PreparedEvent::prepare(position, params, &mut context)?;
```

No test caught it. With a fresh context per event, the set of markers handed
out resets at each event, so two events of a batch can be given the same
marker. A marker source that repeats across events is then no longer refused
with `MarkerSourceRepeats`. I confirmed it with a probe test, which passes on
ae93b3a and fails on this variant. The probe uses `store_with_marker(FIXED_MARKER)`
and a batch `[noted(None), noted(Some(0)), noted(Some(0))]`; the append must
be refused.

The difference in results arises only from a marker source that repeats.
`with_marker_source` is crate-private, and `MemoryStore::new` always uses
`random_seq_ref_marker`. With that source, a repeat across events is a
collision of random draws. Even then the stored result is the same, because
each event is patched against its own markers and in-batch repeats are
compared on the as-written form. That makes it class (b), not (a). It is not
class (c): moving the constructor into the loop takes no intent.

Test needed: the probe above, in `append/seq_ref_tests.rs`.

## Changed lines: attempts that were caught

| Attempt | Caught by (one of) |
|---|---|
| Context given the owner `""` | `append::tests::given_parameters_without_owner_namespace_or_id_when_appended_then_the_defaults_are_stored` |
| Context given `random_seq_ref_marker` in place of the store's source | `append::seq_ref_tests::given_a_marker_whose_digits_are_in_another_field_when_appended_then_it_is_refused_and_nothing_is_stored` |
| `ErasureConfig::default()` in place of `ErasureConfig::at(expires_at)` | `append::tests::given_parameters_with_every_field_when_appended_then_each_is_stored` |
| `ErasureConfig::at(created)` in place of `ErasureConfig::at(expires_at)` | `query::tests::given_an_event_expiring_later_when_read_then_it_is_returned_by_sequence_and_query` |

Passed but not wrong: the context given a second `OffsetDateTime::now_utc()`
reading in place of `batch.now`. The ULID's time then differs from `created`
by the time between the two readings, and no contract ties them together.

## Survivors of rounds 1 and 2, re-run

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

## Class (c) variants that passed

None, in any round.

## Entries for TIDY.md

1. `reviews/M1/adversary.md`, attempt 13, class (a): a memory store that
   gives `BatchContext` a constant time in place of the batch's (so
   generated ULIDs do not carry the append's time) passes. The test that
   would refuse it: in
   `append::tests::given_parameters_without_owner_namespace_or_id_when_appended_then_the_defaults_are_stored`,
   decode the ULID's first ten characters as milliseconds and assert they
   lie within `before..=after`.
2. `reviews/M1/adversary.md`, attempt 14, class (b): a memory store that
   makes a `BatchContext` for each event, so markers are unique only per
   event, passes. The test that would refuse it: in
   `append/seq_ref_tests.rs`, a store built with
   `store_with_marker(FIXED_MARKER)` refuses a batch in which two events
   each carry a reference.
