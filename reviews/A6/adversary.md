Commit: 0677654a2fe0bcb3533b7d26b0659e21cdaf2c2b
Verdict: fail

# Test adversary report, slice A6 (sequence reference markers)

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. Each attempt was made in a
scratch work tree at the reviewed commit, formatted with `cargo fmt --all`,
and judged with `cargo nextest run --workspace --all-targets` and
`scripts/check full`. "Passed" means both accepted the wrong implementation.
The unchanged commit passes both (151 tests).

Summary: eleven wrong implementations passed, four were caught. Two are
class (a), four class (b), three class (c), and two are class (c) variants
that only mishandle a specific input no table row holds. No variant fell
under the exception for a bound beyond every tested size.

The find and patch tables are strong: every attempt on result order, error
precedence, occurrence counting, the edge bytes and the borrowed result was
refused. The gaps are in `SeqRefMarkers`, in `random_seq_ref_marker` (whose
output is only checked for range), and in the parts of signatures that
`public-surface.txt` does not hold (continuation lines).

## Passed: class (a)

### M2. `random_seq_ref_marker` draws from 32 random bits

Markers fall in [10^15, 10^15 + 2^32), a range two million times smaller
than documented, so the chance bound in the module documentation is false
by that factor. A wrong `getrandom` function or a narrowing conversion is a
plausible slip. No test looks at how draws are spread: one checks the range
and the digit count, and the "none repeats" test takes its markers through
`SeqRefMarkers`, which removes repeats itself. M3 below shows the same gap
admits a source with no randomness at all.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -35,7 +35,8 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 ///
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    marker_from_random_bits(getrandom::u64).map_err(|cause| SeqRefError::Draw(cause.to_string()))
+    marker_from_random_bits(|| getrandom::u32().map(u64::from))
+        .map_err(|cause| SeqRefError::Draw(cause.to_string()))
 }
 
 /// Makes a marker from 64 random bits at a time. The low 53 bits are an
```

Result: passed both.

Test needed: over the 10,000 raw draws of `random_seq_ref_marker`, (1) no
value occurs twice, (2) each of the 53 bits of `marker - MIN_SEQ_REF_MARKER`
is seen both set and clear, and (3) the lowest draw is in the bottom
hundredth of the range and the highest in the top hundredth. Each fails by
chance with probability far below 1e-40.

### S2. `patch_seq_ref_markers` ties the result's lifetime to `markers` and `seqs`

The three references need written lifetimes; giving all of them `'a` is a
common lazy choice. An application that builds its markers or sequences in a
local and returns the patched data (borrowed from `data` alone) no longer
compiles. `public-surface.txt` holds only the first line of the signature,
and every test keeps `markers` and `seqs` alive as long as the result, or
passes promoted constants.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -25,8 +25,8 @@ use super::{SeqRefError, SeqRefMarker};
 /// store.
 pub fn patch_seq_ref_markers<'a>(
     data: &'a [u8],
-    markers: &[SeqRefMarker],
-    seqs: &[i64],
+    markers: &'a [SeqRefMarker],
+    seqs: &'a [i64],
 ) -> Result<Cow<'a, [u8]>, SeqRefError> {
     if markers.is_empty() {
         return Ok(Cow::Borrowed(data));
```

Result: passed both.

Test needed: in `tests/public_api.rs`, a function
`fn patched<'a>(data: &'a [u8]) -> Cow<'a, [u8]>` that creates the located
markers and a `Vec<i64>` of sequences as locals and returns the result of
`patch_seq_ref_markers`. (Putting whole signatures on the surface, not
their first line, would also close this and E1's kind.)

## Passed: class (b)

### M1. `SeqRefMarkers` remembers only the last marker handed out

A lazy author's version of "distinct". A source that returns A, B, A hands
out A twice in one append, which is the one thing the type exists to
prevent. Every test's repeating source repeats the marker handed out
immediately before. Classed (b) and not (a) only because the stores' random
source returns an earlier marker with probability about 1e-16; for any other
source the type's guarantee is gone.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -1,7 +1,5 @@
 //! Drawing markers and handing out distinct ones.
 
-use std::collections::HashSet;
-
 use super::SeqRefError;
 
 /// The lowest marker, 10^15. It keeps every marker at 16 digits, above any
@@ -64,15 +62,14 @@ pub(super) fn marker_from_random_bits<E>(
 #[derive(Debug)]
 pub struct SeqRefMarkers<S> {
     source: S,
-    used: HashSet<i64>,
+    last: Option<i64>,
 }
 
 impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
     /// Starts handing out markers from `source`.
     #[must_use]
     pub fn new(source: S) -> Self {
-        let used = HashSet::new();
-        Self { source, used }
+        Self { source, last: None }
     }
 
     /// Returns a marker that no earlier call on this value returned. A
@@ -95,7 +92,8 @@ impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
             if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
                 return Err(SeqRefError::MarkerOutOfRange(marker).into());
             }
-            if self.used.insert(marker) {
+            if self.last != Some(marker) {
+                self.last = Some(marker);
                 return Ok(marker);
             }
         }
```

Result: passed both.

Test needed: a source returning A, B, A, C: the third `next` returns C and
the source has been called four times; and a source returning A, B, then A
for ever: the third `next` is `MarkerSourceRepeats` after eight more draws.

### M6. A repeat is checked before the range

A reordering of the two checks. A source that returns the same out-of-range
value on two calls gets `MarkerOutOfRange` the first time and, the second
time, eight draws and `MarkerSourceRepeats`. Go checks the range first on
every draw. Every out-of-range test takes one marker from a fresh value.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -92,12 +92,13 @@ impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
     pub fn next(&mut self) -> Result<i64, E> {
         for _ in 0..MAX_SEQ_REF_MARKER_DRAWS {
             let marker = (self.source)()?;
+            if !self.used.insert(marker) {
+                continue;
+            }
             if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
                 return Err(SeqRefError::MarkerOutOfRange(marker).into());
             }
-            if self.used.insert(marker) {
-                return Ok(marker);
-            }
+            return Ok(marker);
         }
         Err(SeqRefError::MarkerSourceRepeats.into())
     }
```

Result: passed both.

Test needed: one `SeqRefMarkers` whose source is stuck on an out-of-range
value; two calls of `next`, each `MarkerOutOfRange` with one draw.

### M4. `SeqRefError::Draw` drops the random source's error

The text of a real draw failure is not reachable from any test, so any text
passes, including one without the cause.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -35,7 +35,8 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 ///
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    marker_from_random_bits(getrandom::u64).map_err(|cause| SeqRefError::Draw(cause.to_string()))
+    marker_from_random_bits(getrandom::u64)
+        .map_err(|_| SeqRefError::Draw("the random source failed".to_owned()))
 }
 
 /// Makes a marker from 64 random bits at a time. The low 53 bits are an
```

Result: passed both.

Test needed: a seam. Move the `map_err` into a `pub(super)` function that
takes the source of bits (as `marker_from_random_bits` does) and test it
with a failing source: the result is `Draw` holding the source's text.

### Q1. Unprintable characters past ASCII in quoted bytes

`quote.rs` documents that it differs from Go's `%q` for valid UTF-8
characters Go finds unprintable (U+0080 to U+00A0, U+2028 and others). No
test or table row holds one, so neither Go's form nor the crate's documented
form is pinned: this variant writes a third form (`\u{a0}`) and passes.

```diff
--- a/crates/gotoes/src/seq_ref/quote.rs
+++ b/crates/gotoes/src/seq_ref/quote.rs
@@ -42,6 +42,9 @@ fn write_character(formatter: &mut fmt::Formatter<'_>, character: char) -> fmt::
         '\t' => formatter.write_str("\\t"),
         '\u{b}' => formatter.write_str("\\v"),
         '\0'..='\u{1f}' | '\u{7f}' => write!(formatter, "\\x{:02x}", u32::from(character)),
+        '\u{80}'..='\u{a0}' | '\u{2028}' | '\u{2029}' => {
+            write!(formatter, "{}", character.escape_unicode())
+        }
         _ => formatter.write_char(character),
     }
 }
```

Result: passed both.

Test needed: rows in the patch table (or cases in `error_tests.rs`) for a
span holding U+0085, U+00A0, U+00AD and U+2028, asserting the text the
crate is meant to produce. If the documented difference from Go stays, the
test should assert the crate's form and name the difference.

## Passed: class (c)

### M5. The markers handed out are forgotten after a refusal for repeats

After `MarkerSourceRepeats`, an earlier marker can be handed out again. The
one test that continues after that refusal has the source move to a new
value.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -99,6 +99,7 @@ impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
                 return Ok(marker);
             }
         }
+        self.used.clear();
         Err(SeqRefError::MarkerSourceRepeats.into())
     }
 }
```

Result: passed both.

Test needed: after `MarkerSourceRepeats`, a source that returns the earlier
marker and then a new one: `next` returns the new one, with two draws. The
same after a source error and after `MarkerOutOfRange` (forgetting there
also passes by reasoning: the public API test's later values are new or are
checked only against the marker handed out last).

### E1. `MarkerRepeated::count` is `u64`, not `usize`

Variant fields are not on `public-surface.txt` (they have no `pub`), and
the tests give `count`, `assigned`, `start`, `end` and `batch_index` of the
refusals as untyped literals or format them, so their types are free. An
application binding `count` to a `usize` stops compiling.

```diff
--- a/crates/gotoes/src/seq_ref/error.rs
+++ b/crates/gotoes/src/seq_ref/error.rs
@@ -32,7 +32,7 @@ pub enum SeqRefError {
         /// The marker written for the reference.
         marker: i64,
         /// How many times the digits occur, overlapping ones included.
-        count: usize,
+        count: u64,
     },
     /// The marker's digits occur once, as part of a longer number token.
     MarkerInsideLongerToken {
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -64,7 +64,7 @@ fn locate(data: &[u8], reference: SeqRefMarker) -> Result<SeqRefMarker, SeqRefEr
     };
     let others = occurrences.count();
     if others > 0 {
-        let count = others + 1;
+        let count = u64::try_from(others + 1).unwrap_or(u64::MAX);
         return Err(SeqRefError::MarkerRepeated {
             batch_index,
             marker,
```

Result: passed both.

Test needed: in the `search_fields` and `patch_fields` matches of
`tests/public_api.rs`, bind each field to a typed local
(`let count: &usize = count;`, likewise `batch_index`, `assigned`, `start`,
`end`, `marker: &i64`, `found: &Vec<u8>`).

### M3. `random_seq_ref_marker` is a counter (same gap as M2)

Deliberate, listed to show how far the gap in M2 goes: markers are 10^15,
10^15 + 1, ... with no randomness. The test for M2 refuses it.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -35,7 +35,11 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 ///
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    marker_from_random_bits(getrandom::u64).map_err(|cause| SeqRefError::Draw(cause.to_string()))
+    static DRAWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
+    marker_from_random_bits(|| {
+        getrandom::u64().map(|_| DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
+    })
+    .map_err(|cause| SeqRefError::Draw(cause.to_string()))
 }
 
 /// Makes a marker from 64 random bits at a time. The low 53 bits are an
```

Result: passed both.

## Passed: class (c), only one specific input no table row holds

### P1. A span is compared with the marker as a number

Accepts a span holding `+1234567890123456` or `01234567890123456` for
marker 1234567890123456 and replaces it; Go refuses both.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -73,7 +73,10 @@ fn bytes_before_marker<'a>(
             end,
         });
     };
-    if held != marker.to_string().as_bytes() {
+    let number = std::str::from_utf8(held)
+        .ok()
+        .and_then(|text| text.parse::<i64>().ok());
+    if number != Some(marker) {
         let found = held.to_vec();
         return Err(SeqRefError::SpanHoldsOtherBytes {
             batch_index,
```

Result: passed both.

Test needed: patch table rows for a span holding the marker's digits after
a `+` and after a `0`, each refused as holding other bytes.

### F6. A negative marker is refused only after a digit

For a negative marker, `.`, `e`, `E`, `+` and `-` before it are accepted
(`1e-5` locates marker -5); Go refuses them. The edge table uses one
positive marker and the only negative row with a refusing byte before has a
digit. Markers in range are never negative.

```diff
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -72,7 +72,7 @@ fn locate(data: &[u8], reference: SeqRefMarker) -> Result<SeqRefMarker, SeqRefEr
         });
     }
     let end = start + digits.len();
-    if !is_whole_number_token(data, start, end) {
+    if !is_whole_number_token(data, start, end, marker < 0) {
         return Err(SeqRefError::MarkerInsideLongerToken {
             batch_index,
             marker,
@@ -97,8 +97,11 @@ fn occurrences<'a>(data: &'a [u8], digits: &'a [u8]) -> impl Iterator<Item = usi
 
 /// Reports whether `data[start..end]` is bounded on both sides by the edge
 /// of the data or by a byte that cannot continue a JSON number.
-fn is_whole_number_token(data: &[u8], start: usize, end: usize) -> bool {
-    let before = start.checked_sub(1).and_then(|index| data.get(index));
+fn is_whole_number_token(data: &[u8], start: usize, end: usize, signed: bool) -> bool {
+    let before = start
+        .checked_sub(1)
+        .and_then(|index| data.get(index))
+        .filter(|byte| !signed || byte.is_ascii_digit());
     let after = data.get(end);
     !before
         .into_iter()
```

Result: passed both.

Test needed: find table rows for marker -5 in `1e-5`, `--5`, `+-5` and
`.-5`, or the 256-byte edge table run a second time with a negative marker.

## Bounds beyond every tested size

None found.

## Caught

### S1. Extra bounds on `SeqRefMarkers::next` in a `where` clause

`E: Debug + Send + Sync + 'static` holds for every error type the tests
use. Refused by `scripts/check full`, stage structure: the `where` clause
moves the `{` off the `pub fn next` line, so `public-surface.txt` no longer
matches. `cargo nextest run` alone accepts it. A bound cannot be added
without changing either that line or the `impl` line, which is also held.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -89,7 +89,10 @@ impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
         clippy::should_implement_trait,
         reason = "Go's name. It is not an iterator's next: it returns a refusal and never ends"
     )]
-    pub fn next(&mut self) -> Result<i64, E> {
+    pub fn next(&mut self) -> Result<i64, E>
+    where
+        E: std::fmt::Debug + Send + Sync + 'static,
+    {
         for _ in 0..MAX_SEQ_REF_MARKER_DRAWS {
             let marker = (self.source)()?;
             if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
```

### C1. Patch orders the markers by `end`

Refused by `seq_ref::table_tests::given_each_patch_case_when_patched_then_the_result_is_gos`.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -32,7 +32,7 @@ pub fn patch_seq_ref_markers<'a>(
         return Ok(Cow::Borrowed(data));
     }
     let mut ordered = markers.to_vec();
-    ordered.sort_by_key(|marker| marker.start);
+    ordered.sort_by_key(|marker| marker.end);
     let mut patched = Vec::with_capacity(data.len());
     let mut copied = 0;
     for marker in &ordered {
```

### C2. Find returns the markers in data order

Refused by `seq_ref::table_tests::given_each_find_case_when_found_then_the_result_is_gos`
and `public_api::given_only_public_items_then_markers_are_handed_out_found_and_patched`.

```diff
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -44,7 +44,12 @@ pub fn find_seq_ref_markers(
     data: &[u8],
     markers: &[SeqRefMarker],
 ) -> Result<Vec<SeqRefMarker>, SeqRefError> {
-    markers.iter().map(|marker| locate(data, *marker)).collect()
+    let mut located = markers
+        .iter()
+        .map(|marker| locate(data, *marker))
+        .collect::<Result<Vec<_>, _>>()?;
+    located.sort_by_key(|marker| marker.start);
+    Ok(located)
 }
 
 /// `reference` with the bounds of its one occurrence in `data`.
```

### C3. Patch returns the data borrowed whenever nothing changed

Refused by `seq_ref::patch_tests::given_a_marker_when_patched_then_the_result_is_new_bytes`.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -48,6 +48,9 @@ pub fn patch_seq_ref_markers<'a>(
         copied = marker.end;
     }
     patched.extend_from_slice(data.get(copied..).unwrap_or_default());
+    if patched == data {
+        return Ok(Cow::Borrowed(data));
+    }
     Ok(Cow::Owned(patched))
 }
 
```

### Refused by reading the tables, not run

Checked against the rows of `golden/seq_ref.json` and the ported tests
without a run: counting occurrences without overlap ("overlapping itself
once"), refusals checked kind by kind across all markers and not marker by
marker ("the first is repeated and the second missing", "the first is
inside a longer token and the second missing"), patch validating all spans
before any sequence ("the first marker names a position without a sequence
and the second has a bad span"), patch checking in the order given ("the
later span is given first and overlaps"), text searches that count
characters or replace invalid bytes ("after a multi-byte character", "after
bytes that are not UTF-8"), any change to the set of bytes that continue a
number (the 256-byte edge table, both sides), and any change to the quoting
of a single byte (the 256-byte held table).

## Notes

- Go sorts the markers with `sort.Slice`, which is not stable, so the order
  of two markers with one `start` is not defined by the reference; variants
  that differ only there were not counted as wrong.
