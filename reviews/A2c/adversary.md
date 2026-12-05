Commit: fb3c261b1208d98e8cc25ebd7075746b9eb65678
Verdict: capped

# Adversary review, slice A2c (payload typing), round 2 of 2

Changes since round 1 (`10c72f7`):
`git diff 10c72f7 fb3c261 -- . ':!reviews'`. Each wrong implementation was
applied to a scratch worktree at `fb3c261` and run with
`timeout 300 cargo nextest run -p gotoes --no-fail-fast` (332 tests, all
passing before each edit). I checked each survivor with a probe test written
in the scratch worktree (not committed). Each probe passes on `fb3c261` and
fails on the variant. Paths are relative to `crates/gotoes/src/`.

## Round-1 findings, rechecked

All six round-1 survivors are now refused:

| Round 1 | Variant | Refused by |
|---|---|---|
| S1 | first encoding's error ignored | `given_a_payload_that_fails_to_encode_after_a_reference_when_prepared_then_it_is_refused_as_an_encoding_error` |
| S2 | `last.timestamp_ms() >= millis` | `id::tests::given_a_last_id_of_a_later_millisecond_then_the_id_has_the_time_given_and_new_random_bits` |
| S3 | random part from `bytes[10..]` | five `id::tests` tests, among them `given_ids_of_many_milliseconds_when_made_then_their_random_parts_are_drawn` |
| S4 | `RegisterError` quoted with `{:?}` | `given_a_schema_type_with_a_control_character_when_refused_then_it_is_quoted_as_go_quotes_it` |
| S5 | `DecodeError` quoted with `{:?}` | `given_a_schema_type_with_a_quote_when_refused_then_it_is_quoted_as_go_quotes_it` |
| S6 | `Drop` restores after `finish` (unconditional `Drop`; `finish` not marking `restored`) | `given_a_payload_that_prepares_an_event_while_encoded_when_prepared_then_its_own_references_are_kept` |
| C1 | `seq()` clamped with `.max(1)` | `given_numbers_held_when_read_as_a_sequence_then_only_those_from_one_are` |
| Debug order | sort removed | `given_many_types_registered_out_of_order_when_printed_then_they_are_in_order` (every run) |

I re-ran the 29 other round-1 variants that still apply to the code. Each
is still refused, except the variant listed below as R2.

## Survivors of class (a) or (b)

### R1 (a). The process-wide last ULID is not used (`prepare/id.rs`)

```diff
-    let next = next_ulid(*last, millis, &mut fill_random)?;
+    let next = next_ulid(None, millis, &mut fill_random)?;
```

and the variant that forgets to store it:

```diff
-    *last = Some(next);
+    let _ = &mut last;
```

Both pass every test. Every id then gets a fresh random part, so ids made in
one millisecond (the events of one batch, for example) no longer increase,
against MAPPING's "ids made in one process in the same millisecond
increase". `next_ulid` is tested well in `id/tests.rs`, given its `last`.
But this round replaced the end-to-end check
(`first.increment() == second`) in
`given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given` with
`assert_ne!(first, second)`, and no test now checks that `new_ulid` passes
in and keeps the process-wide last id. Forgetting to store it is an easy
mistake, and it changes every batch's ids: class (a).

Test that refuses it (written and run as a probe): prepare three events
without an id at `NOW`. Their ids share a millisecond, and each is greater
than the one before (`second > first`, `third > second`). Ids from other
threads in the same process cannot break this ordering, because any id made
later in the same millisecond is greater.

### R2 (b). The ULID is made before the aggregate checks (`prepare.rs`)

```diff
-    if params.aggregate_type.is_empty() {
-        return Err(PrepareCause::AggregateTypeRequired);
-    }
-    if params.aggregate_id.is_empty() {
-        return Err(PrepareCause::AggregateIdRequired);
-    }
     let id = match given(params.id.as_deref()) {
         Some(id) => id.to_owned(),
         None => id::new_ulid(now)?,
     };
+    if params.aggregate_type.is_empty() {
+        return Err(PrepareCause::AggregateTypeRequired);
+    }
+    if params.aggregate_id.is_empty() {
+        return Err(PrepareCause::AggregateIdRequired);
+    }
```

Passes every test. Round 1's form of this variant was caught only by the
removed monotonic check. Go's order, as MAPPING states, is aggregate type,
then aggregate id, then the ULID. With the order swapped, an event that
lacks an aggregate type or id and also has no ULID gets the wrong refusal:
`IdTimeOutOfRange` or `IdRandom` in place of `AggregateTypeRequired` or
`AggregateIdRequired`. An event has no ULID only when the time is before
1970 or the random source fails. Neither is realistic, so class (b).

Test that refuses it (written and run as a probe): prepare an event with an
empty aggregate type and no id at `UNIX_EPOCH - 1ns`. The cause is
`AggregateTypeRequired`.

## Class (c) survivors

None.

## New ULID code: wrong implementations caught

| Variant | Refused by |
|---|---|
| step `% STEPS` (step 0 possible) | `id::tests::given_the_same_millisecond_then_the_last_random_part_is_stepped_by_one_to_two_to_the_thirty_two_less_one`, `given_a_step_past_eighty_bits_then_a_new_random_part_is_drawn` |
| step `% (STEPS + 1) + 1` (up to 2^32) | `given_the_same_millisecond_..._less_one` |
| step from 32 random bits | the same two |
| step always 1 | the same two, `given_a_random_source_that_fails_then_its_error_is_returned` |
| overflow bound `<` for `<=` | `given_a_step_past_eighty_bits_then_a_new_random_part_is_drawn` |
| overflow returned as an error, not a new random part | the same |
| step drawn in every millisecond | five `id::tests` tests |
| milliseconds by `/` for `div_euclid` | `prepare::tests::given_a_time_outside_a_ulids_range_when_prepared_without_an_id_then_it_is_refused` |

## Entries for TIDY.md

- `reviews/A2c/adversary.md`, R1, class (a): `new_ulid` can pass `None` for
  the process-wide last ULID, or not store it, and every test still passes.
  Ids of one millisecond then do not increase. The test that would refuse
  it: prepare three events without an id at one time and assert that their
  ids increase (`second > first`, `third > second`).
- `reviews/A2c/adversary.md`, R2, class (b): the ULID can be made before the
  aggregate-type and aggregate-id checks, and every test still passes. This
  goes against Go's order. The test that would refuse it: an event with an
  empty aggregate type and no id, prepared at `UNIX_EPOCH - 1ns`, is refused
  with `AggregateTypeRequired`.
