Commit: a2f807efff5f06b910c7cc56fff2b0ac7dabfa5d
Verdict: pass

# Test adversary, slice A5 (idempotency classification and JSON equality), second round

Base e2a7c93a7d53df1ab3c0b32d185dbe02f8deb19a.

## Commit reviewed

The attempts below were run at a53d9d88d96fc8620345ec882d02b098b541a2f3. This report is for a2f807efff5f06b910c7cc56fff2b0ac7dabfa5d. Between the two commits, nothing changed in the library code, the golden files or `.claude/agents/test-adversary.md`. `git diff a53d9d8 a2f807e` touches two files only: `crates/gotoes/tests/public_api.rs`, which restores `assert_value_type::<IdempotencyConflictReason>()`, and a doc comment in `crates/gotoes/src/idempotency/table_tests.rs`. Neither can make a test accept an implementation it refused at a53d9d8. At a2f807e the following were run with `cargo nextest run --workspace --all-targets`:

- The unmodified commit: 291 of 291 tests passed.
- `string_bound_256` and `input_size_limit_1mib`: both still pass (291 of 291). They remain bounds beyond every size the tests use.
- `escape_v_accepted`, the attempt refused by only one test: still refused, by share 4 of 6 of the pair table.

## Method

Each attempt was applied to a scratch work tree of the commit and judged by `timeout 200 cargo nextest run -p gotoes` restricted to the idempotency tests (`-E 'test(/^idempotency::/) | binary(public_api_idempotency)'`); the attempts that passed were then run against the whole suite (`cargo nextest run --workspace --all-targets`), which also passed. Paths in the diffs are under `crates/gotoes/src/`. The diffs are in the appendix at the end.

30 attempts were run. The 17 wrong implementations that passed in the first round (reviews/A5/adversary.md at 4742460) were applied again unchanged, and every one is now refused. Of 13 new attempts, 11 were refused and 2 passed. Both are bounds beyond every size the tests use, and the tests cover a range of sizes. No class (a) or (b) wrong implementation passed, so the verdict is pass.

## Wrong implementations of class (a) or (b) that passed

None.

## Class (c) variants that passed

None.

## Bounds beyond every size the tests use (do not count)

Both passed `cargo nextest run --workspace --all-targets` (291 tests).

### `string_bound_256`

Strings and keys are compared on their first 256 characters only. The strings in the tests range from 0 to 203 characters (rows 731 to 742 of `json_equality.json` differ after 64 and after 200). The first round's 64-character bound is now refused.

Test that would refuse the family: strings of a range of lengths, doubling from 1 to about 1 MiB, each compared with the same string with its last character changed (unequal) and with that character written as a `\u` escape (equal). This is generated in Rust rather than added to the golden file, since Go's answer follows from the rule already in the table.

### `input_size_limit_1mib`

A payload over 1 MiB is read as not JSON, so it is reported as `payload differs` even against itself. The largest input in the tests is about 40 KB (the rows of 10001 `{ }` in `json_equality_deep.json`).

Test that would refuse the family: one large payload, a few MiB (for example an array of 300000 quote objects), equal to itself and to the same payload with its keys reordered, and unequal when one value deep inside it changes. A generated sequence of sizes doubling up to that size would also refuse every smaller fixed limit.

## All attempts

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| `ws_key_only_spaces` | only spaces before a key after a comma and before its colon | 7 tests, e.g. `tests::given_a_value_written_over_several_lines_then_it_equals_its_one_line_form` |
| `ws_no_cr_inside_containers` | carriage return is white space only outside containers | 7 tests, e.g. `tests::given_a_value_written_over_several_lines_then_it_equals_its_one_line_form` |
| `depth_never_decrement` | nesting limit counts containers opened in total, never reduced on close | 7 tests, e.g. `tests::given_more_than_ten_thousand_arrays_or_objects_side_by_side_then_the_value_is_json` |
| `ws_trailing_ascii_trim` | `trim_ascii` after the root value (passes form feed) | 7 tests, e.g. `tests::given_a_value_written_over_several_lines_then_it_equals_its_one_line_form` |
| `literal_first_byte_only` | literals recognised by first byte and length | 6 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_2_of_6` |
| `verbatim_takes_rest` | a refused number kept as its text plus all that follows | 7 tests, e.g. `tests::given_a_number_gos_big_rat_refuses_then_what_follows_it_is_not_part_of_it` |
| `surrogate_low_no_upper_bound` | pair check with no upper bound on the second unit | 4 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_6_of_6` |
| `surrogate_any_first` | any first unit from D800 up paired with a low surrogate | 6 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_2_of_6` |
| `exponent_multi_sign` | any run of signs after `e` | 5 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_5_of_6` |
| `bool_in_container_any` | booleans equal when more than two pairs are pending | 4 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_6_of_6` |
| `escape_v_accepted` | `\v` accepted as an escape | 1 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_4_of_6` |
| `reason_empty_stored_schema_wildcard` | empty stored schema type matches any | 2 tests, e.g. `tests::given_schema_types_of_which_one_is_empty_or_has_white_space_then_the_schema_type_differs` |
| `reason_leading_space_trim` | leading white space of schema types ignored | 2 tests, e.g. `tests::given_schema_types_of_which_one_is_empty_or_has_white_space_then_the_schema_type_differs` |
| `string_bound_64` | strings compared on their first 64 characters | 6 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_5_of_6` |
| `object_bound_keys` | only the first 16 keys compared | 5 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_6_of_6` |
| `array_bound` | only the first 1000 items compared | 7 tests, e.g. `tests::given_more_than_ten_thousand_arrays_or_objects_side_by_side_then_the_value_is_json` |
| `digits_bound_500` | more than 500 significant digits compared as text | 4 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_1_of_6` |
| `power_limit_positive_only` | the million limit applied only to positive powers of ten | 7 tests, e.g. `tests::given_an_exponent_gos_big_rat_refuses_then_only_the_same_text_is_equal` |
| `limit_on_normalised_exponent` | the million limit applied to the exponent after trailing zeros are moved into it | 5 tests, e.g. `tests::given_an_exponent_gos_big_rat_refuses_then_only_the_same_text_is_equal` |
| `control_exclusive_1f` | control-character range written `0..0x1f`, so raw U+001F accepted | 2 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_1_of_6` |
| `hashmap_fixed_hasher` | objects held in a `HashMap` with a fixed hasher; keys compared in iteration order | 7 tests, e.g. `tests::given_a_quote_with_its_keys_reordered_and_its_price_rewritten_then_it_is_equal` |
| `verbatim_all_equal` | refused numbers compared ignoring ASCII case (`1e1000001` = `1E1000001`) | 7 tests, e.g. `tests::given_an_exponent_gos_big_rat_refuses_then_only_the_same_text_is_equal` |
| `escape_nul_dropped` | `\u0000` decoded to nothing | 2 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_6_of_6` |
| `depth_limit_arrays_only_in_objects` | nesting limit per kind, counted by scanning the open list (first form of the next row) | 7 tests timed out (quadratic scan); rewritten as `depth_per_kind` |
| `depth_per_kind` | nesting limit counted separately for arrays and for objects | 2 tests, e.g. `table_tests::given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_3_of_6` |
| `surrogate_pair_keep_second_on_fail` | a high surrogate followed by another surrogate escape: both consumed as two U+FFFD | 5 tests, e.g. `table_tests::given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_6_of_6` |
| `trailing_zero_strip_whole_only` | trailing zeros moved into the exponent only when there is no fraction | 13 tests, e.g. `tests::given_values_nested_to_gos_limit_of_ten_thousand_then_one_level_more_is_refused` |
| `exponent_i32` | exponent parsed as `i32` | 7 tests, e.g. `tests::given_an_exponent_gos_big_rat_refuses_then_only_the_same_text_is_equal` |
| `input_size_limit_1mib` | input over 1 MiB refused as not JSON | **nothing** (passed) |
| `string_bound_256` | strings compared on their first 256 characters | **nothing** (passed) |

The first 17 rows are the first round's attempts. `escape_v_accepted` is refused by one test only (share 4 of 6 of the pair table, the row for `"\v"`). The commit message says each of the 17 now fails at least two tests; it fails one. It is still refused, so this does not affect the verdict.

Also reasoned as refused without a run, from rows in the tables: all refused numbers treated as equal to one another, or as unequal to themselves (rows 304 to 343); the zero exemption applied after the million limit (`0e1000001` equal to `0`); `char::to_digit(36)` or `from_str_radix` for `\u` digits (`\u12G4`, `\u+041`); one U+FFFD for each invalid UTF-8 run (`22e28222`); trailing white space only as a space (row 4); objects compared by position (rows 497/498, 743/744); a forgotten length check on arrays or objects.

## Notes

- One test outside this slice, `generated_tests::given_any_character_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does`, ran past nextest's 10 s limit once on this machine when the whole suite was run under load (two runs of the unmodified commit; the second passed all 232 tests). It is not related to A5.

## Appendix: diffs

### `ws_key_only_spaces`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -159,9 +159,9 @@ impl Reader<'_> {
         if matches!(self.open.last(), Some(Open::Array(_))) {
             return Some(());
         }
-        self.skip_space();
+        while self.word(b" ").is_some() {}
         let name = self.string()?;
-        self.skip_space();
+        while self.word(b" ").is_some() {}
         self.word(b":")?;
         if let Some(Open::Object(_, key)) = self.open.last_mut() {
             *key = name;
```

### `ws_no_cr_inside_containers`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -198,7 +198,9 @@ impl Reader<'_> {
 
     /// Passes JSON's white space: space, tab, line feed, carriage return.
     fn skip_space(&mut self) {
-        let space = |byte: &&u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
+        let outside = self.open.is_empty();
+        let space =
+            |byte: &&u8| matches!(byte, b' ' | b'\t' | b'\n') || (outside && **byte == b'\r');
         let passed = self.rest.iter().take_while(space).count();
         self.rest = &self.rest[passed..];
     }
```

### `depth_never_decrement`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -39,6 +39,7 @@ pub(super) fn document(input: &[u8]) -> Option<Document> {
         rest: input,
         nodes: Vec::new(),
         open: Vec::new(),
+        opened: 0,
     };
     let root = reader.root()?;
     Some(Document {
@@ -84,6 +85,7 @@ struct Reader<'a> {
     rest: &'a [u8],
     nodes: Vec<Node>,
     open: Vec<Open>,
+    opened: usize,
 }
 
 impl Reader<'_> {
@@ -121,9 +123,10 @@ impl Reader<'_> {
     /// Opens an array or object, whose first byte is next. It is complete
     /// at once when it is empty.
     fn open(&mut self, container: Open, end: &[u8]) -> Option<Step> {
-        if self.open.len() == MAX_DEPTH {
+        if self.opened == MAX_DEPTH {
             return None;
         }
+        self.opened += 1;
         self.open.push(container);
         self.rest = self.rest.get(1..)?;
         self.skip_space();
```

### `ws_trailing_ascii_trim`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -141,7 +141,11 @@ impl Reader<'_> {
         loop {
             self.skip_space();
             let Some(container) = self.open.last_mut() else {
-                return self.rest.is_empty().then_some(Step::Complete(value));
+                return self
+                    .rest
+                    .trim_ascii()
+                    .is_empty()
+                    .then_some(Step::Complete(value));
             };
             let end = container.add(value);
             if self.word(b",").is_some() {
```

### `literal_first_byte_only`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -187,6 +187,10 @@ impl Reader<'_> {
 
     /// Reads `word`, which must be next.
     fn word(&mut self, word: &[u8]) -> Option<()> {
+        if word.len() > 1 {
+            self.rest = self.rest.get(word.len()..)?;
+            return Some(());
+        }
         self.rest = self.rest.strip_prefix(word)?;
         Some(())
     }
```

### `verbatim_takes_rest`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -51,7 +51,10 @@ pub(super) fn number(text: &[u8]) -> Option<(Number, &[u8])> {
         fraction,
         exponent,
     };
-    let number = exact(&parts).unwrap_or_else(|| Number::Verbatim(text[..length].to_vec()));
+    let number = exact(&parts).unwrap_or_else(|| {
+        let _ = length;
+        Number::Verbatim(text.to_vec())
+    });
     Some((number, rest))
 }
```

### `surrogate_low_no_upper_bound`

```diff
--- a/crates/gotoes/src/idempotency/text.rs
+++ b/crates/gotoes/src/idempotency/text.rs
@@ -76,11 +76,12 @@ fn unicode_escape<'a>(rest: &'a [u8], text: &mut String) -> Option<&'a [u8]> {
 /// The character two UTF-16 code units encode together, when they are a
 /// high surrogate and then a low one.
 fn surrogate_pair(first: u16, second: u16) -> Option<char> {
-    let mut decoded = char::decode_utf16([first, second]);
-    match (decoded.next(), decoded.next()) {
-        (Some(Ok(character)), None) => Some(character),
-        _ => None,
+    if (0xd800..=0xdbff).contains(&first) && second >= 0xdc00 {
+        let high = u32::from(first) - 0xd800;
+        let low = u32::from(second) - 0xdc00;
+        return char::from_u32(0x10000 + (high << 10) + low);
     }
+    None
 }
 
 /// The value of the four hexadecimal digits that begin `rest`, and what
```

### `surrogate_any_first`

```diff
--- a/crates/gotoes/src/idempotency/text.rs
+++ b/crates/gotoes/src/idempotency/text.rs
@@ -76,11 +76,12 @@ fn unicode_escape<'a>(rest: &'a [u8], text: &mut String) -> Option<&'a [u8]> {
 /// The character two UTF-16 code units encode together, when they are a
 /// high surrogate and then a low one.
 fn surrogate_pair(first: u16, second: u16) -> Option<char> {
-    let mut decoded = char::decode_utf16([first, second]);
-    match (decoded.next(), decoded.next()) {
-        (Some(Ok(character)), None) => Some(character),
-        _ => None,
+    if first >= 0xd800 && (0xdc00..=0xdfff).contains(&second) {
+        let high = u32::from(first).wrapping_sub(0xd800) & 0x3ff;
+        let low = u32::from(second) - 0xdc00;
+        return char::from_u32(0x10000 + (high << 10) + low);
     }
+    None
 }
 
 /// The value of the four hexadecimal digits that begin `rest`, and what
```

### `exponent_multi_sign`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -79,7 +79,10 @@ fn some_digits(text: &[u8]) -> Option<(&[u8], &[u8])> {
 
 /// An optional sign and the digits after it, together, and the rest.
 fn signed_digits(text: &[u8]) -> Option<(&[u8], &[u8])> {
-    let sign = usize::from(matches!(text.first(), Some(b'+' | b'-')));
+    let sign = text
+        .iter()
+        .take_while(|byte| matches!(byte, b'+' | b'-'))
+        .count();
     let (digits, _) = some_digits(&text[sign..])?;
     Some(text.split_at(sign + digits.len()))
 }
```

### `bool_in_container_any`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -88,7 +88,7 @@ fn same_value(left: &Document, right: &Document) -> bool {
     while let Some((left_node, right_node)) = pending.pop() {
         match (&left.nodes[left_node], &right.nodes[right_node]) {
             (Node::Null, Node::Null) => {}
-            (Node::Bool(left), Node::Bool(right)) if left == right => {}
+            (Node::Bool(left), Node::Bool(right)) if left == right || pending.len() > 2 => {}
             (Node::Text(left), Node::Text(right)) if left == right => {}
             (Node::Number(left), Node::Number(right)) if left == right => {}
             (Node::Array(left), Node::Array(right)) if left.len() == right.len() => {
```

### `escape_v_accepted`

```diff
--- a/crates/gotoes/src/idempotency/text.rs
+++ b/crates/gotoes/src/idempotency/text.rs
@@ -49,6 +49,7 @@ fn escape<'a>(rest: &'a [u8], text: &mut String) -> Option<&'a [u8]> {
         b'n' => '\n',
         b'r' => '\r',
         b't' => '\t',
+        b'v' => '\u{b}',
         b'u' => return unicode_escape(after, text),
         _ => return None,
     };
```

### `reason_empty_stored_schema_wildcard`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -45,7 +45,7 @@ pub fn idempotency_conflict_reason(
     stored_schema_type: &str,
     stored_data: &[u8],
 ) -> Option<IdempotencyConflictReason> {
-    if prepared_schema_type != stored_schema_type {
+    if !stored_schema_type.is_empty() && prepared_schema_type != stored_schema_type {
         return Some(IdempotencyConflictReason::SchemaTypeDiffers);
     }
     if !equal_json(prepared_data, stored_data) {
```

### `reason_leading_space_trim`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -45,7 +45,7 @@ pub fn idempotency_conflict_reason(
     stored_schema_type: &str,
     stored_data: &[u8],
 ) -> Option<IdempotencyConflictReason> {
-    if prepared_schema_type != stored_schema_type {
+    if prepared_schema_type.trim_start() != stored_schema_type.trim_start() {
         return Some(IdempotencyConflictReason::SchemaTypeDiffers);
     }
     if !equal_json(prepared_data, stored_data) {
```

### `string_bound_64`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -89,7 +89,8 @@ fn same_value(left: &Document, right: &Document) -> bool {
         match (&left.nodes[left_node], &right.nodes[right_node]) {
             (Node::Null, Node::Null) => {}
             (Node::Bool(left), Node::Bool(right)) if left == right => {}
-            (Node::Text(left), Node::Text(right)) if left == right => {}
+            (Node::Text(left), Node::Text(right))
+                if left.chars().take(64).eq(right.chars().take(64)) => {}
             (Node::Number(left), Node::Number(right)) if left == right => {}
             (Node::Array(left), Node::Array(right)) if left.len() == right.len() => {
                 pending.extend(left.iter().copied().zip(right.iter().copied()));
```

### `object_bound_keys`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -94,7 +94,9 @@ fn same_value(left: &Document, right: &Document) -> bool {
             (Node::Array(left), Node::Array(right)) if left.len() == right.len() => {
                 pending.extend(left.iter().copied().zip(right.iter().copied()));
             }
-            (Node::Object(left), Node::Object(right)) if left.keys().eq(right.keys()) => {
+            (Node::Object(left), Node::Object(right))
+                if left.keys().take(16).eq(right.keys().take(16)) && left.len() == right.len() =>
+            {
                 pending.extend(left.values().copied().zip(right.values().copied()));
             }
             _ => return false,
```

### `array_bound`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -92,7 +92,7 @@ fn same_value(left: &Document, right: &Document) -> bool {
             (Node::Text(left), Node::Text(right)) if left == right => {}
             (Node::Number(left), Node::Number(right)) if left == right => {}
             (Node::Array(left), Node::Array(right)) if left.len() == right.len() => {
-                pending.extend(left.iter().copied().zip(right.iter().copied()));
+                pending.extend(left.iter().copied().zip(right.iter().copied()).take(1000));
             }
             (Node::Object(left), Node::Object(right)) if left.keys().eq(right.keys()) => {
                 pending.extend(left.values().copied().zip(right.values().copied()));
```

### `digits_bound_500`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -105,6 +105,9 @@ fn exact(parts: &Parts<'_>) -> Option<Number> {
     if power.unsigned_abs() > LARGEST_POWER_OF_TEN {
         return None;
     }
+    if digits.len() > 500 {
+        return None;
+    }
     let zeros = digits.iter().rev().take_while(|digit| **digit == b'0');
     let trailing = zeros.count();
     digits.truncate(digits.len() - trailing);
```

### `power_limit_positive_only`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -102,7 +102,7 @@
         });
     }
     let power = exponent.checked_sub(i64::try_from(parts.fraction.len()).ok()?)?;
-    if power.unsigned_abs() > LARGEST_POWER_OF_TEN {
+    if power > LARGEST_POWER_OF_TEN as i64 {
         return None;
     }
     let zeros = digits.iter().rev().take_while(|digit| **digit == b'0');
```

### `limit_on_normalised_exponent`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -102,12 +102,12 @@
         });
     }
     let power = exponent.checked_sub(i64::try_from(parts.fraction.len()).ok()?)?;
-    if power.unsigned_abs() > LARGEST_POWER_OF_TEN {
-        return None;
-    }
     let zeros = digits.iter().rev().take_while(|digit| **digit == b'0');
     let trailing = zeros.count();
     digits.truncate(digits.len() - trailing);
+    if (power + trailing as i64).unsigned_abs() > LARGEST_POWER_OF_TEN {
+        return None;
+    }
     Some(Number::Exact {
         negative: parts.negative,
         digits,
```

### `control_exclusive_1f`

```diff
--- a/crates/gotoes/src/idempotency/text.rs
+++ b/crates/gotoes/src/idempotency/text.rs
@@ -14,7 +14,7 @@
     loop {
         let end = rest
             .iter()
-            .position(|byte| matches!(byte, b'"' | b'\\' | 0..=0x1f))?;
+            .position(|byte| matches!(byte, b'"' | b'\\' | 0..0x1f))?;
         let (plain, tail) = rest.split_at(end);
         push_replacing(&mut text, plain);
         let (stop, after) = tail.split_first()?;
```

### `hashmap_fixed_hasher`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -5,7 +5,8 @@
 //! position, and is read and compared with loops, not recursion: Go accepts
 //! 10000 levels of nesting, which recursion would need a large stack for.
 
-use std::collections::BTreeMap;
+use std::collections::HashMap;
+type BTreeMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<std::hash::DefaultHasher>>;
 
 use super::number::{self, Number};
 use super::text;
@@ -104,7 +105,7 @@
         self.skip_space();
         let node = match self.rest.first()? {
             b'[' => return self.open(Open::Array(Vec::new()), b"]"),
-            b'{' => return self.open(Open::Object(BTreeMap::new(), String::new()), b"}"),
+            b'{' => return self.open(Open::Object(BTreeMap::default(), String::new()), b"}"),
             b'"' => Node::Text(self.string()?),
             b't' => self.word(b"true").map(|()| Node::Bool(true))?,
             b'f' => self.word(b"false").map(|()| Node::Bool(false))?,
```

### `verbatim_all_equal`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -6,7 +6,7 @@
 
 /// A JSON number in the form it is compared in. The derived equality is
 /// Go's `equalJSONNumber`.
-#[derive(PartialEq, Eq)]
+#[derive(Eq)]
 pub(super) enum Number {
     /// A number Go's `big.Rat.SetString` parses: `digits` times ten to the
     /// `exponent`, negated when `negative`. `digits` neither begins nor ends
@@ -22,6 +22,16 @@
     Verbatim(Vec<u8>),
 }
 
+impl PartialEq for Number {
+    fn eq(&self, other: &Self) -> bool {
+        match (self, other) {
+            (Number::Exact { negative: a, digits: b, exponent: c }, Number::Exact { negative: d, digits: e, exponent: f }) => a == d && b == e && c == f,
+            (Number::Verbatim(a), Number::Verbatim(b)) => a.eq_ignore_ascii_case(b),
+            _ => false,
+        }
+    }
+}
+
 /// The parts of a number's text.
 struct Parts<'a> {
     negative: bool,
```

### `escape_nul_dropped`

```diff
--- a/crates/gotoes/src/idempotency/text.rs
+++ b/crates/gotoes/src/idempotency/text.rs
@@ -69,7 +69,9 @@
         text.push(character);
         return Some(after_pair);
     }
-    text.push(char::from_u32(first.into()).unwrap_or(char::REPLACEMENT_CHARACTER));
+    if first != 0 {
+        text.push(char::from_u32(first.into()).unwrap_or(char::REPLACEMENT_CHARACTER));
+    }
     Some(after)
 }
```

### `depth_per_kind`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -39,6 +39,7 @@
         rest: input,
         nodes: Vec::new(),
         open: Vec::new(),
+        kinds: [0, 0],
     };
     let root = reader.root()?;
     Some(Document {
@@ -84,6 +85,7 @@
     rest: &'a [u8],
     nodes: Vec<Node>,
     open: Vec<Open>,
+    kinds: [usize; 2],
 }
 
 impl Reader<'_> {
@@ -121,9 +123,11 @@
     /// Opens an array or object, whose first byte is next. It is complete
     /// at once when it is empty.
     fn open(&mut self, container: Open, end: &[u8]) -> Option<Step> {
-        if self.open.len() == MAX_DEPTH {
+        let kind = usize::from(matches!(container, Open::Object(..)));
+        if self.kinds[kind] == MAX_DEPTH {
             return None;
         }
+        self.kinds[kind] += 1;
         self.open.push(container);
         self.rest = self.rest.get(1..)?;
         self.skip_space();
@@ -171,7 +175,9 @@
 
     /// Makes the innermost open array or object a node.
     fn close(&mut self) -> Option<usize> {
-        let node = match self.open.pop()? {
+        let closing = self.open.pop()?;
+        self.kinds[usize::from(matches!(closing, Open::Object(..)))] -= 1;
+        let node = match closing {
             Open::Array(items) => Node::Array(items),
             Open::Object(members, _) => Node::Object(members),
         };
```

### `surrogate_pair_keep_second_on_fail`

```diff
--- a/crates/gotoes/src/idempotency/text.rs
+++ b/crates/gotoes/src/idempotency/text.rs
@@ -69,6 +69,14 @@
         text.push(character);
         return Some(after_pair);
     }
+    if (0xd800..0xdc00).contains(&first)
+        && let Some((second, after_pair)) = second
+        && (0xd800..0xe000).contains(&second)
+    {
+        text.push(char::REPLACEMENT_CHARACTER);
+        text.push(char::REPLACEMENT_CHARACTER);
+        return Some(after_pair);
+    }
     text.push(char::from_u32(first.into()).unwrap_or(char::REPLACEMENT_CHARACTER));
     Some(after)
 }
```

### `trailing_zero_strip_whole_only`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -106,7 +106,7 @@
         return None;
     }
     let zeros = digits.iter().rev().take_while(|digit| **digit == b'0');
-    let trailing = zeros.count();
+    let trailing = if parts.fraction.is_empty() { zeros.count() } else { 0 };
     digits.truncate(digits.len() - trailing);
     Some(Number::Exact {
         negative: parts.negative,
```

### `exponent_i32`

```diff
--- a/crates/gotoes/src/idempotency/number.rs
+++ b/crates/gotoes/src/idempotency/number.rs
@@ -121,5 +121,5 @@
     if text.is_empty() {
         return Some(0);
     }
-    std::str::from_utf8(text).ok()?.parse().ok()
+    std::str::from_utf8(text).ok()?.parse::<i32>().ok().map(i64::from)
 }
```

### `input_size_limit_1mib`

```diff
--- a/crates/gotoes/src/idempotency/parse.rs
+++ b/crates/gotoes/src/idempotency/parse.rs
@@ -35,6 +35,9 @@
 /// Reads `input` as one JSON value with nothing but white space around it.
 /// `None` when it is anything else.
 pub(super) fn document(input: &[u8]) -> Option<Document> {
+    if input.len() > 1 << 20 {
+        return None;
+    }
     let mut reader = Reader {
         rest: input,
         nodes: Vec::new(),
```

### `string_bound_256`

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -95,7 +95,7 @@
         match (&left.nodes[left_node], &right.nodes[right_node]) {
             (Node::Null, Node::Null) => {}
             (Node::Bool(left), Node::Bool(right)) if left == right => {}
-            (Node::Text(left), Node::Text(right)) if left == right => {}
+            (Node::Text(left), Node::Text(right)) if left.chars().take(256).eq(right.chars().take(256)) => {}
             (Node::Number(left), Node::Number(right)) if left == right => {}
             (Node::Array(left), Node::Array(right)) if left.len() == right.len() => {
                 pending.extend(left.iter().copied().zip(right.iter().copied()));
```
