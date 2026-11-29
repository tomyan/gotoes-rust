Commit: fa2e6d4248c5985cc4daf8c26679d51d3e364255
Verdict: fail

# Test adversary, slice W2 (second round)

Base 70acd17f9dfe228262cb94f9247f354d32679c90. The earlier report was for
f2f778f8a21eac56a3cbd977b380a38ee8a4b603. Each wrong implementation was
applied to a scratch worktree of the commit and run with
`cargo nextest run -p gotoes-protocol --no-fail-fast`. Each one the tests
accepted was then run through `scripts/check full` in the worktree; a variant
is listed as passing only when `scripts/check full` exited 0 with it applied.
On the unchanged commit the 86 tests of the crate pass and `scripts/check full`
exits 0.

55 variants were tried in this round: the 9 survivors and 2 bounds of the
earlier report, adapted to the new code, and 44 new ones.

- 28 were caught, among them all 9 survivors of the earlier report.
- 21 passed and count. None is class (a). One is class (b). Twenty are
  class (c).
- 3 passed and are bounds that do not count.
- 3 passed and are not wrong implementations (the result is the commit's, or
  differs only in a message's wording the documentation does not state).

The verdict is fail because the rule is that any wrong implementation that
passes fails the slice. To weigh it: no survivor is a mistake a careless
author would plausibly make on inputs an application sends. N1 is a plausible
slip on an input nobody sends. N2 is a deliberate edit, but on inputs that are
realistic (an `aggregate_type` with an upper-case letter), and one test row per
string field closes it. N3 to N8 are deliberate edits on inputs no client or
server writes. N9 are exceptions for one untested input each; they are listed
because they passed.

The 47 variants the earlier report lists as caught were not run again. The
library files they change that this commit did not touch are `parameter.rs`,
`query/encode.rs`, `utc_time.rs` and `stream.rs`.

## The earlier report's survivors, run again

| Earlier | Wrong implementation (adapted) | Result now |
|---|---|---|
| P1 | `stream` set only where an `options` object is converted (`decode::for_route(text, stream)`, `unvalidated` under `#[cfg(test)]`) | caught: `query::shape_tests::given_a_query_without_options_on_the_stream_route_then_it_is_live` |
| P2, P3 | A filter and the options accepted as an array of their fields. The derive is gone, so the variant adds `visit_seq` to the `wire_object!` visitor and calls `deserialize_any` | caught: `query::refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused`, `query::shape_tests::given_text_that_is_not_one_json_object_then_it_is_refused` |
| P4 | An error body's `null` fields not written | caught: `line::tests::given_an_error_field_that_is_null_then_it_is_kept_when_read_and_written` |
| P5 | An error body's `null` fields dropped when read | caught: same test |
| P6 | The commit now refuses `null` in a line, so the variant is the opposite: `null` for a field of a line read as absent (`next_value::<Option<_>>()`, skip when `None`) | caught: `line::tests::given_text_that_is_not_a_line_when_decoded_then_it_is_refused` |
| P7 | A fraction of eleven or more digits accepted (`digits.len() != FRACTION_DIGITS + 1`) | caught: `utc_time::tests::given_text_that_is_not_a_wire_time_when_parsed_then_it_is_refused`, `query::refusal_tests` |
| P8 | A carriage return refused only after `:` or `,` | caught: `line::tests::given_a_payload_holding_a_line_break_when_the_line_is_written_then_it_is_refused` |
| P9 | `from_time` written to the millisecond | caught: `query::encode_tests::given_a_from_time_to_the_nanosecond_when_encoded_then_every_digit_is_written_and_read`, the round trip in `query::tests` |
| P9 | `from_time` read to the microsecond | caught: same two tests |
| B1 | More than 100 filters refused | passes; still a bound, below |
| B2 | A parameter longer than 65536 bytes refused | passes; still a bound, below |

The earlier report's note on the commit itself (a field of an error body
written twice was kept, last value) no longer applies: the commit refuses it
and `NOT_LINES` has rows for it.

## Wrong implementations that passed

### N1. A leap second with a fraction is accepted as a `from_time`: class (b)

```diff
--- a/crates/gotoes-protocol/src/utc_time.rs
+++ b/crates/gotoes-protocol/src/utc_time.rs
@@ -27,7 +27,7 @@ pub(crate) fn format(time: OffsetDateTime) -> Option<String> {
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
-    if !has_date_time_shape(date_time) || date_time.ends_with("60") {
+    if !has_date_time_shape(date_time) || text.ends_with("60Z") {
         return None;
     }
```

Result: no test refused it; `scripts/check full` exits 0.

With it `2016-12-31T23:59:60.5Z` parses. Checked in the worktree: the `time`
crate's RFC 3339 parser reads that text as `2016-12-31 23:59:59.999999999`, so
the variant returns an instant the text does not name. The commit refuses it.
Every row with a 60th second in `NOT_WIRE_TIMES` and `NOT_A_TIME` has no
fraction (`2026-11-29T10:15:60Z`, `2016-12-31T23:59:60Z`). Testing the whole
text for `60Z` is a slip an author could make; no client sends a leap second
with a fraction, hence (b).

Test needed: rows `2016-12-31T23:59:60.5Z` and `2016-12-31T23:59:60.123456789Z`
in `NOT_WIRE_TIMES` of `utc_time/tests.rs`.

### N2. A string of a filter or of the options is altered on the way: class (c)

Seven variants, each alone. Each passed the tests and `scripts/check full`.

Reading, `query/decode.rs`:

```diff
-        aggregate_type: wire.aggregate_type,
+        aggregate_type: wire.aggregate_type.map(|name| name.to_lowercase()),
```

```diff
-        namespace: wire.namespace.unwrap_or_default(),
+        namespace: wire.namespace.unwrap_or_default().trim().to_owned(),
```

```diff
-        schema_types: wire.schema_types.unwrap_or_default(),
+        schema_types: wire
+            .schema_types
+            .unwrap_or_default()
+            .into_iter()
+            .map(|name| name.trim().to_owned())
+            .collect(),
```

```diff
-        aggregate_ids: wire.aggregate_ids.unwrap_or_default(),
+        aggregate_ids: wire
+            .aggregate_ids
+            .unwrap_or_default()
+            .into_iter()
+            .filter(|id| !id.is_empty())
+            .collect(),
```

```diff
-        from_latest_schema_type: wire.from_latest_schema_type,
+        from_latest_schema_type: wire
+            .from_latest_schema_type
+            .map(|name| name.trim().to_owned()),
```

Writing, `query/encode.rs`:

```diff
-    if !filter.namespace.is_empty() {
+    if !filter.namespace.trim().is_empty() {
         insert(&mut object, "namespace", filter.namespace.as_str());
```

```diff
-    insert_list(&mut object, "aggregate_ids", &filter.aggregate_ids);
+    if filter.aggregate_ids.iter().any(|id| !id.is_empty()) {
+        insert_list(&mut object, "aggregate_ids", &filter.aggregate_ids);
+    }
```

Why nothing caught them: in the round trip of `query/tests.rs` only `owners`
is given awkward strings (`""`, `"*"`, one with a line feed at its end, one
with URL characters). The same trim applied to `owners` is caught by
`given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same`.
`namespace`, `schema_types`, `aggregate_type`, `aggregate_ids` and
`from_latest_schema_type` hold only lower-case names without spaces
(`delivery`, `quote_received_v1`, `quote`, `quote-1`), or the empty string for
the two optional ones. The Go table and the examples use the same names.

Each edit is deliberate, hence (c). The lower-casing one changes results for
inputs applications will send: an aggregate type `Quote` would be matched as
`quote`.

Test needed: in `single_filters()` and `starts()` of `query/tests.rs`, one
filter or option per string field whose value has an upper-case letter, a space
at each end, and (for the two lists) an empty element: for example
`namespace = " Delivery "`, `schema_types = ["", " Quote_Received_V1 "]`,
`aggregate_type = Some(" Quote ")`, `aggregate_ids = ["", " Quote-1 "]`,
`from_latest_schema_type = Some(" Quote_Received_V1 ")`, and a namespace of one
space.

### N3. A query field written twice is refused only when the two are adjacent: class (c)

```diff
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -38,7 +38,7 @@ macro_rules! wire_object {
                         while let Some(name) = map.next_key::<String>()? {
-                            if seen.contains(&name) {
+                            if seen.last() == Some(&name) {
                                 return Err(A::Error::custom(format!("duplicate field `{name}`")));
```

Result: no test refused it; `scripts/check full` exits 0.

With it `{"options":{"from_now":true,"to_sequence":5,"from_now":true}}` decodes.
`given_a_field_written_twice_then_it_is_refused_and_named` writes the two
occurrences next to each other in every row. The variant that tests
`object.$field.is_some()` instead of keeping the names is caught by that
test's `null` rows.

Test needed: in that test, a row per place with another field between the two
occurrences (`first, other, first`).

### N4. A field of an error body written twice is refused only when no other name is between: class (c)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -169,7 +169,9 @@ impl<'de> Visitor<'de> for ErrorBodyVisitor {
                 _ => {
                     let Strict(value) = map.next_value()?;
-                    fields.insert(name.clone(), value).is_some()
+                    let last = fields.keys().next_back().is_some_and(|last| *last == name);
+                    fields.insert(name.clone(), value);
+                    last
                 }
```

Result: no test refused it; `scripts/check full` exits 0.

The variant compares the name with the greatest name read so far, so
`{"kind":"a","message":"m","a":1,"b":2,"a":3}` decodes with `a` 3. Every row of
`NOT_LINES` and `REFUSALS` that writes one of the other fields twice has that
field alone (`sequence` twice, `x` twice). `strict_value/tests.rs` has
`{"a":1,"b":2,"a":null}`, but the top level of an error body is not read by
`Strict`.

Test needed: a row in `NOT_LINES` with another field between the two
(`{"error":{"kind":"a","message":"m","a":1,"b":2,"a":3}}`), and one with `kind`
or `message` between them.

### N5. A second field of a line is ignored in the orders the table lacks: class (c)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -107,7 +107,15 @@ impl<'de> Visitor<'de> for LineVisitor {
             let read = match name.as_str() {
+                "event" if matches!(line, Some(QueryLine::Error(_))) => {
+                    fields.next_value::<Event>()?;
+                    continue;
+                }
                 "event" => QueryLine::Event(fields.next_value()?),
+                "done" if matches!(line, Some(QueryLine::Event(_) | QueryLine::Error(_))) => {
+                    done::<A::Error>(fields.next_value()?)?;
+                    continue;
+                }
                 "done" => done(fields.next_value()?)?,
```

Result: no test refused it; `scripts/check full` exits 0.

With it `{"event":EVENT,"done":true}` is an event line,
`{"error":ERROR,"done":true}` is an error line and
`{"error":ERROR,"event":EVENT}` is an error line. `NOT_LINES` has two fields
in these orders only: done then event, done then error, event then error, and
event, error, done (refused at the error). The three orders above are absent;
the rows that start with an event or an error and then hold `done` have it as
`null`.

Test needed: rows `{"event":EVENT,"done":true}`, `{"error":ERROR,"done":true}`
and `{"error":ERROR,"event":EVENT}` in `NOT_LINES`.

### N6. A field a line does not have is accepted when its value is `null`: class (c)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -110,7 +110,10 @@ impl<'de> Visitor<'de> for LineVisitor {
                 "error" => QueryLine::Error(fields.next_value()?),
-                _ => return Err(A::Error::custom(format!("unknown field `{name}`"))),
+                _ => {
+                    unknown::<A::Error>(&name, fields.next_value()?)?;
+                    continue;
+                }
             };
@@ -120,6 +123,14 @@ impl<'de> Visitor<'de> for LineVisitor {
+/// Refuses a field the line does not have, unless its value is `null`.
+fn unknown<E: serde::de::Error>(name: &str, value: Option<serde::de::IgnoredAny>) -> Result<(), E> {
+    match value {
+        None => Ok(()),
+        Some(_) => Err(E::custom(format!("unknown field `{name}`"))),
+    }
+}
```

Result: no test refused it; `scripts/check full` exits 0.

With it `{"done":true,"extra":null}` is a done line. Every row with another
field has `"extra":1`. The same variant in a query is caught, by the row
`(Place::Filter, "extra", "null")` of
`given_a_field_the_document_does_not_define_then_it_is_refused_and_named`.

Test needed: rows `{"done":true,"extra":null}` and `{"extra":null,"done":true}`
in `NOT_LINES`.

### N7. `kind` and `message` of an error body are matched in any case: class (c)

Read:

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -164,7 +164,7 @@ impl<'de> Visitor<'de> for ErrorBodyVisitor {
         while let Some(name) = map.next_key::<String>()? {
-            let duplicate = match name.as_str() {
+            let duplicate = match name.to_ascii_lowercase().as_str() {
                 "kind" => kind.replace(map.next_value()?).is_some(),
```

Written:

```diff
@@ -137,7 +137,11 @@ impl Serialize for LineErrorBody {
-        if self.fields.contains_key("kind") || self.fields.contains_key("message") {
+        if self
+            .fields
+            .keys()
+            .any(|name| name.eq_ignore_ascii_case("kind") || name.eq_ignore_ascii_case("message"))
+        {
```

Result, each alone: no test refused it; `scripts/check full` exits 0.

With the first, `{"error":{"Kind":"a","message":"m"}}` decodes with kind `a`
(the commit refuses it: no `kind`), and
`{"kind":"a","message":"m","KIND":"b"}` is refused as a duplicate (the commit
keeps `KIND` in `fields`). With the second, a body whose `fields` holds `Kind`
is refused when written. Go's `encoding/json` matches names in any case, so an
author porting from Go could choose this, but the edit is deliberate. The line's
own fields are covered (`{"Done":true}`); the error body's are not. The same
variant in a query is caught by
`given_each_field_under_another_spelling_then_it_is_refused_and_named`.

Test needed: rows `{"error":{"Kind":"a","message":"m"}}` and
`{"error":{"kind":"a","Message":"m"}}` in `NOT_LINES`; a decode of
`{"kind":"a","message":"m","Kind":"b","MESSAGE":"n"}` asserting both are in
`fields`, and that the body is written back with them.

### N8. An error body whose `kind` or `message` is the empty string is refused: class (c)

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -177,7 +177,9 @@ impl<'de> Visitor<'de> for ErrorBodyVisitor {
         Ok(LineErrorBody {
-            kind: kind.ok_or_else(|| A::Error::missing_field("kind"))?,
+            kind: kind
+                .filter(|kind: &String| !kind.is_empty())
+                .ok_or_else(|| A::Error::missing_field("kind"))?,
```

```diff
-            message: message.ok_or_else(|| A::Error::missing_field("message"))?,
+            message: message
+                .filter(|message: &String| !message.is_empty())
+                .ok_or_else(|| A::Error::missing_field("message"))?,
```

Result, each alone: no test refused it; `scripts/check full` exits 0.

No test decodes an error body with an empty `kind` or `message`; the one body
with an empty message
(`given_two_error_bodies_then_they_are_equal_only_when_every_part_is`) is
compared and not decoded.

Test needed: `{"error":{"kind":"","message":""}}` decodes to a body with both
empty and is written back as the same text.

### N9. Exceptions for one untested input each: class (c)

Each passed the tests and `scripts/check full`. Each hard-codes an input the
tables do not hold, where the general form of the same mistake is caught. They
show which single rows the tables lack; no finite table refuses every variant
of this kind.

A tab before a time is dropped (`trim_start()` is caught, by the row with a
space before):

```diff
--- a/crates/gotoes-protocol/src/utc_time.rs
+++ b/crates/gotoes-protocol/src/utc_time.rs
@@ -26,6 +26,7 @@ pub(crate) fn format(time: OffsetDateTime) -> Option<String> {
 pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
+    let text = text.trim_start_matches('\t');
     let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
```

`_` accepted between the date and the time of day. Checked in the worktree: the
`time` crate's parser accepts `2026-11-29_10:15:30Z`, so the shape check is the
only refusal of it. The tables have `t` and a space in that place:

```diff
@@ -42,6 +42,7 @@ fn has_date_time_shape(text: &str) -> bool {
             b'd' => byte.is_ascii_digit(),
+            b'T' => byte == b'T' || byte == b'_',
             _ => byte == wanted,
```

A time in year 0 after its first day has no text (the tests format the first
instant of year 0 and the last of year 9999, and nothing else before 1970):

```diff
@@ -17,9 +17,11 @@ const FRACTION_DIGITS: usize = 9;
 pub(crate) fn format(time: OffsetDateTime) -> Option<String> {
-    time.checked_to_offset(UtcOffset::UTC)?
-        .format(&Rfc3339)
-        .ok()
+    let utc = time.checked_to_offset(UtcOffset::UTC)?;
+    if utc.year() == 0 && utc.ordinal() > 1 {
+        return None;
+    }
+    utc.format(&Rfc3339).ok()
 }
```

`message` written twice is refused only after `kind` has been read
(`{"message":"m","message":"n","kind":"a"}` decodes):

```diff
--- a/crates/gotoes-protocol/src/line.rs
+++ b/crates/gotoes-protocol/src/line.rs
@@ -166,7 +166,7 @@ impl<'de> Visitor<'de> for ErrorBodyVisitor {
                 "kind" => kind.replace(map.next_value()?).is_some(),
-                "message" => message.replace(map.next_value()?).is_some(),
+                "message" => message.replace(map.next_value()?).is_some() && kind.is_some(),
```

Inside an error body's fields, a name of three or more bytes is a duplicate of
the same name without the spaces at its end (`{"ab":1,"ab ":2}` is refused; the
test has `"a"` beside `"a "`):

```diff
--- a/crates/gotoes-protocol/src/strict_value.rs
+++ b/crates/gotoes-protocol/src/strict_value.rs
@@ -64,7 +64,8 @@ impl<'de> Visitor<'de> for StrictVisitor {
             let Strict(value) = fields.next_value()?;
-            if object.contains_key(&name) {
+            if object.contains_key(&name) || object.contains_key(name.trim_end()) && name.len() > 2
+            {
```

Rows that would refuse these five: a time with a tab before it and one with `_`
for `T` in `NOT_WIRE_TIMES`; a `format` of a time in the middle of year 0 and of
one before 1970 (`0000-06-15T12:00:00Z`, `1969-12-31T23:59:59Z`);
`{"error":{"message":"m","message":"n","kind":"a"}}` in `NOT_LINES`; and
`{"ab":1,"ab ":2}` among the texts of
`given_json_with_no_field_twice_then_the_value_is_the_one_serde_json_reads`.

## Bounds beyond every size the tests use (do not count)

Each passed the tests and `scripts/check full`.

B1. More than 100 filters refused. The round trip uses lists of 0, 1, 2, 3, 10
and 70 filters.

```diff
--- a/crates/gotoes-protocol/src/query/decode.rs
+++ b/crates/gotoes-protocol/src/query/decode.rs
@@ -100,6 +100,9 @@ pub(super) fn unvalidated(text: &[u8]) -> Result<(Vec<Filter>, QueryOptions), Qu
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
@@ -46,6 +46,9 @@ fn is_unreserved(byte: u8) -> bool {
 pub fn decode_query_parameter(value: &str) -> Result<String, QueryDecodeError> {
+    if value.len() > 65_536 {
+        return Err(invalid("the query parameter is longer than 65536 bytes"));
+    }
```

B3. Inside an error body's fields, a field written twice is refused only in the
first 16 elements of an array. The tests have the repeated field in element 0
and in element 1 of an array, and arrays of 0 to 5 elements. That is a small
range; a row with the repeated field in a later element (the tenth, say) would
make it a wider one.

```diff
--- a/crates/gotoes-protocol/src/strict_value.rs
+++ b/crates/gotoes-protocol/src/strict_value.rs
@@ -56,6 +56,12 @@ impl<'de> Visitor<'de> for StrictVisitor {
         while let Some(Strict(value)) = values.next_element()? {
             array.push(value);
+            if array.len() >= 16 {
+                break;
+            }
+        }
+        while let Some(value) = values.next_element::<Value>()? {
+            array.push(value);
         }
```

A bound on depth (strict to eight levels, the plain `Value` below) was also
written, with a `DeserializeSeed` that carries the depth. The tests accept it
(the repeated field is at depths 0, 1 and 3); `scripts/check full` refuses it at
the structure stage, because the new `impl` is not in
`crates/gotoes-protocol/public-surface.txt`. It is counted with B3 and not
separately.

## Passed, and not wrong implementations

E1. `to_line` checks for a line break only when the line is an event. The
result is the commit's: an error line and a done line are written by
`serde_json` in its compact form, in which a line feed or carriage return
inside a string is escaped, so their text never holds one.

E2. `latest_n` read as `u8` and then checked against 1 to 100. Every value is
accepted or refused as in the commit, with the same kind and the same
`options: latest_n: ` at the start of the message. Only the rest of the message
differs, for values from 256 up ("invalid value: integer `1000`, expected u8"
where the commit says "must be from 1 to 100; it is 1000"). The documentation
does not state that wording; the tests fix it for 0 and 101.

E3. A refused `latest_n` reported before a refused `from_time` when a query has
both. Both are `InvalidRequest`; which of two shape refusals is reported is not
stated anywhere.

## Wrong implementations that were caught

Besides the nine in the first table. Tests are in `crates/gotoes-protocol/src/`.

Decoding a query (`query/decode.rs`, `query.rs`):

| Wrong implementation | Caught by |
|---|---|
| A field written twice refused only when the first occurrence set a value (`object.$field.is_some()`) | `query::field_name_tests::given_a_field_written_twice_then_it_is_refused_and_named` |
| A field written twice not refused in the query object itself, only in a filter and in the options | same |
| A field the document does not define accepted when its value is `null` | `query::field_name_tests::given_a_field_the_document_does_not_define_then_it_is_refused_and_named` |
| Field names matched in any case | `query::field_name_tests::given_each_field_under_another_spelling_then_it_is_refused_and_named` |
| Field names matched without the spaces around them | same |
| The refusal of a field inside `filters` or `options` not given the outer field's name when it is an unknown field | `query::shape_tests::given_a_value_of_the_wrong_type_then_the_message_names_the_field_and_what_was_expected` |
| `from_time` of `""` read as absent | `query::refusal_tests::given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused` |
| A historical query validated only when it has a start selector or `at_least_sequence` | `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos` |
| `to_sequence` of 0 read as absent on the stream route | `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same`, `query::table_tests` |
| A negative `since_sequence` other than the least read as 0 | `query::table_tests` |
| `owners` trimmed | `query::tests::given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same` |

Encoding a query (`query/encode.rs`):

| Wrong implementation | Caught by |
|---|---|
| `to_sequence` below -1 left out | `query::table_tests::given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos` |
| A negative `at_least_sequence` left out | same |

Wire times (`utc_time.rs`):

| Wrong implementation | Caught by |
|---|---|
| The fraction's length counted without its zeros at the end (ten digits ending 0 accepted) | `utc_time::tests::given_text_that_is_not_a_wire_time_when_parsed_then_it_is_refused`, `query::refusal_tests` |

The query parameter (`parameter.rs`):

| Wrong implementation | Caught by |
|---|---|
| A `%` with fewer than two characters after it kept as `%` | `parameter::tests::given_a_percent_without_two_hex_digits_when_decoded_then_it_is_refused` |
| The two digits read with `u8::from_str_radix`, which accepts a sign (`%+F`) | same |
| `%%` read as `%` | same |

Response lines (`line.rs`, `strict_value.rs`):

| Wrong implementation | Caught by |
|---|---|
| The other fields of an error body read as plain `Value`, so a field twice inside one is kept | `line::tests::given_text_that_is_not_a_line_when_decoded_then_it_is_refused`, `line::tests::given_a_refused_line_then_the_message_says_why` |
| `Strict` not applied inside arrays | `strict_value::tests::given_a_field_written_twice_at_any_depth_then_it_is_refused_and_named`, `line::tests::given_text_that_is_not_a_line_when_decoded_then_it_is_refused` |

Three variants were first written in a form the lints refuse (two with a block
nested too deeply, one with a match arm that could not be reached and so
changed nothing). Each was rewritten in a form the lints accept before it was
judged; the results above are for the rewritten forms.
