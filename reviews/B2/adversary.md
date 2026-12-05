Commit: ab97cde13d290bf0a989d1f87fbe44603be49126
Verdict: fail

# Slice B2, test adversary, round 1

Base 758acdb. Go reference `gotoes` at d9c89c7. Scope: the slice's own diff
(`git diff 758acdb ab97cde -- . ':!reviews/D1b' ':!crates/gotoes-projection/src'`).

Method: a detached worktree at the commit in the scratch directory. Each
variant was applied alone, then
`cargo nextest run --workspace --all-targets --no-fail-fast` was run with
`CARGO_BUILD_JOBS=4` under `timeout 900`, and the tree was restored. The
baseline run passed all 1905 tests. The worktree has been removed. The
original tree was not edited apart from this report.

## Survivors

### 1 and 2. The operation text for an unknown start or delivery is swapped (class b)

`crates/gotoes-client/src/unsupported_query.rs`, `operation`:

```diff
-        UnsupportedReason::UnknownDelivery => {
-            "a query delivery this client does not know".to_owned()
+        UnsupportedReason::UnknownDelivery => {
+            "a query start this client does not know".to_owned()
```

```diff
-        UnsupportedReason::UnknownStart => "a query start this client does not know".to_owned(),
+        UnsupportedReason::UnknownStart => "a query delivery this client does not know".to_owned(),
```

No test caught either variant. The slice rewrote these texts into the new
`operation` function, which now gives both the error's text and the
operation of the `NotSupported` that `detail()` returns. Neither text is
tested. `query_request::given_a_filter_the_wire_cannot_carry_...` covers
only `NoOwners` and `EmptyNamespace`, and `tests/public_api.rs` matches the
reason without reading the text. An author who copied one arm and forgot to
edit it would make this mistake. Today it changes nothing an application
can reach: `query.rs:104` and `query.rs:156` are the `_` arms over the
`#[non_exhaustive]` `Delivery` and `Start`, and the client handles every
current variant of both. It is class (b), not (c).

Test needed: a unit test in `gotoes-client` (for example
`src/unsupported_query_tests.rs`) that builds
`UnsupportedQuery::new(UnsupportedReason::UnknownStart)` and
`UnsupportedQuery::new(UnsupportedReason::UnknownDelivery)`. For each, it
should assert the full text and that `detail()` is
`StoreErrorDetail::NotSupported` with the expected `operation`.

### Noted, but not counted toward the verdict: the memory store's operation for an unknown delivery

```diff
-            _ => QueryStream::refused(Error::NotSupported(NotSupported::new("this delivery"))),
+            _ => QueryStream::refused(Error::NotSupported(NotSupported::new("this start"))),
```

(`crates/gotoes-memorystore/src/query.rs`.) This also passed. The string is
the same as at base; the slice only changed the type that wraps it. The arm
is the `_` arm over `Delivery`, which no input can reach in this workspace,
so no test can refuse the variant until `gotoes` adds a variant to
`Delivery`. I have not counted it toward the verdict, and it needs no test
now. The same applies to `"this start"` in `selection.rs`.

## Class (c) variants that passed

None.

## Equivalent variants (not survivors)

- `cl_enf_naz` in `refusal_detail.rs`:
  `EventNotFound::new(none_at_zero(*sequence).ok()??)` in place of
  `Seq::try_from(*sequence).ok()?`.
- `cl_snc_wanted_naz`: the same change for `SequenceNotCommitted`'s
  `wanted`.

Both give `None` for 0 and for negative values, and the same `Seq` for 1 or
above, so they behave the same as the original.

## Variants killed

Each line gives the variant, then a test that failed.

`gotoes` error types (`go_types.rs`, `read_types.rs`):

- `go_seq` maps `None` to 1: `go_types_tests::given_an_existing_event_then_the_text_names_its_sequence_or_0_for_none` (and others).
- `detail()` returns `None`, tried separately for each of the seven types: for each type, `go_types_tests` (`EventEvicted` in `given_an_evicted_event_then_the_text_names_it_and_the_oldest`), plus `memorystore error::tests::given_a_variant_holding_one_of_gos_types_then_its_detail_is_the_held_one` and the server's `error_body_detail_tests`.
- `EventEvicted` kind is `EventNotFound`, and `EventAlreadyExists` kind is `IdempotencyConflict`: the matching `go_types_tests`.
- `ReplicaBehind`, `EventEvicted` and `SequenceNotCommitted` texts have their two sequences swapped: the matching `go_types_tests`.

Provided methods of `StoreError` (`store_error.rs`):

- `existing_seq` with the `IdempotencyConflict` arm dropped: `go_types_tests::given_a_conflict_then_the_text_names_the_sequence_and_reason_and_both_are_read_back`, `errors memory::given_a_conflict_...`.
- `existing_seq` with the held-error branch skipped: `backoff::tests::given_each_back_off_error_...`, `details::given_a_conflict_with_another_reason_then_its_sequence_is_still_given`.
- `existing_seq` reads only the held error: `go_types_tests::given_an_existing_event_directly_once_or_twice_wrapped_...`.
- `conflict_reason` reads only the held error: `go_types_tests::given_a_conflict_directly_once_or_twice_wrapped_...`.
- `conflict_reason` with the held-error branch skipped: `encoded_payload::tests::given_an_error_holding_a_store_error_then_it_passes_its_reason_and_position_through`.
- `detail` provided as `None`: `details::given_a_read_refused_then_the_detail_holds_the_bodys_sequences` (and others).
- `batch_position` provided as `None`: `encoded_payload::tests::given_a_preparing_error_then_its_batch_position_is_the_events`, `details::given_a_conflict_then_its_reason_and_position_are_given`.

Wrappers that return `None` from `held_store_error`:

- `BackoffError`: `backoff::tests::given_each_back_off_error_...`.
- `SnapshotError`: `go_types_tests::given_an_existing_event_directly_once_or_twice_wrapped_...`.
- `gotoes_protocol::Error`: `seq_ref::tests::given_a_refused_reference_then_its_batch_position_is_the_events_in_both_errors`.
- `gotoes::Error`: `encoded_payload::tests::given_a_preparing_error_then_its_batch_position_is_the_events`.
- `gotoes_client::Error`: `append::given_an_identical_retry_then_the_error_carries_the_original_sequence`.
- `gotoes_memorystore::Error`: `error::tests::given_a_variant_holding_one_of_gos_types_then_its_detail_is_the_held_one`.

Memory store (`gotoes-memorystore/src/error.rs`):

- `batch_position` `_ => None`: `error::tests::given_a_preparing_error_then_its_batch_position_is_the_events`.
- `held()` without `EventNotFound`: `error::tests::given_each_error_then_its_text_and_kind_are_gos`.
- `held()` without `NotSupported`: `error::tests::given_a_variant_holding_one_of_gos_types_...`.
- `source` `_ => None`: `append::tests::given_a_payload_that_cannot_be_encoded_then_the_error_passes_the_preparations_text_source_and_kind_through`.
- `Display` without the held-error branch, or only `Prepare` passed through: `error::tests::given_a_conflict_then_the_text_names_its_sequence_and_reason`.

Server (`error_body.rs`):

- Kind-agreement filter dropped: `error_body_detail_tests::given_a_detail_of_another_kind_then_no_field_is_taken_from_it_and_it_is_internal`.
- `wanted` and `highest` swapped: `error_body_detail_tests::given_a_detail_held_by_a_wrapper_...`, `errors memory::given_a_read_above_the_highest_sequence_...`.
- `wanted` and `reached` swapped: `error_body_detail_tests::given_a_replica_behind_...`.
- Empty endpoint: the same test.
- `NotSupported` or `ReplicaBehind` dropped from the match: `error_body_detail_tests::given_an_operation_not_supported_then_it_is_sent`, `..._given_a_replica_behind_...`.
- `go_seq` maps `None` to 1: `errors memory::given_a_read_of_a_store_with_no_sequence_then_highest_comes_back_as_none`.

Client decoding (`refusal_detail.rs`, `refusal.rs`, `unsupported_query.rs`):

- `EventAlreadyExists` requires a sequence of 1 or above: `details::given_0_for_a_duplicates_sequence_then_it_is_none`.
- `none_at_zero` maps a negative value to `None`: `details::given_a_value_the_type_cannot_hold_...`.
- Bad `highest` or `reached` treated as `None`: the same test.
- An unknown reason defaults to `PayloadDiffers`: `details::given_a_conflict_with_another_reason_...`.
- Empty endpoint or operation: `details::given_a_read_refused_...`, `details::given_an_event_not_found_or_not_supported_...`.
- `batch_position` with the `InvalidSeqRef`, `EventAlreadyExists` or `IdempotencyConflict` arm dropped: `details::given_each_kind_with_a_position_then_it_is_the_batch_position`.
- `UnsupportedQuery::detail` returns `None`: `query_request::given_a_filter_the_wire_cannot_carry_then_it_is_not_supported_and_nothing_is_sent`.
- `NoOwners` operation without the filter index: the same test and `public_api::given_only_public_items_then_a_query_the_wire_cannot_carry_is_not_supported`.

`EventMetadata` builder (`builder.rs`):

- `new` sets a non-default origin: `builder_tests::given_no_origin_then_it_is_the_default_and_with_origin_sets_it_and_nothing_else`.
- `with_origin` does nothing: the same test, and `append::idempotency_tests::given_an_identical_key_and_payload_with_another_origin_...`.
- `owner` and `namespace` swapped, or `aggregate_type` and `aggregate_id` swapped: memory store append and query tests.
