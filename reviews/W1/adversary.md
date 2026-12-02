Commit: 8c0e0262fac5e616cf42edc24df25139a2e82770
Verdict: capped

# Slice W1: test adversary, round 2 (the last)

I reviewed `8c0e026`, the rework of `3b57524`, against `PROTOCOL.md` at gotoes-meta `095fe02` (decisions W17 and W18). I worked in a detached throwaway worktree of `8c0e026` under the scratchpad. I ran each attempt with `cargo nextest run -p gotoes-protocol --no-fail-fast` under a timeout, then reverted it. No other crate in the workspace depends on `gotoes-protocol`. At `8c0e026` the crate has 107 tests, and all of them pass.

Round 1's survivor M21 is now caught. I made 29 attempts. Of these, 24 were caught and 2 are equivalent to the code under review. Three wrong implementations passed, all of class (b): N13, N14 and N25. Because this is round two, the verdict is `capped`.

## M21 re-tried: caught

```diff
-        while let Some(name) = map.next_key::<String>()? {
+        while let Some(name) = map.next_key::<&'de str>()? {
+            let name = name.to_owned();
```

Caught by `public_api::given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string`.

## Wrong implementations that passed: class (b)

### N13. A negative `batch_index` checked before the marker's range

```diff
--- a/crates/gotoes-protocol/src/seq_ref.rs
+++ b/crates/gotoes-protocol/src/seq_ref.rs
@@ fn problem(seq_ref: SeqRef, position: usize, seen: &mut BTreeSet<i64>) -> Option
     } = seq_ref;
+    if batch_index < 0 {
+        return Some(SeqRefProblem::NotEarlier { batch_index });
+    }
     if !(MARKER_MIN..=MARKER_MAX).contains(&marker) {
```

No test caught it: all 107 tests passed.

`BatchRequest::validate_seq_refs` documents that, for one reference, "the checks run in the order of [`SeqRefProblem`]'s variants": range, then repeat, then not earlier. A negative index is `NotEarlier`, so it comes last. With this edit, a reference `{"marker":1,"batch_index":-1}` is reported as `NotEarlier { batch_index: -1 }` and not as `MarkerOutOfRange { marker: 1 }`. I checked this with a probe test: it passes at `8c0e026` and fails with the edit (`left: NotEarlier { batch_index: -1 }, right: MarkerOutOfRange { marker: 1 }`).

The negative index is new in this rework (W17). Writing a guard `if batch_index < 0` at the top of the function is an easy mistake to make without meaning to. The existing order test, `given_one_reference_with_several_faults_then_range_comes_before_repeat_before_position`, uses only positive indexes (`(1, 9)` and `(A, 9)`). The test helper `batch` in `seq_ref/tests.rs` takes `usize` indexes, so it cannot express a negative one. The result changes only for a reference with two faults at once, one of them a negative index. That is not a realistic input, so the class is (b).

Test needed: in `seq_ref/tests.rs`, with a helper that takes `i64` indexes, assert that a reference `(1, -1)` in event 1 is refused as `MarkerOutOfRange { marker: 1 }` at position 1.

### N14. A negative `batch_index` checked before the repeat

```diff
--- a/crates/gotoes-protocol/src/seq_ref.rs
+++ b/crates/gotoes-protocol/src/seq_ref.rs
@@ fn problem(seq_ref: SeqRef, position: usize, seen: &mut BTreeSet<i64>) -> Option
     if !(MARKER_MIN..=MARKER_MAX).contains(&marker) {
         return Some(SeqRefProblem::MarkerOutOfRange { marker });
     }
+    if batch_index < 0 {
+        return Some(SeqRefProblem::NotEarlier { batch_index });
+    }
     if !seen.insert(marker) {
```

No test caught it: all 107 tests passed.

This is the same mistake as N13, one check further down. With this edit, `[{"marker":A,"batch_index":0},{"marker":A,"batch_index":-1}]` in event 1 is reported as `NotEarlier { batch_index: -1 }`. At `8c0e026` it is reported as `MarkerRepeated { marker: A }`, and the probe test confirms that. As with N13, only a reference with two faults is affected, so the class is (b).

Test needed: in `seq_ref/tests.rs`, assert that `(A, 0), (A, -1)` in event 1 is refused as `MarkerRepeated { marker: A }` at position 1.

### N25. In a response, a later `null` does not replace an earlier value

```diff
--- a/crates/gotoes-protocol/src/fields.rs
+++ b/crates/gotoes-protocol/src/fields.rs
@@ impl<'de> Visitor<'de> for ObjectVisitor {
         while let Some(name) = map.next_key::<String>()? {
             let value = map.next_value::<Box<RawValue>>()?;
+            if value.get() == "null" && object.values.contains_key(&name) {
+                object.twice.get_or_insert(name);
+                continue;
+            }
             if object.values.insert(name.clone(), value).is_some() {
```

No test caught it: all 107 tests passed.

Requests are not affected: the field is still recorded as written twice, so a request is still refused. In a response, `{"seq":7,"seq":null}` decodes as `seq: 7` with this edit. At `8c0e026` it is refused as `field \`seq\` is required`, because W18 reads a field written twice as its last value and section 2 reads `null` as absent. The same applies to `seqs`, `state`, `error.kind` and the other defined fields.

An author could plausibly combine "null is absent" with "last value counts" into "an absent later value does not replace". Go's `encoding/json` does the same for a non-pointer field: a `null` leaves the value unchanged. None of the response tests that write a field twice ends with `null`. The input is a server writing a defined field twice with `null` last, which is outside realistic use, so the class is (b).

Test needed: in `append/response_tests.rs`, assert that `{"seq":7,"seq":null}` is refused with `field \`seq\` is required`, and do the same for one other response type, for example `HealthResponse` with `"state":"ok"` and then `"state":null`.

Note for the founder: the crate follows the text of W18, and it refuses this body. A Go client decoding into an `int64` would read 7. If the founder wants the Go reading, this is a protocol question and not a fault of the slice.

## Class (c) variants that passed

None.

## Passed, but equivalent to the code under review (not counted)

- **N1b.** Field names read as `Cow<'de, str>` and then `into_owned()`. serde's `Cow` deserialisation always produces an owned value, so this decodes from a reader and from a `Value` as `String` does.
- **N15.** `batch_index as usize >= position` in place of `usize::try_from(...)`. On 64-bit targets a negative index casts to a value at or above `usize::MAX / 2 + 1`, so it is still refused. The gate refuses this edit in any case: `cargo clippy -- -D warnings` (stage "lints" of `scripts/check`) stops on `cast_possible_truncation` and `cast_sign_loss`.

## Attempts that were caught

| # | Wrong implementation | Caught by |
|---|---|---|
| N1 | field names borrowed as `&'de str` (round 1's M21) | `public_api::given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string` |
| N2 | a field written twice keeps its first value | `append::response_tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts`, `batch::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts`, `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes`, `error::decode_tests::given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes`, `fields::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts_at_every_depth`, and one more |
| N3 | requests never refuse a field written twice | `append::tests::given_a_field_written_twice_then_it_is_refused_by_name`, `batch::tests::given_events_of_another_shape_then_the_batch_is_refused_by_name`, `batch::tests::given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position`, `fields::tests::given_a_request_with_a_field_written_twice_inside_an_object_then_it_is_refused_by_path` |
| N4 | requests refuse a repeat at the top level only (nested objects lenient) | `append::tests::given_a_field_written_twice_then_it_is_refused_by_name`, `batch::tests::given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position`, `fields::tests::given_a_request_with_a_field_written_twice_inside_an_object_then_it_is_refused_by_path` |
| N5 | batch `events` elements read as `Reading::Response` | `batch::tests::given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position` |
| N6 | `seq_refs` elements read as `Reading::Response` | `batch::tests::given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position` |
| N7 | `optional_object` always reads as `Request` (the response's `error` object becomes strict) | `error::decode_tests::given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes`, `fields::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts_at_every_depth` |
| N8 | `optional_object` always reads as `Response` (the request's `erasure` becomes lenient) | `append::tests::given_a_field_written_twice_then_it_is_refused_by_name`, `fields::tests::given_a_request_with_a_field_written_twice_inside_an_object_then_it_is_refused_by_path` |
| N9 | health `reasons` elements read as `Request` | `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes` |
| N10 | `marker` decoded as `u64` and cast | `batch::tests::given_a_wrong_field_in_a_reference_then_it_is_refused_with_its_path`, `batch::tests::given_no_events_or_several_references_then_the_batch_decodes`, `seq_ref::tests::given_a_marker_outside_the_range_then_the_batch_is_refused_with_the_events_position` |
| N11 | refusal text names the lower end as -9223372036854775807 | `batch::tests::given_a_wrong_field_in_a_reference_then_it_is_refused_with_its_path` |
| N12 | `batch_index >= position as i64` (a negative index accepted) | `batch::tests::given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` |
| N16 | empty `error.kind` refused (`required_text`) | `error::decode_tests::given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes` |
| N17 | empty health `state` refused | `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes` |
| N18 | empty health `condition` refused | `health::tests::given_empty_text_or_a_field_written_twice_then_the_body_decodes` |
| N19 | `batch_index` decoded as `i32` | `batch::tests::given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` |
| N20 | `null` values dropped in the object visitor | seven tests, among them `append::tests::given_a_field_written_twice_then_it_is_refused_by_name` and `append::tests::given_data_absent_or_null_then_it_is_refused` |
| N21 | `AppendRequest` read with `read_response` | `append::tests::given_a_field_written_twice_then_it_is_refused_by_name` |
| N22 | `BatchRequest` read with `read_response` | `batch::tests::given_events_of_another_shape_then_the_batch_is_refused_by_name` |
| N23 | `index > position` (own position accepted) | `seq_ref::tests::given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused`, `public_api::given_only_public_items_then_a_refused_reference_is_read` |
| N24 | `map_or(false, ...)` (a negative index accepted) | `batch::tests::given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` |
| K1 | `sequence_not_committed` reads `wanted` and `highest` swapped | `error::tests::given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status`, `public_api::given_only_public_items_then_every_error_kind_is_built_encoded_and_decoded` |
| K2 | `replica_behind.reached` read from `wanted`, defaulting | the same two tests, and `error::decode_tests::given_a_known_kind_without_its_extra_field_then_the_body_is_refused_by_name` |
| K3 | an unknown kind decoded with status 0 | `error::tests::given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_with_status_kind_and_message`, and three more |

## Observations (not variants, do not affect the verdict)

- The commit message says the new public-API test uses "escaped field names in the requests", and the test's comment says the same ("The field names in the request are written with JSON escapes"). The test bodies in `tests/public_api.rs` contain no JSON escape: there is no `\u` anywhere in the crate's tests outside `append/tests.rs`. M21 is caught by the reader and `Value` cases, so this does not affect the verdict, but the comment does not describe the test.
- `ErrorBody::decode`'s `# Errors` section in `src/error.rs` still says the body must hold "a non-empty string `kind`". After this rework an empty kind decodes to `ErrorKind::Unknown`, so the sentence is out of date.

## Entries for TIDY.md

- `reviews/W1/adversary.md`, N13, class (b): a negative `batch_index` checked before the marker's range passes. Add a test that a reference `(marker 1, batch_index -1)` is refused as `MarkerOutOfRange { marker: 1 }`. This needs an `i64` index helper in `seq_ref/tests.rs`.
- `reviews/W1/adversary.md`, N14, class (b): a negative `batch_index` checked before the repeat passes. Add a test that `(A, 0), (A, -1)` in one event is refused as `MarkerRepeated { marker: A }`.
- `reviews/W1/adversary.md`, N25, class (b): in a response, a later `null` that does not replace an earlier value passes. Add a test that `AppendResponse` `{"seq":7,"seq":null}` is refused with ``field `seq` is required`` (and the same for one other response type). The founder may first want to confirm W18's reading against Go, which keeps 7.
