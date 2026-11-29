Commit: 55919d5523aa6194b596fc001594f2499e0460ac
Verdict: fail

# Test adversary report, slice A6 (sequence reference markers), second round

Base e7ad7e3a28f7edd39f064c71494706256e2d004f; first round reviewed 0677654.
Each attempt was made in a scratch work tree at the reviewed commit,
formatted with `cargo fmt --all`, and judged with
`cargo nextest run --workspace --all-targets` and `scripts/check full`.
"Caught" means either refused it. The unchanged commit passes both (161
tests).

## Summary and how the verdict was reached

- All eleven wrong implementations of the first round are now caught.
- No class (a) or class (b) wrong implementation was found that passes.
- Three class (c) variants pass and count under the rule (N3, N4b, N2).
  Each is a deliberate edit to the one line that wires
  `random_seq_ref_marker` to the operating system's random source. For two
  of them (N3, N4b) no test inside the process can refuse the variant at
  all; for N2 a stronger statistical test would refuse this variant and
  admit the next one.
- Two variants pass under the bounds exception and do not count (N1, D2).
- Three class (c) variants whose only fault is one specific input that no
  table row holds are listed under their own heading (N5, N6, N7).

The verdict is `fail` because the agent file's rule fails a slice when any
wrong implementation passed and its one exception names bounds only. I have
not widened the exception myself. Whether deliberate edits that no test of
this slice could refuse should block the merge is a decision for whoever
owns the rule; if they are set aside, nothing found in this round counts.

## 1. The eleven of the first round, re-run

Each was remade on the new code and is caught.

| Variant | Caught by |
| --- | --- |
| M2, 32 random bits | `markers_tests::given_many_draws_when_drawn_then_they_are_spread_over_the_whole_range` (bits seen set) |
| S2, one lifetime for all three arguments | does not compile: `public_api.rs`, `patched_with_local_markers`, E0515 for `located` and for `seqs` |
| M1, only the last marker remembered | `given_a_source_that_returns_the_marker_before_the_last_when_taken_then_it_is_drawn_again` and `given_a_source_stuck_on_the_marker_before_the_last_when_taken_then_refuses_after_eight_draws` |
| M6, repeat checked before range | `given_a_source_stuck_outside_the_range_when_taken_twice_then_each_refuses_after_one_draw` |
| M4, `Draw` drops the cause (in `draw_marker`) | `given_a_source_of_bits_that_fails_when_a_marker_is_drawn_then_the_refusal_holds_its_text` |
| Q1, unprintable characters written as `\u{..}` | `error_tests::given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is` |
| M5, markers forgotten after a refusal | `given_a_refusal_when_the_source_then_returns_an_earlier_marker_then_it_is_drawn_again` |
| E1, `count: u64` | does not compile: `public_api.rs`, `fields(..., &[batch_index, count], ...)`, E0308 |
| M3, a counter | the spread test (bits seen set) |
| P1, span compared as a number | `table_tests::given_each_patch_case_when_patched_then_the_result_is_gos` (the rows after a plus sign and after a zero) |
| F6, negative marker refused only after a digit | `given_each_byte_before_or_after_a_negative_marker_when_found_then_the_result_is_gos` and the find table |

### The allowance of one repeat in 10,000 draws

It does not let a wrong implementation through that would otherwise be
caught reliably. Measured with a source of N distinct values whose 53 bits
all vary (N2 below), running the spread test 40 times:

- 2^32 values: passed 40 of 40. Expected equal pairs 0.012, so it would
  pass 98.8% of runs with no allowance and passes 99.99% with it.
- 2^27 values: passed 36 of 40. With no allowance it would pass about 66%
  of runs; with it, about 93%.

So the allowance moves a source of about 2^26 to 2^30 values from "fails
often" to "fails sometimes"; neither is a reliable pass, and a source of
2^32 values or more passes either way. What refuses the plausible
low-entropy mistakes (a 32-bit draw, a shifted draw, a counter) is the
check that every bit is seen set and clear, not the repeat count.

## 2. The changed code

### `bytes_around_marker` (patch.rs): nothing passes

- B1, the tail taken after the marker given last, not the one last in the
  data: caught by the patch table, `patch_tests::given_two_markers_in_nested_data...`
  and the public API test.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -35,10 +35,12 @@ pub fn patch_seq_ref_markers<'a>(
     ordered.sort_by_key(|marker| marker.start);
     let mut patched = Vec::with_capacity(data.len());
     let mut copied = 0;
-    let mut after = data;
+    let after = markers
+        .last()
+        .and_then(|marker| data.get(marker.end..))
+        .unwrap_or_default();
     for marker in &ordered {
-        let unchanged;
-        (unchanged, after) = bytes_around_marker(data, marker, copied)?;
+        let (unchanged, _) = bytes_around_marker(data, marker, copied)?;
         let batch_index = marker.batch_index;
         let assigned = seqs.len();
         let seq = seqs.get(batch_index).ok_or(SeqRefError::NoSequence {
```

- B5, the digits checked before the overlap with the marker before:
  caught by the patch table ("two spans that overlap by one byte").

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -76,10 +76,16 @@ fn bytes_around_marker<'a>(
     let Some((up_to_end, after)) = data.split_at_checked(end) else {
         return Err(outside);
     };
-    let (Some(unchanged), Some(held)) = (up_to_end.get(copied..start), up_to_end.get(start..))
-    else {
+    let Some(held) = up_to_end.get(start..) else {
         return Err(outside);
     };
+    if held == marker.to_string().as_bytes() {
+        let Some(unchanged) = up_to_end.get(copied..start) else {
+            return Err(outside);
+        };
+        return Ok((unchanged, after));
+    }
+    let unchanged = held;
     if held != marker.to_string().as_bytes() {
         let found = held.to_vec();
         return Err(SeqRefError::SpanHoldsOtherBytes {
```

- By reading: `split_at_checked(end)` with `end` equal to the length is
  held by "a span ending at the end of the data" and one past it by "a span
  ending one past the data"; `start > end` by the two "ends before it
  starts" rows; the tail after the last marker by every row with bytes
  after a marker; P1 and the new rows hold the comparison of the digits.

### `draw_marker` (markers.rs)

- M4 in `draw_marker` itself is caught (above). Drawing twice or ignoring
  the bits is caught by
  `given_a_source_of_bits_that_answers_when_a_marker_is_drawn_then_it_is_made_from_the_bits`.
- N4, `random_seq_ref_marker` not using the seam and dropping the cause:
  caught by `scripts/check full`, stage lints (`draw_marker` is never
  used); nextest alone accepts it.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -36,7 +36,8 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 ///
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    draw_marker(getrandom::u64)
+    marker_from_random_bits(getrandom::u64)
+        .map_err(|_| SeqRefError::Draw("the random source failed".to_owned()))
 }
 
 /// Draws a marker from `random_bits`, a source of 64 random bits at a time.
```

- N4b passes; see section 4.

## 3. A new attempt on the whole slice

### Tried, nothing passes (class (a) and (b) candidates)

- Markers: only the last marker remembered (M1); the range checked after
  the repeat (M6); state lost on each kind of refusal (M5, and by reading
  the same test for a source error and an out-of-range value); a draw
  narrowed to 32 bits or shifted (M2 and by reading: low bits never set); a
  biased draw (modulo in place of rejection: the draw-count tests of
  `marker_from_random_bits`); the limit of eight draws on each side.
- Find: G1, occurrences counted without overlap, caught by the find table.

```diff
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -90,9 +90,16 @@ fn locate(data: &[u8], reference: SeqRefMarker) -> Result<SeqRefMarker, SeqRefEr
 /// included, in ascending order. `digits` is the text of an integer, so it
 /// is never empty.
 fn occurrences<'a>(data: &'a [u8], digits: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
-    data.windows(digits.len())
-        .enumerate()
-        .filter_map(move |(index, window)| (window == digits).then_some(index))
+    let mut from = 0;
+    std::iter::from_fn(move || {
+        let found = data
+            .get(from..)?
+            .windows(digits.len())
+            .position(|window| window == digits)?;
+        let index = from + found;
+        from = index + digits.len();
+        Some(index)
+    })
 }
 
 /// Reports whether `data[start..end]` is bounded on both sides by the edge
```

  By reading the rows: refusals checked kind by kind across markers,
  results in data order or sorted by position, text searches on characters,
  any change to the bytes that continue a number on either side for a
  positive or a negative marker (two 256-byte tables), the digits of a
  negative marker.
- Patch: P1, B1, B5 above; by reading: order of validation across and
  inside markers, sequences by place and not by batch position, the
  borrowed result (also held from outside the crate now).
- Quoting: every single byte (256-byte table), the invalid sequences, the
  seven unprintable characters.
- Public surface: S2 and E1 above; a `where` clause on `next` or on the
  struct moves the `{` and is refused by the structure stage (S1 of the
  first round); `#[non_exhaustive]` on either type does not compile in
  `public_api.rs`; a field that is not `Send` or `Sync` fails
  `assert_shared_debug`. Changing `data` or `markers` of
  `find_seq_ref_markers` to `impl AsRef` or an iterator still passes but
  accepts everything the declared signature accepts, so I did not count it
  as wrong.

## 4. Passed and counted under the rule: class (c)

All three are deliberate edits. None is a mistake a careless author would
make, and none changes a result an application can observe in one process.

### N3. `random_seq_ref_marker` is a deterministic generator

A counter mixed with fixed constants. Every statistical check passes; two
processes hand out the same markers. No test inside one process can tell
this from the operating system's source.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -36,7 +36,16 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 ///
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    draw_marker(getrandom::u64)
+    static DRAWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
+    draw_marker(|| {
+        getrandom::u64().map(|_| {
+            let count = DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
+            let mut mixed = count.wrapping_mul(0x9e37_79b9_7f4a_7c15);
+            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
+            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
+            mixed ^ (mixed >> 31)
+        })
+    })
 }
 
 /// Draws a marker from `random_bits`, a source of 64 random bits at a time.
```

Result: passed both. Test needed: none exists in-process. The alternative
is a rule in review, or a lint, that the body of `random_seq_ref_marker` is
`draw_marker(getrandom::u64)` and nothing else.

### N4b. `random_seq_ref_marker` replaces the seam's refusal

The seam is used, so the dead-code lint is quiet, and its text is thrown
away afterwards. The operating system's source cannot be made to fail in a
test.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -37,6 +37,7 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
     draw_marker(getrandom::u64)
+        .map_err(|_| SeqRefError::Draw("the random source failed".to_owned()))
 }
 
 /// Draws a marker from `random_bits`, a source of 64 random bits at a time.
```

Result: passed both. Test needed: none exists in-process; as for N3.

### N2. 32 random bits spread over all 53

Markers take 2^32 values, with every bit varying and both ends of the range
reached. It passed 40 of 40 runs of the spread test.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -36,7 +36,12 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 ///
 /// Returns [`SeqRefError::Draw`] when the random source fails.
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    draw_marker(getrandom::u64)
+    draw_marker(|| {
+        getrandom::u32().map(|bits| {
+            let bits = u64::from(bits);
+            (bits << 21) | (bits >> 11)
+        })
+    })
 }
 
 /// Draws a marker from `random_bits`, a source of 64 random bits at a time.
```

Result: passed both. Test needed: a check that the low bits of the offset
are not a function of the high bits (here, that some draw has low 21 bits
different from its top 21 bits). It refuses this variant and not the next
deliberate one; N3 passes any such test.

## 5. Passed under the bounds exception (not counted)

### N1. `SeqRefMarkers` remembers only the last two markers

The tests hold a repeat of the marker handed out last and of the one before
it, two distances, which meets the exception's "range of sizes" at its
thinnest.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -1,6 +1,5 @@
 //! Drawing markers and handing out distinct ones.
 
-use std::collections::HashSet;
 use std::fmt;
 
 use super::SeqRefError;
@@ -75,15 +74,17 @@ pub(super) fn marker_from_random_bits<E>(
 #[derive(Debug)]
 pub struct SeqRefMarkers<S> {
     source: S,
-    used: HashSet<i64>,
+    used: [Option<i64>; 2],
 }
 
 impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
     /// Starts handing out markers from `source`.
     #[must_use]
     pub fn new(source: S) -> Self {
-        let used = HashSet::new();
-        Self { source, used }
+        Self {
+            source,
+            used: [None; 2],
+        }
     }
 
     /// Returns a marker that no earlier call on this value returned. A
@@ -106,7 +107,8 @@ impl<S: FnMut() -> Result<i64, E>, E: From<SeqRefError>> SeqRefMarkers<S> {
             if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
                 return Err(SeqRefError::MarkerOutOfRange(marker).into());
             }
-            if self.used.insert(marker) {
+            if !self.used.contains(&Some(marker)) {
+                self.used = [self.used[1], Some(marker)];
                 return Ok(marker);
             }
         }
```

Result: passed both. Recommended though not required by the rule: one test
that hands out a few hundred markers from a scripted source and then has
the source return the first again.

### D2. The draw gives up rejecting after four offsets past the range

The tests hold zero, one and three rejected offsets in a row. Four in a row
happen with probability about 1.5e-4 per marker, after which this variant
returns a biased marker.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -56,11 +56,16 @@ pub(super) fn draw_marker<C: fmt::Display>(
 pub(super) fn marker_from_random_bits<E>(
     mut random_bits: impl FnMut() -> Result<u64, E>,
 ) -> Result<i64, E> {
+    let mut rejected = 0;
     loop {
         let offset = random_bits()? & OFFSET_BITS;
         if offset < SPAN {
             return Ok(MIN_SEQ_REF_MARKER + offset.cast_signed());
         }
+        rejected += 1;
+        if rejected > 3 {
+            return Ok(MIN_SEQ_REF_MARKER + (offset % SPAN).cast_signed());
+        }
     }
 }
 
```

Result: passed both.

## 6. Class (c), only one specific input no table row holds

### N5. Patch drops a marker given twice with the same batch position

Go refuses the second (its span starts inside the first). The row "one
marker given twice" has two batch positions, so the two entries differ.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -33,6 +33,7 @@ pub fn patch_seq_ref_markers<'a>(
     }
     let mut ordered = markers.to_vec();
     ordered.sort_by_key(|marker| marker.start);
+    ordered.dedup();
     let mut patched = Vec::with_capacity(data.len());
     let mut copied = 0;
     let mut after = data;
```

Result: passed both. Row needed: one marker given twice with the same batch
position, refused with the span text.

### N6. Find drops a reference given twice with the same batch position

Go returns both. Same gap as N5 in the find table.

```diff
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -44,7 +44,14 @@ pub fn find_seq_ref_markers(
     data: &[u8],
     markers: &[SeqRefMarker],
 ) -> Result<Vec<SeqRefMarker>, SeqRefError> {
-    markers.iter().map(|marker| locate(data, *marker)).collect()
+    let mut located: Vec<SeqRefMarker> = Vec::new();
+    for marker in markers {
+        let found = locate(data, *marker)?;
+        if !located.contains(&found) {
+            located.push(found);
+        }
+    }
+    Ok(located)
 }
 
 /// `reference` with the bounds of its one occurrence in `data`.
```

Result: passed both. Row needed: `[1234567890123456]` with the reference
`[1234567890123456, 0]` twice, located twice.

### N7. Private-use characters in quoted bytes are written as `\u` and four digits

This is Go's form, and not the form `quote.rs` documents (every valid
character past ASCII as it is). The seven characters of the new test do not
include a private-use or an unassigned one.

```diff
--- a/crates/gotoes/src/seq_ref/quote.rs
+++ b/crates/gotoes/src/seq_ref/quote.rs
@@ -42,6 +42,7 @@ fn write_character(formatter: &mut fmt::Formatter<'_>, character: char) -> fmt::
         '\t' => formatter.write_str("\\t"),
         '\u{b}' => formatter.write_str("\\v"),
         '\0'..='\u{1f}' | '\u{7f}' => write!(formatter, "\\x{:02x}", u32::from(character)),
+        '\u{e000}'..='\u{f8ff}' => write!(formatter, "\\u{:04x}", u32::from(character)),
         _ => formatter.write_char(character),
     }
 }
```

Result: passed both. Case needed: U+E000 and an unassigned code point such
as U+0378 in `given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is`.
