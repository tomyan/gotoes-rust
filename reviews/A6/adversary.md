Commit: 9dda01d0c5994a2f4735014d209ee061ff1b50e3
Verdict: fail

# Test adversary report, slice A6 (sequence reference markers), fourth round

Previous round: 50906eb, which failed on W1 and W2. Since then, 9dda01d
adds two patch table rows and updates the two counts in `table_tests.rs`.
The library code is unchanged. The rule applied is the one in
`.claude/agents/test-adversary.md` at 9dda01d (identical to the one at
50906eb): class (a) or (b) fails the slice; class (c) and bound-only
variants are listed but do not fail it.

I made each attempt in a fresh scratch work tree at 9dda01d and ran it
against `timeout 200 cargo nextest run -p gotoes --no-fail-fast`, with
CARGO_TARGET_DIR unset. The two variants counted below (T1, T2) also pass
`scripts/check full`. The unchanged commit passes all 164 tests. I took
Go's answers from a scratch copy of `internal/store/seq_ref_find.go` and
`seq_ref_patch.go` from the local Go checkout, which is at efa2219, with a
small test added. The new rows were generated from Go 9bdd029. I did not
check whether the patch code differs between the two commits.

## Summary

- W1 and W2 are now caught.
- Two more tie-break keys on the same sort still pass (T1, T2). They
  belong to the same family as W1 and W2 and get the same class, (b). The
  new rows cover the tie-breaks by `end` ascending and by `batch_index`.
  They do not cover a tie-break by `marker`, or by `end` descending.
  Verdict: `fail`.
- Class (c) and the bounds exception: nothing changed since the last
  round. The four `random_seq_ref_marker` edits (N2, N3, N4b, R1) and the
  two bounds (B1, B2) still pass.

## 1. Passed and counted: class (b)

The rest of the code relies on the sort in `patch_seq_ref_markers` to keep
markers with the same `start` in the order given, which Go's `sort.Slice`
also does at these sizes. Any extra sort key changes which refusal is
returned when two markers share a start. A table row refuses a key only
when, in that row, the markers given first sort later on that key.

### T1. Tie-break by marker

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -34,3 +34,3 @@ pub fn patch_seq_ref_markers<'a>(
     let mut ordered = markers.to_vec();
-    ordered.sort_by_key(|marker| marker.start);
+    ordered.sort_by_key(|marker| (marker.start, marker.marker));
     let mut patched = Vec::with_capacity(data.len());
```

Result: no test caught it (nextest and `scripts/check full` both pass).
In every table row where two markers share a start, they hold the same
marker. Input: data `[1234567890123456]`, markers
`(6543210987654321, 0, 1, 17)` then `(1234567890123456, 1, 1, 17)`, seqs
`[10, 11]`.

- Go and the commit: `reference to batch position 0: the encoded data holds "1234567890123456" at 1:17, not its marker 6543210987654321`
- T1: `reference to batch position 0: its marker's span 1:17 is not in the encoded data`

Class (b): it is the same kind of tie-break as W1 and W2, and it changes
the refusal only for a caller defect.

### T2. Tie-break by end, the longer span first

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -34,3 +34,3 @@ pub fn patch_seq_ref_markers<'a>(
     let mut ordered = markers.to_vec();
-    ordered.sort_by_key(|marker| marker.start);
+    ordered.sort_by_key(|marker| (marker.start, std::cmp::Reverse(marker.end)));
     let mut patched = Vec::with_capacity(data.len());
```

Result: no test caught it (nextest and `scripts/check full` both pass).
The new row "two spans with one start, the longer given first" already
has the order this key produces. Input: data `[1234567890123456]`, markers
`(1234567890123456, 0, 1, 5)` then `(1234567890123456, 1, 1, 17)`, seqs
`[10, 11]`.

- Go and the commit: `reference to batch position 0: the encoded data holds "1234" at 1:5, not its marker 1234567890123456`
- T2: `reference to batch position 0: its marker's span 1:5 is not in the encoded data`

Class (b): putting the outer span first is a plausible tie-break, and it
changes the refusal only for a caller defect.

### Tests needed

Three rows in the patch table of `golden/gen/main.go`, each on data
`[1234567890123456]` with seqs `[10, 11]`:

1. "two spans with one start, the shorter given first":
   `(A, 0, 1, 5)`, `(A, 1, 1, 17)` (refuses T2).
2. "two markers with one span, the higher marker given first":
   `(B, 0, 1, 17)`, `(A, 1, 1, 17)` (refuses T1).
3. "two markers with one span, the lower marker given first":
   `(A, 0, 1, 17)`, `(B, 1, 1, 17)` (refuses the descending form of T1).

Here A is 1234567890123456 and B is 6543210987654321. The existing rows
already cover `end` ascending (W1), `batch_index` ascending (W2) and
`batch_index` descending ("one marker given twice"). With the three new
rows, every single-field tie-break in either direction is refused.

## 2. Re-run and caught

| Variant | Caught by |
| --- | --- |
| W1, `(start, end)` | `table_tests::given_each_patch_case_when_patched_then_the_result_is_gos` ("two spans with one start, the longer given first") |
| W2, `(start, batch_index)` | same test ("one located marker given twice, the higher position first") |
| `(start, Reverse(batch_index))` | same test ("one marker given twice") |
| `(start, end, batch_index)` | same test |
| N5, N6, N7, find counting at most two occurrences, find searching after the previous marker, `next` remembering only the current call's draws | as in the previous round. Each still fails one or more tests |

`sort_unstable_by_key` still passes. As in the last round, I found no
input on which its result differs from the commit's or Go's, so it is not
counted.

## 3. Class (c), listed, not failing

The library code is unchanged, so these are the variants and diffs of the
previous round. Each is a deliberate edit to the one line
`draw_marker(getrandom::u64)` in `random_seq_ref_marker`, which no test can
reach with a source it controls. All four still pass:

- N2: 32 random bits spread over 53. A test that refuses it would check
  that the low bits of the offset are not a function of the high bits.
- N3: a deterministic generator mixed from a counter. No test inside one
  process can refuse it.
- N4b: the source's error text is replaced. No test can refuse it,
  because the OS source cannot be made to fail.
- R1: `bits % SPAN` written in this line. The bias is about 1 in 2,300,
  too small to detect. The same mistake in `marker_from_random_bits` is
  caught.

The only check for all four is in review: the body of
`random_seq_ref_marker` must be exactly `draw_marker(getrandom::u64)`.

## 4. Bounds exception, listed, not failing

- B1: `SeqRefMarkers` remembers only the last 512 markers. The tests check
  repeat distances of 1, 2, 151 and 301.
- B2: the draw stops rejecting after 64 out-of-range offsets. The tests
  use 0, 1, 3 and 50.

Both still pass. The diffs are those of the previous round.
