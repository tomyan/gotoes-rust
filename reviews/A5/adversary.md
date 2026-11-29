Commit: 474246006a5f66272b5f7dc1ef66859e8fc4e04e
Verdict: fail

# Test adversary, slice A5 (idempotency classification and JSON equality)

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. Each attempt was applied to a scratch work tree of the commit, formatted with `cargo fmt --all`, and judged by `cargo nextest run --workspace --all-targets` and then `scripts/check full`; it is caught when either refuses it. 29 attempts were run: 11 caught (one of them only by a lint) and 18 passed. Of those that passed, 10 count against the tests, 3 are class (c) variants that mishandle one specific input, 4 are bounds beyond every tested size and do not count, and 1 is an earlier form of attempt 3. Paths in the diffs are under `crates/gotoes/src/`.

The tables are thorough for the grammar, numbers, strings and duplicate keys. What they lack is listed by the passing attempts: white space other than a space between the members of a container, a document with many sibling containers, a refused number followed by differing text, and a few neighbours of tested invalid texts.

## Wrong implementations that passed

### 1. `ws_key_only_spaces`: class (c)

Before an object key that follows a comma, and between a key and its colon, only spaces are passed (not tab, line feed, carriage return). Go accepts all four. Every multi-member object in the tests is on one line, so any pretty-printed object with two members (`{\n "a": 1,\n "b": 2\n}`) is read as invalid and so unequal to everything. The edit is contrived, but the inputs are ones every application sends.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: a multi-line object with two or more members (line feed, tab and CRLF after the comma and before the colon) equal to its one-line form.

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

### 2. `ws_no_cr_inside_containers`: class (c)

Carriage return is white space only outside every array and object. No test has `\r` inside a container, so CRLF pretty-printed JSON is refused. Contrived edit, realistic input.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `{\r\n"a": 1,\r\n"b": [1,\r\n2]\r\n}` equal to `{"a":1,"b":[1,2]}`; in general each of the four white-space bytes in each position (after `[`/`{`, before and after `,`, `:`, before `]`/`}`).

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

### 3. `depth_never_decrement`: class (a)

The nesting limit counts arrays and objects opened in total, never reduced when one closes (the classic forgotten decrement). Every deep text in both tables has at most 10000 containers in total, or more than 10000 open at once, so the answers agree. A shallow payload with more than 10000 arrays/objects (an array of 10001 line-item objects) is refused and so reported as `payload differs` against itself.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `[` + 10001 comma-separated `[]` or `{}` + `]` is valid and equal to itself (and, with one item changed, unequal).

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

### 4. `ws_trailing_ascii_trim`: class (b)

After the value, Rust's `trim_ascii` is used, which also passes form feed. The tables have form feed, vertical tab, NBSP and BOM only before the value; after it only NUL and BOM.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `null\f`, `null\v`, `null\u00a0` (and the same inside a container: `[1\f]`, `[\f1]`) are not JSON.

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

### 5. `literal_first_byte_only`: class (b)

`true`, `false`, `null` are recognised by their first byte and the right number of bytes skipped unchecked. Every wrong literal in the tables has the wrong length or wrong first byte (`nul`, `nulll`, `nil`, `tru`, `fals`, `falsey`, `Null`), so `nule`, `trux`, `falsy`, `nope` are accepted as literals.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: same-length wrong literals: `nulL`, `nule`, `trux`, `tRue`, `falsy`, `falsE`, at the root and inside `[ ]`.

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

### 6. `verbatim_takes_rest`: class (b)

A number Go's `big.Rat` refuses is kept as the number's text plus everything after it in the input (the `[..length]` slice forgotten). Such numbers appear in containers only in `[1e1000001]`, `[1E1000001]`, `{"a":1e1000001}`, `{"a":10e1000000}`, `{"a":0e99999999999999999999}`, never twice with different text after them, and never at the root with trailing white space.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `1e1000001 ` equal to `1e1000001`; `[1e1000001 ]` and `[1e1000001,2]`/`[ 1e1000001 , 2 ]` equal; `{"a":1e1000001,"b":1}` equal to `{"b":1,"a":1e1000001}`.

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

### 7. `surrogate_low_no_upper_bound`: class (b)

A hand-written pair check with no upper bound on the second unit: a high surrogate followed by `\ue000`..`\uffff` is combined into one character. The tables follow a high surrogate only by a low one, another high one, `\u0041`, `\n`, `x`.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `"\ud83d\ue000"` equal to `"\ufffd\ue000"`, and `"\ud83d\uffff"` equal to `"\ufffd\uffff"`.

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

### 8. `surrogate_any_first`: class (b)

Any first unit from D800 up is treated as a high surrogate when a low one follows, so low+low and (E000..FFFF)+low are combined. The tables have a low surrogate first only when alone or followed by a high one.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `"\udc00\udc00"` equal to `"\ufffd\ufffd"`; `"\ue000\udc00"` and `"\uffff\udc00"` unequal to any single character and equal to the character followed by `\ufffd`.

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

### 9. `exponent_multi_sign`: class (b)

Any run of signs is accepted after `e`. The invalid numbers in the table have a sign with no digits (`1e+`, `1e-`) but never two signs.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `1e+-1`, `1e--1`, `1e++1` are not JSON.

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

### 10. `bool_in_container_any`: class (c)

Two booleans count as equal whenever more than two pairs are waiting to be compared. The only arrays of differing booleans have three items, where the booleans are reached with two pairs or fewer waiting.

Caught by: nothing (nextest and `scripts/check full` both pass).

Test needed: `[1,2,3,true]` unequal to `[1,2,3,false]`, and `{"a":1,"b":2,"c":3,"d":true}` unequal to the same with `false` (a boolean compared while several siblings are pending).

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

## Class (c) variants whose only fault is one specific input

### `escape_v_accepted`

`\v` accepted as an escape (Go refuses it). The refused escapes tested are `\a \x \U \' \0 \ `. Caught by: nothing.

Test needed: `"\v"` and `"\e"` are not JSON.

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

An empty stored schema type matches any prepared one. The table has an empty prepared schema type against a stored one, not the reverse. Caught by: nothing.

Test needed: prepared `quote_received_v1`, stored ``, equal payloads: `schema type differs`.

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

Leading white space of the schema types is ignored. The table has a trailing space only. Caught by: nothing.

Test needed: prepared ` quote_received_v1`, stored `quote_received_v1`: `schema type differs`.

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

## Bounds beyond every size the tests use (do not count)

The tests cover a range of sizes in each case, so these fall under the exception. None was caught.

### `string_bound_64`

Strings compared on their first 64 characters only. Strings in the tests range from 0 to about 30 characters.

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

Object keys compared for the first 16 only (sizes still compared). Objects in the tests have 0 to 3 keys.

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

Only the first 1000 items of an array compared. Arrays in the tests have 0 to 300 items.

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

A number with more than 500 significant digits compared as text. Numbers in the tests have 1 to 60 significant digits (and 401 with trailing zeros).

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

## Attempts that were caught

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| ws_formfeed_everywhere | form feed added to the white-space set | `table_tests` share 1 of 3 (`\fnull`) |
| ws_no_cr_in_containers (first form) | as attempt 2, written with a nested loop | clippy `excessive_nesting` only, not a test; rewritten as attempt 2, which passed |
| utf8_lossy | `String::from_utf8_lossy` (one U+FFFD for a whole incomplete sequence) | `table_tests` share 1 of 3 |
| limit_on_raw_exponent | the million limit applied to the written exponent, not the power of ten | `tests::given_an_exponent_gos_big_rat_refuses_then_only_the_same_text_is_equal` |
| digits_u128 | more than 38 significant digits compared as text | `table_tests` share 1 of 3 (60-digit numbers) |
| negative_lost_on_trailing_zeros | sign dropped for a number with trailing zeros and a power of ten of zero or more | `table_tests` share 1 of 3 |
| first_key_wins | first value of a repeated key kept | `tests::given_a_key_written_twice_then_the_last_value_is_the_one_compared` |
| surface_no_must_use | `#[must_use]` removed from `equal_json` | `scripts/check full`, lints (clippy `must_use_candidate`) |
| surface_copy_hash | `Copy, Hash` added to the derives | `scripts/check full`, structure (`public-surface.txt`) |
| surface_non_exhaustive | `#[non_exhaustive]` on the enum | `tests/public_api.rs` does not compile (exhaustive match) |
| surface_no_eq | `Eq` removed | `tests/public_api.rs` does not compile (`assert_value_type`) |
| depth_counts_total (first form) | a variant of attempt 3 with a partial reset | passed; superseded by attempt 3 |

Reasoned as caught from the tables without a run (the text that catches each is in the table): identical bytes treated as equal without parsing (the diagonal of invalid texts); `f64` comparison (`9007199254740993`, `0.1000000000000000055511151231257827`, `4.9e-324`); zero decided before the exponent is checked (`0e9223372036854775808`); depth counted for arrays only or for arrays and objects apart (`[{"a":` 5000 times with leaf `[]`); either closing bracket accepted (`[1}`, `{"a":[}`, `{"a":{]}`); `from_str_radix` hex (`\u+041`); `is_ascii_control` in strings (raw `0x7f`); case-insensitive or trimmed schema types; the payload checked before the schema type (prepared payload `{` with different schema types).
