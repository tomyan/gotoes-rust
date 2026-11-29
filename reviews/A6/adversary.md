Commit: b46fdbc242e00e6d358bd19691766212c3da90ab
Verdict: pass

# Test adversary report, slice A6 (sequence reference markers), fifth round

The previous round, at 9dda01d, failed on T1 and T2. Since then, b46fdbc
adds three patch table rows generated from Go 9bdd029 ("two spans with one
start, the shorter given first", "two markers with one span, the higher
marker given first", and the same with the lower marker given first). It
also updates the counts to 79 rows, 54 of them refused. The library code
under `crates/gotoes/src/seq_ref/` is unchanged from 9dda01d, and so is
`.claude/agents/test-adversary.md`.

Rule applied: the one checked in at b46fdbc. A class (a) or (b) variant
that passes fails the slice. Class (c) variants, and variants whose only
fault is a bound beyond every size the tests use, are listed but do not
fail it. Under the stricter rule I was started with, which fails the slice
on any pass except a bound, the class (c) variants in section 3 would make
the verdict `fail`. The coordinator directed the checked-in rule.

Method: a fresh scratch work tree at b46fdbc, with CARGO_TARGET_DIR unset.
Each attempt was run against
`timeout 200 cargo nextest run -p gotoes --no-fail-fast`. The unchanged
commit passes all 164 tests.

## Summary

- T1 and T2 are now caught, along with every other single-field
  tie-break in the patch sort that I tried.
- No class (a) or (b) variant passes. Verdict: `pass`.
- Class (c) (N2, N3, N4b, R1) and the bounds variants (B1, B2) are
  unchanged from the earlier rounds and still pass. They are listed below.

## 1. The patch sort: every attempt caught

Every variant below edits only this line of `patch_seq_ref_markers`:

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -34,3 +34,3 @@ pub fn patch_seq_ref_markers<'a>(
     let mut ordered = markers.to_vec();
-    ordered.sort_by_key(|marker| marker.start);
+    <replacement in the table>
     let mut patched = Vec::with_capacity(data.len());
```

| Variant | Replacement | Caught by |
| --- | --- | --- |
| T1 | `ordered.sort_by_key(\|marker\| (marker.start, marker.marker));` | `table_tests::given_each_patch_case_when_patched_then_the_result_is_gos` |
| T1, descending | `ordered.sort_by_key(\|marker\| (marker.start, std::cmp::Reverse(marker.marker)));` | same |
| T2 | `ordered.sort_by_key(\|marker\| (marker.start, std::cmp::Reverse(marker.end)));` | same |
| W1 | `ordered.sort_by_key(\|marker\| (marker.start, marker.end));` | same |
| W2 | `ordered.sort_by_key(\|marker\| (marker.start, marker.batch_index));` | same |
| W2, descending | `ordered.sort_by_key(\|marker\| (marker.start, std::cmp::Reverse(marker.batch_index)));` | same |
| Two-field tie-break | `ordered.sort_by_key(\|marker\| (marker.start, marker.end, marker.marker));` | same |
| Ties dropped | `ordered.sort_by_key(\|marker\| marker.start); ordered.dedup_by_key(\|marker\| marker.start);` | same |
| Sorted by start plus end | `ordered.sort_by_key(\|marker\| marker.start + marker.end);` | same |

### Tried, no observable difference (not counted)

- `ordered.sort_unstable_by_key(|marker| marker.start);` passes. As in the
  earlier rounds, I found no input where it differs from the commit or
  from Go's own unstable `sort.Slice`.
- `ordered.sort_by(|a, b| a.start.cmp(&b.start).then(std::cmp::Ordering::Greater));`
  passes. The comparator is not a total order. For the sizes the
  insertion sort handles, it keeps tied markers in the order given, which
  is the commit's behaviour. I found no input where it differs, so it is
  not counted.

## 2. Re-run and caught elsewhere in the slice

| Variant | Caught by |
| --- | --- |
| N5, patch `ordered.dedup()` | patch table |
| N6, find drops a repeated reference | find table |
| N7, private-use characters quoted as `\u` and four digits | `error_tests::given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is` |
| C1 controls U+0080 to U+009F quoted as `\u` and four digits (new) | the same test (U+0085) |
| Find counts at most two occurrences | find table |
| Find searches each marker after the previous one ends | find table, `patch_tests::given_two_markers_in_nested_data...`, `public_api::given_only_public_items_then_markers_are_handed_out_found_and_patched` |
| `next` remembers only the current call's draws | twelve marker tests |
| Patch clamps a batch position to the last sequence (new) | `public_api::given_each_refusal_of_a_patch_then_it_is_a_standard_error_and_can_be_matched` and two other tests |

The diffs for the earlier variants are in the previous rounds' reports.
Here are the two new ones:

```diff
--- a/crates/gotoes/src/seq_ref/quote.rs
+++ b/crates/gotoes/src/seq_ref/quote.rs
@@ -44,2 +44,3 @@
         '\0'..='\u{1f}' | '\u{7f}' => write!(formatter, "\\x{:02x}", u32::from(character)),
+        '\u{80}'..='\u{9f}' => write!(formatter, "\\u{:04x}", u32::from(character)),
         _ => formatter.write_char(character),
```

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -45,3 +45,3 @@
         let assigned = seqs.len();
-        let seq = seqs.get(batch_index).ok_or(SeqRefError::NoSequence {
+        let seq = seqs.get(batch_index.min(assigned.saturating_sub(1)).max(if batch_index > assigned { usize::MAX } else { 0 })).ok_or(SeqRefError::NoSequence {
             batch_index,
```

## 3. Class (c): passed, listed, not failing

Each of these is a deliberate edit to the one line
`draw_marker(getrandom::u64)` in `random_seq_ref_marker`. That line sits
beside a seam the tests do cover, and no test can give it a source of its
own. The diffs are in the third-round report, at 50906eb.

- N2: 32 random bits spread over 53. A test that refuses it would check
  that the low bits of the offset are not a function of the high bits;
  N3 passes any such test.
- N3: a deterministic generator mixed from a counter. No test inside one
  process can refuse it.
- N4b: the OS source's error text replaced. No test can refuse it,
  because that source cannot be made to fail.
- R1: `bits % SPAN` written in this line. The bias is about 1 in 2,300,
  too small to detect. In `marker_from_random_bits` the same mistake is
  caught.

The only check for all four is in review: the body of
`random_seq_ref_marker` must be exactly `draw_marker(getrandom::u64)`.

## 4. Bounds exception: passed, listed, not failing

- B1: `SeqRefMarkers` remembers only the last 512 markers. The tests check
  repeats at distances of 1, 2, 151 and 301.
- B2: the draw stops rejecting after 64 offsets past the range. The tests
  use 0, 1, 3 and 50 rejected offsets in a row.

The diffs are in the third-round report, at 50906eb.
