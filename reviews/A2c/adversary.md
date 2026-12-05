Commit: 10c72f76cda28ae2efaccdc48e3cb8765b3ee2a2
Verdict: fail

# Adversary review, slice A2c (payload typing), round 1

Base `ba372f0`. Each wrong implementation was applied to a scratch worktree
at the commit under review and run with
`timeout 300 cargo nextest run -p gotoes --no-fail-fast` (321 tests, all
passing before each edit). Survivors were then checked against probe tests
written in the scratch worktree (not committed): each probe passes on the
commit and fails on the variant, except where noted.

Paths below are relative to `crates/gotoes/src/`.

## Survivors of class (a) or (b)

### S1 (a). The first encoding's error is ignored (`payload/encoding.rs`)

```diff
-    encoded.map(|_| written)
+    { let _ = encoded; Ok(written) }
```

Passes every test. The references written before the failure are then
resolved and given markers, so a payload that fails to encode is refused for
a reference (`BatchIndexOutOfBounds`) where Go refuses it with
`failed to marshal payload`, or draws markers and then fails at the second
encoding. MAPPING says "no marker being drawn before that encoding has
succeeded, as Go's `copyAndResolvePayload` encodes before it walks". The
only encoding-failure test
(`given_a_payload_that_does_not_encode_when_prepared_then_it_is_refused_with_the_encoders_error`)
has a payload with no reference.

Test needed: a payload with an `EventSeqRef` field written before a field
that fails to encode (a `HashMap<(u32, u32), String>`), prepared (1) with a
reference out of bounds (`EventSeqRef::new(5)` at position 1): the cause is
`Encode`; and (2) with a valid reference (`EventSeqRef::new(0)` at position
1): the cause is `Encode` and the marker source is drawn 0 times.

### S2 (a). An id made at an earlier time continues the last id (`prepare/id.rs`)

```diff
-    if last.timestamp_ms() == millis {
+    if last.timestamp_ms() >= millis {
```

Passes every test. When `now` goes back (a clock stepped back, or two stores
in one process whose clocks differ), the id is the increment of the last id
and its time part is the later millisecond, not `now`. Go's monotonic
entropy increments only on an equal millisecond; `ulid.Make` always writes
the current time. The only test of a second millisecond
(`given_another_millisecond_when_prepared_then_the_random_part_is_drawn_again`)
moves forward.

Test needed: prepare without an id at `T + 1ms`, then at `T`; the second
id's time part is `T`'s milliseconds.

### S3 (a). Fewer than 80 random bits (`prepare/id.rs`)

```diff
-    getrandom::fill(&mut random[6..])
+    getrandom::fill(&mut random[10..])
```

(and `random[8..]`, 64 bits). Both pass every test. Every id made in a new
millisecond has the top 32 (or 16) bits of its random part zero, against
MAPPING's "80 bits from the operating system's random source" and the ULID
layout. The off-by-some byte offset is an easy mistake. The ULID tests check
only that two random parts differ.

Test needed: prepare without an id at 32 distinct milliseconds; at least one
id has `random() >> 64 != 0` (a correct implementation fails with
probability 2^-512).

### S4 (b). `RegisterError` quotes with Rust's `{:?}`, not Go's `%q` (`registry/error.rs`)

```diff
-            GoQuoted(self.schema_type.as_bytes()),
-            self.registered,
+            format!("{:?}", self.schema_type),
+            self.registered,
```

Passes every test: no test sends a `RegisterError` a schema type that needs
escaping. Rust's `Debug` and Go's `%q` agree on `"`, `\n` and `\t` and
disagree on other control characters and on non-printable code points
(`\u{1}` against `\x01`, `\u{7f}` against `\x7f`). A schema type holding
one is outside realistic use, so class (b). MAPPING asks for "the schema
type quoted as Go's `%q` quotes it".

Test needed: two types registered under the schema type `"x\u{1}"`; the
error starts `schema type "x\x01" is already registered`.

### S5 (b). `DecodeError` quotes with Rust's `{:?}` (`registry/error.rs`)

```diff
-            GoQuoted(self.schema_type.as_bytes()),
-            self.schema_type,
+            format!("{:?}", self.schema_type),
+            self.schema_type,
```

Passes every test.
`given_a_schema_type_with_a_quote_when_refused_then_it_is_quoted_as_go_quotes_it`
uses `a"b\n`, which both quote the same way. Class (b), as S4.

Test needed: the same test with a schema type holding a character on which
the two disagree, such as `"a\"b\n\u{1}"`, which Go writes as `"a\"b\n\x01"`.

### S6 (b). A defect in the commit itself: a nested preparation loses the outer mode (`payload/encoding.rs`)

`ModeGuard::finish` takes `previous` and puts it back. The guard is then
dropped, and `Drop` puts back `self.previous`, which is now `None`, so the
mode `finish` restored is cleared. Outside a nested preparation the
previous mode is `None` anyway, so nothing changes. When a payload's
`Serialize` calls `PreparedEvent::prepare` (a nested preparation), the outer
preparation gets no references (a probe with two references got 0 markers,
not 2). This breaks the module's own doc ("puts back the mode it replaced
when dropped"). The variant

```diff
-        let previous = self.previous.take();
-        MODE.with(|cell| cell.replace(previous))
+        let _ = self.previous.take();
+        MODE.with(|cell| cell.replace(None))
```

passes every test, and behaves exactly as the commit does. No realistic
payload prepares an event while it is being encoded, so class (b). Fix
`finish` so that `Drop` does nothing after it, for example by having
`finish` mark the guard finished, or keeping `previous` as
`Option<Option<Mode>>`.

Test needed: a payload whose `Serialize` prepares another event before
writing two references, prepared at position 2; it has 2 markers.

## Class (c) survivors

### C1. `EventSeqRef::seq` clamped (`payload.rs`)

```diff
-        Seq::try_from(self.batch_index).ok()
+        Seq::try_from(self.batch_index.max(1)).ok()
```

Passes every test: no test calls `seq()` on a reference holding 0 or a
negative number. Class (c): the obvious implementation passes the number to
`Seq::try_from`, which is tested to refuse numbers below 1. A wrong result
needs a clamp added on purpose. The natural slip, `self.batch_index + 1`
(reading a position as a sequence), is caught by
`given_a_mixed_stream_when_decoded_then_each_event_is_its_type_or_as_stored`.
The test that would refuse it: `EventSeqRef::new(0).seq() == None` and
`EventSeqRef::default().seq() == None`.

## Equivalent edits (no observable difference)

- Reserved key checked against the namespace after the default is applied:
  the reserved namespace is `system`, never `default`, so the result is the
  same.
- Skipping `find_seq_ref_markers` when there is no reference: with no
  markers it returns an empty `Vec`.
- Writing out `decode_error` in `decode_borrowed`: the same code.

## Wrong implementations caught

| Variant | Caught by |
|---|---|
| bound `*index < position` changed to `<=` | `given_a_reference_to_the_events_own_position_or_later_when_prepared_then_refuses_before_drawing_a_marker`, `given_a_valid_reference_before_one_out_of_bounds_when_prepared_then_one_marker_is_drawn` |
| a marker's `batch_index` set to its order, not its position | `given_three_references_when_prepared_then_each_gets_its_own_marker_in_the_order_written` and 5 others |
| `Drop` does not restore the mode | `given_a_failed_preparation_when_a_reference_is_then_encoded_then_it_writes_its_own_number` |
| replace with `front()`, not `pop_front()` | `given_two_references_when_prepared_then_each_is_written_as_its_own_marker` and 3 others |
| extra reference on the second encoding writes its own number | `given_a_payload_that_writes_more_references_the_second_time_when_prepared_then_it_is_refused` |
| empty `owner` / `namespace` / `id` not taken as absent (3 variants) | `given_empty_optional_values_when_prepared_then_they_take_the_defaults` |
| ULID made before the aggregate checks | `given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given` |
| milliseconds by `/` instead of `div_euclid` | `given_a_time_outside_a_ulids_range_when_prepared_without_an_id_then_it_is_refused` |
| no monotonic increment | `given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given` |
| expiry not converted to UTC | `given_every_value_when_prepared_then_each_is_kept_and_the_expiry_is_in_utc`, `given_an_expiry_whose_utc_form_is_past_the_years_held_when_prepared_then_it_is_refused` |
| `sequences` set to the number of references | `given_a_reference_past_the_batch_when_prepared_then_it_is_refused` and 3 others |
| marker drawn before the bound check | `given_a_negative_reference_when_prepared_then_it_is_refused` and 12 others |
| origin dropped | `given_every_value_when_prepared_then_each_is_kept_and_the_expiry_is_in_utc`, public `given_typed_parameters_with_every_field_when_prepared_then_every_field_of_the_event_is_set` |
| `register` overwrites without the check; inserts before the check | `given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused`, public `given_a_mixed_stream_when_decoded_then_each_event_is_its_type_or_as_stored` |
| `RegisterError` types swapped | `given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused` |
| `EventSeqRef::new` with `as i64` | `given_a_position_past_the_largest_sixty_four_bit_integer_when_made_then_it_holds_that_integer` |
| decoding without `ObjectOnly` | `given_json_of_another_shape_when_decoded_then_it_is_refused` |
| `seq()` refusing 1 | public `given_a_mixed_stream_when_decoded_then_each_event_is_its_type_or_as_stored` |
| `Display` with `event N:` for every cause | 13 tests |
| kinds: `Markers` / `BatchIndexOutOfBounds` as `Other` | `given_a_payload_carrying_a_markers_digits_when_prepared_then_refuses_as_repeated`, `given_a_reference_to_the_events_own_position_or_later_...` |
| `source()` missing for `Markers` / `MarkerSource` / `Encode` | `given_a_marker_error_then_it_is_the_source`, `given_a_marker_source_that_fails_when_prepared_then_refuses_naming_the_event`, the encoding test |
| `PrepareCause` equality: `Encode` always equal, `BatchIndexOutOfBounds` ignoring `sequences`, `MarkerSource` equal to `IdRandom` | `given_causes_of_one_variant_with_different_values_then_they_differ`, `given_one_cause_of_each_variant_then_each_equals_itself_and_no_other` |
| `DecodeError` equality ignoring the decoder's text | `given_a_payload_that_does_not_decode_when_decoded_then_the_error_names_the_event` |
| `DecodeError` schema type wrapped in `"` without escaping | `given_a_schema_type_with_a_quote_when_refused_then_it_is_quoted_as_go_quotes_it` |
| `Registry`'s `Debug` unsorted | `given_a_registry_when_cloned_and_printed_then_the_clone_knows_the_same_types`, which caught it in 3 of 8 runs only: with two types, `HashMap` order varies from run to run. A test with more types (or one that runs the check several times) would catch it every time. |

## Tests needed

1. S1: encode failure after a reference: the cause is `Encode`, out of
   bounds or not, and nothing is drawn.
2. S2: an id made at an earlier `now` has that time part.
3. S3: across many milliseconds, the random part's top 16 bits are not
   always zero.
4. S4: `RegisterError` with a schema type holding `\u{1}`, written `\x01`.
5. S5: `DecodeError` with a schema type holding `\u{1}`, written `\x01`.
6. S6: fix `ModeGuard::finish`/`Drop`, and add a test of a nested
   preparation that keeps the outer references.
