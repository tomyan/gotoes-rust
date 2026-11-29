Commit: f2f778f8a21eac56a3cbd977b380a38ee8a4b603
Verdict: fail

# Test adversary, slice W2

Base 70acd17f9dfe228262cb94f9247f354d32679c90. Each wrong implementation was
applied to a scratch worktree of the commit and run with
`cargo nextest run -p gotoes-protocol --no-fail-fast`. Each one the tests
accepted was then run through `scripts/check full` in the worktree; a variant
is listed as passing only when `scripts/check full` exited 0 with it applied.
On the unchanged commit the 78 tests pass and `scripts/check full` exits 0.

59 variants were tried. 47 were caught, 1 was found to be equivalent to the
commit, 9 passed and count, 2 passed and are bounds that do not count.

The verdict is fail because of the 9. One is class (a), four are class (b),
four are class (c).

## Wrong implementations that passed

### P1. `stream` is set only when the query has an `options` object: class (a)

```diff
--- a/crates/gotoes-protocol/src/query.rs
+++ b/crates/gotoes-protocol/src/query.rs
@@ -161,8 +161,7 @@ pub fn decode_query(
-    let (filters, mut options) = decode::unvalidated(text)?;
-    options.stream = stream;
+    let (filters, options) = decode::for_route(text, stream)?;
     options
         .validate()
         .map_err(QueryDecodeError::InvalidQueryOptions)?;
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -61,11 +61,23 @@ object_only_deserialize!(WireOptions);
+#[cfg(test)]
 pub(super) fn unvalidated(text: &[u8]) -> Result<(Vec<Filter>, QueryOptions), QueryDecodeError> {
+    for_route(text, false)
+}
+
+/// Reads the filters and options of a query sent to the route `stream` names.
+pub(super) fn for_route(
+    text: &[u8],
+    stream: bool,
+) -> Result<(Vec<Filter>, QueryOptions), QueryDecodeError> {
     let query: WireQuery =
         serde_json::from_slice(text).map_err(|error| invalid(error.to_string()))?;
     let filters = query.filters.unwrap_or_default();
-    let options = query.options.map(options).transpose()?;
+    let options = query
+        .options
+        .map(|wire| options(wire, stream))
+        .transpose()?;
     Ok((
         filters.into_iter().map(filter).collect(),
         options.unwrap_or_default(),
@@ -86,14 +98,14 @@ fn filter(wire: WireFilter) -> Filter {
-fn options(wire: WireOptions) -> Result<QueryOptions, QueryDecodeError> {
+fn options(wire: WireOptions, stream: bool) -> Result<QueryOptions, QueryDecodeError> {
     Ok(QueryOptions {
...
-        stream: false,
+        stream,
```

Result: no test refused it; `scripts/check full` exits 0.

With it, `decode_query(b"{}", true)` and
`decode_query(br#"{"filters":[{"namespace":"delivery"}]}"#, true)` return
options with `stream` false: a live query that has no `options` field is
handed to the store as a historical one. `decode_query`'s documentation says
`options` may be absent, and a client other than this crate's `encode_query`
(which always writes `"options":{}`) will leave it out.

Why nothing caught it: every test that passes `stream = true` and checks the
decoded `stream` uses text that holds an `options` object. The round trips and
the Go table go through `encode_query`, which always writes one. The texts
without one (`{}`, `{"filters":[]}`, `{"filters":[{}]}`) are decoded with
`stream = false` only, in
`given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set`.
`given_each_field_as_null_then_it_is_read_as_absent` decodes
`{"options":null}` and `{}` with `stream = true`, but compares the two results
with each other and not with a stated value.

On the class: setting `stream` where the options object is converted is a
mistake a careless author could make. The `#[cfg(test)]` on `unvalidated` in
the diff is there only because the commit's tests call `decode::unvalidated`
and the lints refuse a function no library code uses; the structure check
accepted it.

Test needed: `decode_query` with `stream = true` on text with no `options`
field (`{}`, `{"filters":[{}]}`) and on `{"options":null}`, asserting the
returned options equal `QueryOptions { stream: true, ..QueryOptions::default() }`.

### P2. A filter is accepted as an array of its five fields: class (b)

```diff
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -20,7 +20,7 @@ struct WireQuery {
 #[derive(Deserialize)]
-#[serde(remote = "Self", deny_unknown_fields)]
+#[serde(deny_unknown_fields)]
 struct WireFilter {
@@ -56,7 +56,6 @@ macro_rules! object_only_deserialize {
 object_only_deserialize!(WireQuery);
-object_only_deserialize!(WireFilter);
 object_only_deserialize!(WireOptions);
```

Result: no test refused it; `scripts/check full` exits 0.

With it,
`{"filters":[[["team:demo"],"delivery",["quote_received_v1"],"quote",["quote-1"]]]}`
decodes to a filter; the commit refuses it ("invalid type: sequence, expected
struct WireFilter"). This is the plain derive, which is what an author writes
who applies `ObjectOnly` to the outer object and forgets the inner ones. The
rows of `NOT_FILTERS` that hold an array for a filter (`[[]]`,
`[["team:demo"]]`, `[[null,"delivery"]]`) are all shorter than five elements,
or have a string where the list `owners` is expected, so the derived decoder
refuses them for another reason. No application sends a filter as an array,
hence (b).

Test needed: rows in `NOT_FILTERS` with an array of exactly five elements of
the right types, for example
`[[["team:demo"],"delivery",["quote_received_v1"],"quote",["quote-1"]]]` and
`[[null,null,null,null,null]]`.

### P3. The options are accepted as an array of their nine fields: class (b)

```diff
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -30,7 +30,7 @@ struct WireFilter {
 #[derive(Deserialize)]
-#[serde(remote = "Self", deny_unknown_fields)]
+#[serde(deny_unknown_fields)]
 struct WireOptions {
@@ -57,7 +57,6 @@ macro_rules! object_only_deserialize {
 object_only_deserialize!(WireQuery);
 object_only_deserialize!(WireFilter);
-object_only_deserialize!(WireOptions);
```

Result: no test refused it; `scripts/check full` exits 0.

With it, `{"options":[100,null,null,null,null,null,null,null,null]}` decodes
with `since_sequence` 100. The rows of `NOT_OPTIONS` that are arrays (`[]`,
`[{}]`, `[100]`, `[null,null]`) are all shorter than nine elements. Same cause
and same class as P2.

Test needed: rows in `NOT_OPTIONS` with an array of exactly nine elements, for
example `[100,null,null,null,null,null,null,null,null]` and nine `null`s.

### P4. An error body's fields that are `null` are not written: class (b)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -119,7 +119,9 @@ impl Serialize for LineErrorBody {
         for (name, value) in &self.fields {
-            object.serialize_entry(name, value)?;
+            if !value.is_null() {
+                object.serialize_entry(name, value)?;
+            }
         }
```

Result: no test refused it; `scripts/check full` exits 0.

An author who reads section 2's "treat `null` as absent" as applying to what
is written could do this. The commit writes
`{"kind":"a","message":"m","detail":null}` for a body whose `fields` holds
`detail: null`. No test has an error body with a `null` field. An error with a
`null` field is not something the Go store is known to produce, hence (b).

### P5. An error body's fields that are `null` are dropped when read: class (b)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -127,6 +127,8 @@ impl Serialize for LineErrorBody {
 impl<'de> Deserialize<'de> for LineErrorBody {
     fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
-        Self::deserialize(ObjectOnly(deserializer))
+        let mut body = Self::deserialize(ObjectOnly(deserializer))?;
+        body.fields.retain(|_, value| !value.is_null());
+        Ok(body)
     }
 }
```

Result: no test refused it; `scripts/check full` exits 0. Same cause as P4.

Test needed for P4 and P5: an error line with a field whose value is `null`
(`{"error":{"kind":"internal","message":"m","detail":null}}`), asserting that
`fields` holds `detail` as `Value::Null` after decoding and that `to_line`
writes it.

### P6. A line with `null` for one of the other two fields is refused: class (c)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -89,11 +89,21 @@ impl Serialize for QueryLine {
 struct WireLine {
+    #[serde(default, deserialize_with = "present")]
     event: Option<Event>,
+    #[serde(default, deserialize_with = "present")]
     done: Option<bool>,
+    #[serde(default, deserialize_with = "present")]
     error: Option<LineErrorBody>,
 }
 
+/// Reads a field that is written: `null` is not a value of it.
+fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
+    deserializer: D,
+) -> Result<Option<T>, D::Error> {
+    T::deserialize(deserializer).map(Some)
+}
```

Result: no test refused it; `scripts/check full` exits 0.

The commit reads `{"done":true,"event":null,"error":null}` as `Done`, and the
comment on `WireLine` says "`null` is read as absent". No test decodes a line
that holds a `null` beside its one field; `NOT_LINES` has only `null` as the
sole field, which both refuse. The edit is deliberate, and no server writes
such a line.

Test needed: `{"done":true,"event":null,"error":null}` decodes to `Done`, and
an event line and an error line with `"done":null` decode to their variants.
If the founder would have these refused instead, the test is the opposite and
the comment on `WireLine` changes; either way the behaviour is not fixed by a
test today.

### P7. A `from_time` fraction of eleven or more digits is accepted: class (c)

```diff
--- a/crates/gotoes-protocol/src/utc_time.rs
+++ b/crates/gotoes-protocol/src/utc_time.rs
@@ -51,7 +51,8 @@ fn is_fraction(text: &str) -> bool {
         Some(digits) => {
-            (1..=FRACTION_DIGITS).contains(&digits.len())
+            !digits.is_empty()
+                && digits.len() != FRACTION_DIGITS + 1
                 && digits.bytes().all(|byte| byte.is_ascii_digit())
```

Result: no test refused it; `scripts/check full` exits 0.

The `time` crate's RFC 3339 parser accepts any number of fraction digits
(checked: 11 and 20 digits parse), so this variant accepts
`2026-11-29T10:15:30.12345678901Z`. Ten digits is the only length above nine
in `NOT_WIRE_TIMES` and `NOT_A_TIME`. Leaving the fraction check out
altogether is caught (variant 33 below); only this hard-coded form passes.

Test needed: rows with 11 and with 20 fraction digits in `NOT_WIRE_TIMES`.

### P8. A carriage return is refused only after `:` or `,`: class (c)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -64,7 +64,7 @@ impl QueryLine {
         let line = serde_json::to_string(self)?;
-        if line.contains(['\n', '\r']) {
+        if line.contains('\n') || line.contains(":\r") || line.contains(",\r") {
```

Result: no test refused it; `scripts/check full` exits 0.

The only payload in the tests with a carriage return and no line feed is
`{"price":\r2.5}`. A payload `[\r]` or `{\r"price":2.5}` is written by this
variant as a line holding a bare carriage return.

Test needed: payloads with a lone carriage return after `[`, after `{` and
before the closing bracket, in
`given_a_payload_holding_a_line_break_when_the_line_is_written_then_it_is_refused`.

### P9. `from_time` loses precision between `encode_query` and `decode_query`: class (c)

Written to the millisecond:

```diff
--- a/crates/gotoes-protocol/src/query/encode.rs
+++ b/crates/gotoes-protocol/src/query/encode.rs
@@ -71,7 +71,9 @@ fn from_time(options: &QueryOptions) -> Result<Option<String>, QueryEncodeError>
-    utc_time::format(time)
+    let milliseconds = time.millisecond();
+    let written = time.replace_millisecond(milliseconds).unwrap_or(time);
+    utc_time::format(written)
         .map(Some)
         .ok_or(QueryEncodeError::FromTimeOutsideUtcYears(time))
```

Read to the microsecond:

```diff
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -102,7 +102,11 @@ fn options(wire: WireOptions) -> Result<QueryOptions, QueryDecodeError> {
 fn from_time(text: &str) -> Result<OffsetDateTime, QueryDecodeError> {
-    utc_time::parse(text).ok_or_else(|| {
+    let parsed = utc_time::parse(text).map(|time| {
+        let micro = time.microsecond();
+        time.replace_microsecond(micro).unwrap_or(time)
+    });
+    parsed.ok_or_else(|| {
```

Result, each alone: no test refused it; `scripts/check full` exits 0.

`utc_time::format` and `utc_time::parse` are tested to the nanosecond, but
every `from_time` that goes through `encode_query` or `decode_query` in the
tests is a whole second or has the fraction `.5`
(`half_past`, `UNIX_EPOCH`, one hour after the epoch, `0000-01-01T00:00:00Z`).
The inputs are realistic (a `from_time` computed from the clock has
nanoseconds; `from_time` is inclusive, so a truncated one selects events the
caller excluded), but each edit is deliberate, hence (c).

Test needed: a `from_time` with nine non-zero fraction digits
(for example `...30.123456789Z`) in `starts()` of `query/tests.rs`, so that the
round trip carries it, and the same value in
`given_every_field_set_when_encoded_then_each_is_under_the_documents_name` or
a decode test that states the expected instant.

## Bounds beyond every size the tests use (do not count)

Both passed the tests and `scripts/check full`. The tests cover a range of
sizes in each case, so neither counts against the verdict.

B1. More than 100 filters refused. The round trip uses lists of 0, 1, 2, 3, 10
and 70 filters.

```diff
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -65,6 +65,9 @@ pub(super) fn unvalidated(text: &[u8]) -> Result<(Vec<Filter>, QueryOptions), Qu
     let filters = query.filters.unwrap_or_default();
+    if filters.len() > 100 {
+        return Err(invalid("filters holds more than 100 filters".to_owned()));
+    }
```

B2. A parameter longer than 65536 bytes refused. The parameter tests use
values from 0 to a few hundred bytes.

```diff
--- a/crates/gotoes-protocol/src/parameter.rs
+++ b/crates/gotoes-protocol/src/parameter.rs
@@ -45,6 +45,9 @@ fn is_unreserved(byte: u8) -> bool {
 pub fn decode_query_parameter(value: &str) -> Result<String, QueryDecodeError> {
+    if value.len() > 65_536 {
+        return Err(invalid("the query parameter is longer than 65536 bytes"));
+    }
```

## Equivalent to the commit (not a wrong implementation)

E1. `is_fraction` without the check that the fraction holds digits only
(keeping the length check). The tests pass, and the behaviour is the commit's:
the `time` crate's parser refuses each such text itself. Checked on
`.5xZ`, `.5+01:00Z`, `.5zZ` and `.5 Z`.

## Wrong implementations that were caught

Each line is the fault and one test that failed with it. Tests are in
`crates/gotoes-protocol/src/` unless the name starts `public_api`.

Decoding a query (`query/decode.rs`, `query.rs`):

| # | Wrong implementation | Caught by |
|---|---|---|
| 02 | `validate` called before `stream` is set | `query::tests::given_a_live_query_with_a_historical_only_option_when_decoded_then_the_stores_refusal_is_carried` |
| 03 | `validate` called for a live query only | `query::tests::given_options_the_store_refuses_on_either_route_when_decoded_then_the_message_is_the_stores`, `query::table_tests` |
| 06 | `deny_unknown_fields` left off `WireFilter` | `query::field_name_tests::given_each_field_under_another_spelling_then_it_is_refused_and_named` |
| 07 | `aggregate_type` of `""` read as absent | `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same` |
| 08 | `from_latest_schema_type` of `""` read as absent | same round trip; `query::table_tests` |
| 09 | `latest_n` checked against 100 only (0 accepted) | `query::shape_tests::given_a_refused_latest_n_or_from_time_then_the_message_names_the_field_and_the_value` |
| 10 | `latest_n` not range-checked | `query::refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused` |
| 11 | `from_interval_ms` read and written as seconds | `query::encode_tests::given_an_interval_of_whole_milliseconds_when_encoded_then_it_is_written_as_their_count` |
| 12 | `from_interval_ms` of 0 read as absent | `query::shape_tests::given_the_longest_interval_and_the_earliest_time_then_they_decode` |
| 13 | `since_sequence` of 0 read as absent | `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same` |
| 14 | `to_sequence` of 0 read as absent | same round trip |
| 15 | `at_least_sequence` of 0 read as absent | `query::tests::given_a_live_query_with_a_historical_only_option_when_decoded_then_the_stores_refusal_is_carried` |
| 17 | `to_sequence` below -1 read as absent | `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos` |
| 18 | `from_primary` set when the field is present, whatever its value | `query::shape_tests::given_flags_that_are_false_then_they_are_not_set` |
| 19 | `from_now` set when the field is present, whatever its value | same |

Encoding a query (`query/encode.rs`, `query.rs`, `utc_time.rs`):

| # | Wrong implementation | Caught by |
|---|---|---|
| 20 | Empty `namespace` written | `query::encode_tests::given_fields_set_to_empty_strings_when_encoded_then_only_namespace_is_left_out` |
| 21 | `aggregate_type` of `""` left out | same |
| 22 | `stream` written into the options | `query::encode_tests::given_a_live_query_when_encoded_then_the_text_is_that_of_the_historical_one` |
| 23 | `from_time` written at its own offset | `query::encode_tests::given_a_from_time_at_another_offset_when_encoded_then_it_is_written_in_utc` |
| 24 | Interval checked for whole milliseconds to the microsecond only | `query::encode_tests::given_an_interval_that_is_not_whole_milliseconds_when_encoded_then_it_is_refused` |
| 25 | Interval above `u64::MAX` ms written as `u64::MAX` | same |
| 26 | `encode_query` validates the options | `query::encode_tests::given_invalid_options_when_encoded_then_they_are_written_for_the_server_to_refuse` |
| 27 | `latest_n` of 0 written | `query::encode_tests::given_a_latest_n_outside_1_to_100_when_encoded_then_it_is_refused` |
| 28 | Lists written without repeated neighbours | `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same` |
| 29 | `owners` holding `*` left out | same |
| 30 | A filter with nothing set left out of the list | same; `query::encode_tests::given_every_field_set_when_encoded_then_each_is_under_the_documents_name` |

Wire times (`utc_time.rs`):

| # | Wrong implementation | Caught by |
|---|---|---|
| 31 | No refusal of a 60th second | `utc_time::tests::given_text_that_is_not_a_wire_time_when_parsed_then_it_is_refused` |
| 32 | No check of the date and time shape | same; `query::refusal_tests` |
| 33 | No check of the fraction | same; `query::refusal_tests` |
| 36 | Shape checks the digits and not the separators | same; `query::refusal_tests` |
| 37 | Lower-case `z` accepted | same; `query::refusal_tests` |

The query parameter (`parameter.rs`):

| # | Wrong implementation | Caught by |
|---|---|---|
| 40 | Lower-case hexadecimal digits written | `parameter::tests::given_characters_a_query_string_gives_meaning_when_encoded_then_each_is_escaped` |
| 41 | A space written as `+` | same |
| 42 | `*`, `'`, `(`, `)`, `!` left unescaped | `parameter::tests::given_each_ascii_character_when_encoded_then_it_is_itself_or_percent_and_two_upper_hex_digits` |
| 43 | `~` escaped | same |
| 44 | `+` not read as a space | `parameter::tests::given_a_plus_when_decoded_then_it_is_a_space_and_an_escaped_plus_is_a_plus` |
| 45 | Bytes that are not UTF-8 replaced, not refused | `parameter::tests::given_bytes_that_are_not_utf8_when_decoded_then_it_is_refused` |
| 47 | `%00` refused | `parameter::tests::given_every_byte_as_an_escape_in_either_case_when_decoded_then_it_is_that_byte` |
| 48 | Bytes above 127 that are Latin-1 letters left unescaped | `parameter::tests::given_characters_outside_ascii_when_encoded_then_each_utf8_byte_is_escaped` |

Response lines (`line.rs`):

| # | Wrong implementation | Caught by |
|---|---|---|
| 50 | A carriage return not refused by `to_line` | `line::tests::given_a_payload_holding_a_line_break_when_the_line_is_written_then_it_is_refused` |
| 51 | `{"done":false}` read as `Done` | `line::tests::given_text_that_is_not_a_line_when_decoded_then_it_is_refused` |
| 52 | An event beside `"done":false` read as the event | same |
| 53 | An error beside `"done":false` read as the error | same |
| 54 | Only `kind`, not `message`, refused in `fields` | `line::tests::given_fields_holding_kind_or_message_when_the_error_is_written_then_it_is_refused` |
| 56 | A line accepted as an array of its three fields | `line::tests::given_text_that_is_not_a_line_when_decoded_then_it_is_refused` |
| 57 | `fields` written before `kind` and `message` | `line::tests::given_an_error_body_alone_then_it_encodes_and_decodes_without_the_error_wrapper` |

Variant 46 was a rewrite of the bad-escape branch that turned out to change
nothing; it is not counted. The stream constants, the two error types' kinds
and messages, and the order of `QueryEncodeError`'s refusals are each pinned
by a test that states the value, so no constant or ignored-argument variant of
them was found that the tests accept.

## Observed in the commit itself

Not a test-adversary result, and not part of the verdict: while probing I
found that the commit reads
`{"kind":"a","message":"m","sequence":1,"sequence":2}` as a `LineErrorBody`
with `sequence` 2. `kind` or `message` written twice is refused; any other
field of an error body written twice is not, and the last value is kept. No
test covers it either way. PROTOCOL.md section 2 does not mention a field
written twice; the commit refuses one in a query and in `kind` and `message`,
so whether the other fields of an error body should be refused too is for the
founder.
