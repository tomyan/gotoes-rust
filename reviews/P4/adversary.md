Commit: 32c2352385c724277497e2bb2a0afc077f6aec30
Verdict: fail

# Slice P4: test adversary

The wrong implementations were tried in a separate scratch worktree, detached at
32c2352. Each was run with `timeout 300 cargo nextest run -p gotoes-postgres
--no-fail-fast` and then reverted. The four survivors that fail the slice were
also applied together and run with `cargo nextest run` over the whole workspace:
656 tests run, 656 passed.

Six wrong implementations passed. Four are class (b), so the slice fails. None
is class (a). One is class (c). Each Go behaviour quoted below was checked with
go1.24.7, the toolchain installed here.

## Survivors that fail the slice

### S1 (b): field names folded with Unicode lower-then-upper

```diff
 fn folded(name: &str) -> String {
-    name.chars()
-        .map(|character| match character {
-            '\u{17f}' => 'S',
-            '\u{212a}' => 'K',
-            _ => character.to_ascii_uppercase(),
-        })
-        .collect()
+    name.to_lowercase().to_uppercase()
 }
```

`name.to_uppercase().to_lowercase()` compared against lower-case names (F4)
also passed. Both are a common way to write "case-insensitive", and both give
the right result for the long s and the Kelvin sign, which the tests check.
They are wrong for U+0131 (dotless ı), which becomes `I`. Go's `foldRune` maps
ı to itself. With go1.24.7, `{"checkpoınt_seq":5}` decodes to sequence 0. Under
the mutant it decodes to 5, so for id `contiguous-00000000000000000005`
`watermark_of_checkpoint` returns 5 where Go returns the "claims sequence 0"
error. No author needs to mean this, and the inputs are outside realistic use,
so the class is (b).
Test needed: a golden `checkpoint_loads` case with a name holding U+0131, for
example `{"checkpoınt_seq":5}`, and one holding U+0130 (İ). Go reads both as
sequence 0. `every_golden_stored_checkpoint_is_read_as_go_reads_it` and
`every_golden_payload_go_decodes_gives_the_same_three_values` would then refuse
the mutant. A direct case in
`a_name_that_only_resembles_a_field_is_another_field` would refuse it too.

### S2 (b): the "does not decode" error does not quote the id as Go's `%q` does

```diff
 fn malformed_checkpoint(...) -> MalformedCheckpointError {
-    let id = quote(id);
+    let id = format!("\"{id}\"");
```

The error for a mismatched checkpoint is tested with ids that hold a quote, a
backslash and control characters. The error for a payload that does not decode
is tested only with plain ids (`contiguous-…05`, `contiguous-bad`). Go writes
both errors with `%q` (`reader_error_class.go:52`). A careless author can
easily quote one site and not the other. The ids that show the fault can only
be written by direct SQL, so the class is (b).
Test needed: a golden `checkpoint_loads` case whose id holds `"`, `\` or a
control character and whose payload does not decode, for example id
`contiguous-"5"\` with data `{`. It would be checked by
`every_golden_stored_checkpoint_is_read_as_go_reads_it` through
`error_before_cause`.

### S3 (b): the offset loses its sign when the hours are 00

```diff
-    (hours < 24).then(|| UtcOffset::from_hms(sign * hours, sign * minutes, 0).ok())?
+    (hours < 24).then(|| UtcOffset::from_hms(sign * hours, minutes, 0).ok())?
```

`time`'s `from_hms` changes the sign of the smaller parts to match the hours.
For that reason `-08:15`, which is tested, still parses correctly under the
mutant. An author who knows that rule can drop the second `sign *` and see
every test pass. With hours of 0 there is no sign to copy, so `-00:30` is read
as `+00:30`. Go reads it as an offset of -1800 s (go1.24.7: `time.Parse`, and
`Time.UnmarshalJSON` gives 10:45:30 UTC). I confirmed the difference with a
temporary test, since removed: the original gives -30 minutes and the mutant
+30. Offsets of `-00:MM` are outside realistic use. The decoded
`checkpoint_time` does not change the watermark in this slice, but
`parse_rfc3339` itself returns a different instant. The class is (b).
Test needed: `parse_rfc3339("2026-11-29T10:15:30-00:30")` has an offset of
-30 minutes. This could be a row in the golden times table or in the accepted
list of `go_time::tests`. A golden checkpoint load case with that time would
also do.

### S4 (b): namespace and aggregate type compared ignoring ASCII case

```diff
     metadata.schema_type == GapMarker::SCHEMA_TYPE
         || metadata.schema_type == GapFilledCheckpoint::SCHEMA_TYPE
-            && metadata.namespace == NAMESPACE
-            && metadata.aggregate_type == checkpoint::AGGREGATE_TYPE
+            && metadata.namespace.eq_ignore_ascii_case(NAMESPACE)
+            && metadata.aggregate_type.eq_ignore_ascii_case(checkpoint::AGGREGATE_TYPE)
```

Either change alone also passed (X1, X2). The generator's product of values
(`postgres_records_gen_test.go.txt:549-551`) has a "System" owner and a
`GAP_MARKER_V1` schema type. It has no namespace or aggregate type that differs
from the right one only in case. Go compares exactly (`query_match.go:94-100`).
The mutant hides an application's row whose owner is `system`, schema type
`gap_filled_checkpoint_v1`, namespace `System` or aggregate type `Watermark`.
Nobody would realistically write such a row, and the mistake needs no intent,
so the class is (b).
Test needed: add `"System"` to `namespaces` and `"Watermark"` to
`aggregateTypes` in the generator and regenerate. The product of values then
puts those rows under `every_golden_row_is_internal_exactly_when_go_says_so`,
which refuses all three variants.

## Class (c) variants that passed (they do not fail the slice)

### H2: the row's sequence returned when it is not positive

```diff
-    Ok(checkpoint.checkpoint_seq)
+    Ok(if seq > 0 { checkpoint.checkpoint_seq } else { seq })
```

This is a branch no test reaches: every load case has `seq` ≥ 3, and a stored
row's `seq` is an identity column ≥ 1. A test that refuses it would be a load
case with `seq` 0 or negative, which Go reads like any other. Plain `Ok(seq)`
is refused by `every_golden_stored_checkpoint_is_read_as_go_reads_it`.

## Equivalent edits (not wrong, listed for completeness)

- E5 `b'\\' if in_string => escaped = true` in `nesting_depth`: a backslash
  outside a string is not valid JSON, and serde refuses it before `set` runs.
- S4' `created = format!("'{created}'")` in the message: an RFC 3339 time
  holds no `'` or `\`.
- S5' `data` quoted by doubling `'` only: the message always uses
  `detected_by = "reader"`, so `data` never holds a backslash or a quote.

## Wrong implementations refused, and the test that refused each

| Id | Edit | Refused by |
|---|---|---|
| A1 | `is_internal_row`: aggregate type not checked | `a_checkpoint_is_internal_only_under_the_stores_key`, golden rows |
| A2 | namespace not checked | same |
| A3 | `(marker \|\| checkpoint) && namespace && type` | `a_gap_marker_is_internal_only_under_owner_system`, golden rows |
| A4 | owner not checked | golden rows, both key tests |
| A5 | marker also needs namespace `system` | `a_gap_marker_is_internal_only_under_owner_system`, golden rows |
| X3 | `schema_type.starts_with("gap_marker")` | `every_golden_row_is_internal_exactly_when_go_says_so` |
| X4 | `starts_with("gap_filled_checkpoint")` | same |
| X5 | aggregate type `watermark` or `checkpoint` | same |
| B1 | `"E'{}'"` (no space before E) | `literal::tests::*`, golden quote_literal |
| B2 | backslash doubled, no E prefix | same |
| C1 | `&` not escaped in JSON | `every_golden_string_is_encoded_as_go_encodes_a_json_string` |
| C2 | U+2028/U+2029 not escaped | same, golden gap markers |
| C3 | `\u{:04X}` upper-case hex | same |
| C4 | DEL escaped | same |
| C5 | `\b`/`\f` written as `\u0008`/`\u000c` | same |
| U1 | `>` not escaped | same |
| U2 | `\v` short escape added | same |
| K2 | `detected_by` written without JSON escaping | `every_golden_gap_marker_encodes_as_go_encodes_it` |
| K3 | `node_id` written without JSON escaping | `a_checkpoint_has_three_fields_in_gos_order_and_writes_its_node_id` |
| D1 | trailing fraction zeros kept | golden markers, `the_payload_is_…` |
| D4 | fraction cut to microseconds on write | `the_fraction_has_no_trailing_zeros_…`, golden |
| D2 | `year() > 0` | `the_year_is_judged_in_utc`, golden |
| D3 | no lower year bound | golden markers, `a_time_go_cannot_encode_…` |
| Y1 | `year() < 9999` | golden |
| T1 | checkpoint time offset replaced, not converted | `every_golden_checkpoint_encodes_as_go_encodes_it` |
| K1 | marker `created` left in caller's offset | `every_golden_row_has_the_fields_go_builds` (offset is UTC) |
| E1 | `nesting_depth > MAX` | `a_field_may_nest_one_level_less_than_gos_ten_thousand`, golden |
| E2 | escapes not tracked in `nesting_depth` | golden "brackets after an escaped quote" |
| E3 | only `[` counted | golden objects 10,000 deep |
| E4 | strings not tracked | golden "brackets in a string" |
| E6 | brackets totalled, not nested | golden "10,001 arrays side by side" |
| L1b | depth checked only for the three known fields | golden extra field 10,000 deep |
| F2 | long s not mapped | `a_name_matches_whatever_its_case_as_go_folds_it`, golden |
| F3 | `name.to_uppercase()` | same (Kelvin sign) |
| G1 | sequence parsed as `f64` | `a_sequence_is_an_integer_that_an_int64_holds`, golden |
| H1 | id compared after `trim()` | `only_the_exact_id_of_the_claimed_sequence_agrees`, golden |
| H3 | id compared by parsing its digits | same |
| P1 | `{watermark:0>20}` | `a_negative_watermark_has_its_sign_inside_the_twenty_characters` |
| Q1 | mismatch error claims the row's sequence | golden mismatches |
| Q2 | mismatch error id not `%q`-quoted | `the_id_in_an_error_is_quoted_as_go_quotes_it` |
| I1 | low+low surrogates joined | `unquote_joins_a_surrogate_pair_and_replaces_a_lone_surrogate` |
| I2 | surrogate pairs not joined | same, golden |
| I3 | high + any surrogate joined | same |
| V1 | `\/` decoded wrongly | `unquote_reads_each_escape` |
| J2b | fraction cut to 6 digits on read | `fraction_digits_past_the_ninth_are_dropped`, golden |
| J3 | offset hours `< 25` | `the_four_times_go_accepts_outside_rfc_3339_…`, `each_field_has_its_range` |
| J4 | `T` separator not checked | `each_separator_is_required`, golden |
| J5 | `,` accepted before the fraction | times table, the four-times test |
| L2 | `node_id` kept with escapes undecoded | `a_node_id_is_a_string`, golden |
| L3 | field name not unescaped | golden "escaped name" |
| L4 | time string unescaped before parsing | `a_time_is_a_string_holding_an_rfc_3339_time_with_no_escape` |
| M1 | `deserializer.end()` dropped | `text_that_is_not_one_json_value_…`, golden |
| N1 | first value of a repeated field kept | `a_field_written_twice_takes_the_last_value_that_is_not_null` |
| N2 | `null` resets the sequence | same, `only_the_bare_word_null_stores_nothing` |
| W1 | `null` payload refused | `an_absent_or_null_field_keeps_gos_zero_value`, golden |
| W2 | zero time is the Unix epoch | same |
| S1' | marker id without the ULID | golden markers and messages |
| S2' | the no-wait fill names another processor | `every_golden_message_is_the_text_go_builds` |
| S3' | `ON CONFLICT (seq) DO NOTHING` dropped | same |
| S6' | table name put in double quotes | same |
