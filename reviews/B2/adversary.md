Commit: 35cdca3c960741f5a65c2c35bd05b9376bb94dc9
Verdict: pass

# Slice B2, test adversary, round 2

Round 2 of 2. The code and tests reviewed are those at 8945e0f
(`git diff ab97cde 8945e0f`). 35cdca3 differs from 8945e0f only in one line
of `TIDY.md`, item 13 of the slice B1 entry (checked with
`git diff 8945e0f 35cdca3`). Round 1 was at ab97cde (base 758acdb). Go
reference: `gotoes` at d9c89c7.

Method: a detached worktree at 8945e0f in the scratch directory. Each
variant was applied alone, then
`cargo nextest run --workspace --all-targets --no-fail-fast` was run with
`CARGO_BUILD_JOBS=4` under `timeout 900`, and the tree was restored. The
worktree has been removed. The original tree was not edited apart from this
report.

## Round 1's survivors

1. The unknown delivery's operation text replaced by the unknown start's,
   in `gotoes-client/src/unsupported_query.rs`:
   ```diff
   -            "a query delivery this client does not know".to_owned()
   +            "a query start this client does not know".to_owned()
   ```
   Killed by
   `unsupported_query::tests::given_a_delivery_this_client_does_not_know_then_the_operation_names_a_delivery`.
2. The reverse swap, for the unknown start:
   ```diff
   -        UnsupportedReason::UnknownStart => "a query start this client does not know".to_owned(),
   +        UnsupportedReason::UnknownStart => "a query delivery this client does not know".to_owned(),
   ```
   Killed by
   `unsupported_query::tests::given_a_start_this_client_does_not_know_then_the_operation_names_a_start`.

The note from round 1 still holds. The memory store's `"this delivery"`
swapped for `"this start"` (`gotoes-memorystore/src/query.rs`) still
passes. The string is the same as at base, and it is in the `_` arm over
`Delivery`, which no input can reach in this workspace. Not counted toward
the verdict.

## New attempts on the changed code

`Refusal::conflict_reason` (`gotoes-client/src/refusal.rs`):

3. Always `None`:
   ```diff
   -            ErrorKind::IdempotencyConflict { reason, .. } => reason.known().copied(),
   +            ErrorKind::IdempotencyConflict { .. } => None,
   ```
   Killed by `details::given_a_conflict_then_its_reason_and_position_are_given`,
   `details::given_a_conflict_whose_detail_cannot_be_held_then_only_a_known_reason_is_given`
   and `errors memory::given_a_conflict_then_the_client_has_it_with_its_sequence_and_reason`.
4. Read through `detail()`, the round 1 behaviour, so a sequence the type
   cannot hold loses the reason:
   ```diff
   -        match &self.body.kind {
   -            ErrorKind::IdempotencyConflict { reason, .. } => reason.known().copied(),
   +        match self.detail()? {
   +            StoreErrorDetail::IdempotencyConflict(error) => Some(error.reason),
   ```
   Killed by `details::given_a_conflict_whose_detail_cannot_be_held_then_only_a_known_reason_is_given`.
5. The reason given only for a sequence of 0 or above:
   ```diff
   -            ErrorKind::IdempotencyConflict { reason, .. } => reason.known().copied(),
   +            ErrorKind::IdempotencyConflict { reason, sequence, .. } if *sequence >= 0 => reason.known().copied(),
   ```
   Killed by the same test.
6. An unknown reason defaults to `PayloadDiffers`:
   ```diff
   -reason.known().copied(),
   +Some(reason.known().copied().unwrap_or(IdempotencyConflictReason::PayloadDiffers)),
   ```
   Killed by `details::given_a_conflict_whose_detail_cannot_be_held_...` and
   `details::given_a_conflict_with_another_reason_then_its_sequence_is_still_given`.

The memory store's `kind`, now with every variant listed
(`gotoes-memorystore/src/error.rs`):

7. `SequencesExhausted` given the kind `StoreClosed`. Killed by
   `error::tests::given_each_error_then_its_text_and_kind_are_gos` and
   `append::tests::given_the_highest_sequence_assigned_when_an_event_is_appended_then_it_is_refused_and_nothing_is_stored`.
8. `SequenceNotAvailable` given the kind `SequenceNotCommitted`. Killed by
   `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused`.
9. `PatchedData` given the kind `InvalidSeqRef`. Killed by
   `error::tests::given_each_error_then_its_text_and_kind_are_gos`.

The memory store's `Display` arms for the variants that hold a `gotoes`
error (`=> Ok(())`) run only if the early return through `held()` is
removed. Round 1's variants of that removal were killed by
`error::tests::given_a_conflict_then_the_text_names_its_sequence_and_reason`.
The new identity tests for `detail` (`go_types_tests::given_an_error_held_directly_once_or_twice_then_detail_lends_that_value`)
refuse a `detail` that lends a copy. The round 1 variants of `detail`
returning `None` stay killed.

## Class (a) or (b) variants that passed

None.

## Class (c) variants that passed

None.
