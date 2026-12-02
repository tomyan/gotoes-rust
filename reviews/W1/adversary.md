Commit: 3b57524dd9bb524a77bd19053495b83ea8230f8a
Verdict: fail

# Slice W1: test adversary, round 1

Base `origin/main` (3fa1939). Slice commits `aec63b9` and `3b57524`. The new crate is `gotoes-protocol`, and the reference is `PROTOCOL.md` in gotoes-meta at `0b2377b`. I worked in a detached worktree of `3b57524` under the scratchpad. Each attempt was run with `cargo nextest run -p gotoes-protocol` under a timeout, then reverted. I also ran the surviving attempt against the whole workspace (`cargo nextest run --workspace`, 759 tests).

The suite is thorough. Of 27 wrong implementations, 25 were caught. One that passed is equivalent to the original (M2). One that passed is a real defect of class (a) (M21).

## Wrong implementation that passed: class (a)

### M21. Field names decoded as borrowed `&str`

```diff
--- a/crates/gotoes-protocol/src/fields.rs
+++ b/crates/gotoes-protocol/src/fields.rs
@@ -39,7 +39,8 @@ impl<'de> Visitor<'de> for ObjectVisitor {
-        while let Some(name) = map.next_key::<String>()? {
+        while let Some(name) = map.next_key::<&'de str>()? {
+            let name = name.to_owned();
             let value = map.next_value::<Box<RawValue>>()?;
```

No test caught it: all 99 crate tests passed, and so did all 759 workspace tests.

Effect: every type that decodes through `Fields` stops decoding from any source other than a borrowed string or slice. That covers `AppendRequest`, `AppendResponse`, `BatchRequest`, `BatchResponse` and `HealthResponse`. With this edit, `serde_json::from_reader` and `serde_json::from_value` refuse every body, valid ones included:

```
from_reader::<AppendRequest>  -> Err("invalid type: string \"aggregate_type\", expected a borrowed string")
from_value::<AppendRequest>   -> Err("invalid type: string \"aggregate_id\", expected a borrowed string")
from_reader::<AppendResponse>(r#"{"seq":7}"#) -> Err("invalid type: string \"seq\", expected a borrowed string")
```

At `3b57524` all three decode, so the crate supports them today, but no test pins it. Borrowing the key is an easy shortcut to take when writing a visitor, so a careless author could make this edit. It would break any application that reads a response with a reader, as blocking HTTP clients do, or that decodes from a `serde_json::Value`. That is class (a).

Test needed: in `tests/public_api.rs`, decode each of `AppendRequest`, `AppendResponse`, `BatchRequest`, `BatchResponse` and `HealthResponse` with `serde_json::from_reader` and with `serde_json::from_value`. Assert that each gives the same value as `serde_json::from_str`, or the same refusal for a bad body. A request whose field name is written with a JSON escape (`"id"`) and decodes as `id` would pin the same code from another side.

## Passed, but equivalent to the original (not a wrong implementation)

### M2. Format times with the `time` crate's RFC 3339 formatter

```diff
 pub(crate) fn format(value: OffsetDateTime) -> Option<String> {
+    return value.checked_to_offset(UtcOffset::UTC)?.format(&Rfc3339).ok();
```

All tests passed. I compared it with the original `format` on 200,000 pseudo-random instants across years 0000 to 9999, with whole seconds and with milli-, micro- and nanosecond fractions. The output was identical every time: UTC, `Z`, and trailing zeros trimmed. Over the range of `OffsetDateTime` it is equivalent, so it is not counted as a finding.

## Class (c) variants that passed

None.

## Attempts that were caught

| # | Wrong implementation | Caught by |
|---|---|---|
| M1 | `time_text::parse` uses `OffsetDateTime::parse(text, &Rfc3339)` directly | `time_text::tests::given_text_that_is_not_rfc_3339_then_it_does_not_parse`, `append::tests::given_erasure_then_absent_null_and_empty_decode_and_wrong_shapes_are_refused` |
| M3 | a field written twice names the last repeated field (`twice = Some(name)`) | `append::tests::given_a_field_written_twice_then_it_is_refused_by_name` |
| M4 | a repeated field is refused only when the two values differ | seven tests, among them `append::tests::given_a_field_written_twice_then_it_is_refused_by_name` and `error::decode_tests::given_a_body_without_the_stated_shape_then_it_is_refused` |
| M5 | `schema_type` checked for LF only | `append::tests::given_a_schema_type_holding_a_carriage_return_or_a_line_feed_then_it_is_refused_by_name`, `batch::tests::given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position` |
| M6 | empty `id` decoded as `None` | `append::tests::given_an_empty_string_in_an_optional_field_then_it_is_kept` |
| M7 | repeated markers looked for within one event only (`seen` cleared per event) | `seq_ref::tests::given_a_marker_repeated_in_the_request_then_the_batch_is_refused_at_the_second_use` |
| M8 | `batch_index > position` (own position accepted) | `seq_ref::tests::given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused`, `public_api::given_only_public_items_then_a_refused_reference_is_read` |
| M9 | health `detail` optional, default empty | `health::tests::given_a_wrong_field_in_a_reason_then_the_body_is_refused_with_its_position` |
| M10 | `idempotency_conflict` with no `position` decoded as `Some(0)` | six tests, among them `error::tests::given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status` and `examples::given_each_example_of_the_specification_then_it_decodes_and_encodes_to_the_same_json` |
| M11 | `BatchResponse` checks the range of `seqs[0]` only | `batch::tests::given_a_sequence_out_of_range_at_any_position_then_the_response_is_refused_naming_it`, `batch::tests::given_two_sequences_out_of_range_then_the_first_is_named` |
| M12 | success range `1..MAX_SEQUENCE` (upper end excluded) | `append::response_tests::given_a_response_then_seq_decodes` and two batch tests |
| M13 | a known kind with a status that does not match decodes to `Unknown` | `error::tests::given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status`, `error::decode_tests::given_body_too_large_with_another_status_then_the_kind_decides` |
| M14 | an unknown kind with undefined fields is refused | `error::tests::given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_with_status_kind_and_message` |
| M15 | erasure time encoded at its own offset, not converted to UTC | `append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc`, `append::tests::given_an_erasure_time_past_year_9999_in_utc_then_encoding_fails` |
| M16 | health `reasons` left out of the encoding when empty | `health::tests::given_no_reasons_then_the_list_is_empty_and_is_encoded_as_an_empty_array` |
| M17 | marker range lower end exclusive | `seq_ref::tests::given_references_that_meet_every_rule_then_the_batch_passes`, `public_api::given_only_public_items_then_a_batch_is_built_checked_encoded_and_decoded` |
| M18 | `erasure.expires_at: ""` read as no time | `append::tests::given_erasure_then_absent_null_and_empty_decode_and_wrong_shapes_are_refused` |
| M19 | a `null` list is not read as absent (`events`, `seq_refs`, `reasons`) | four tests, among them `batch::tests::given_seq_refs_absent_null_or_empty_then_there_are_none_and_none_are_encoded` and `health::tests::given_no_reasons_then_the_list_is_empty_and_is_encoded_as_an_empty_array` |
| M20 | `data: null` refused only at the top level, not in a batch element | `batch::tests::given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position` |
| M22 | the position reported for a reference is its index among all references, not the event's position | ten tests in `seq_ref::tests`, `examples` and `public_api` |
| M23 | events checked in reverse order | three `seq_ref::tests` order tests |
| M24 | a known kind's error object refuses undefined fields | `error::tests::given_fields_the_kind_does_not_carry_then_they_are_ignored` |
| M25 | `AppendResponse` refuses undefined fields | `append::response_tests::given_a_response_with_a_field_the_protocol_does_not_define_then_it_is_ignored` |
| M26 | `BatchResponse` refuses undefined fields | `batch::tests::given_a_response_then_seqs_decode_and_encode_in_order` |

I also examined three edits and did not run them, because each is equivalent to the code at `3b57524`:

- Dropping the `starts_with('{')` pre-check in `Fields::of_value`: `deserialize_map` refuses a value that is not an object with the same sentence.
- Inserting a marker into `seen` before the range check, or only after every check: the first failing reference returns before the set is read again.
- Reading `seq` as `u64` and casting: the refusal sentence is the same, and 0 is still refused by the range check.

## Observation for the founder (not a variant, does not affect the verdict)

`Fields::read` refuses an object with any field written twice, so the response decoders refuse a field that the protocol does not define when it is written twice (`{"seq":7,"x":1,"x":2}`). Section 2 makes the "written twice" refusal a rule for requests, and says responses are read leniently. The tests pin a repeated *defined* field in a response as refused (`{"seq":7,"seq":8}`), which is a reasonable choice. Neither the specification nor the tests settle a repeated *undefined* field in a response.
