Commit: 50906ebd56688465b88b0b5df4cf04f89d5b113d
Verdict: fail

# Test adversary report, slice A6 (sequence reference markers), third round

Base 2ed3b47a21cab610e507755edffe78f52e595578. Go reference: the merged
`main` at efa22193a5ac21acb52460d06e5052716fcdb812,
`internal/store/seq_ref_{markers,find,patch}.go`. I made each attempt in a
scratch work tree at the reviewed commit and ran it against
`timeout 200 cargo nextest run -p gotoes --no-fail-fast`. The two that
passed and are counted (W1, W2) also pass `scripts/check full`. The
unchanged commit passes all 164 tests.

## Summary and how the verdict was reached

- Two class (b) wrong implementations pass (W1, W2). Both are in
  `patch_seq_ref_markers`: they add a second sort key. Go's results confirm
  that each one changes which refusal is returned when two markers have
  the same `start`. A class (b) pass fails the slice under either form of
  the rule: the one in my agent definition (any pass fails, except a
  bound) and the one in `.claude/agents/test-adversary.md` at the
  reviewed commit (class (c) does not fail).
- Four class (c) variants pass. All are deliberate edits to the one line
  in `random_seq_ref_marker` that connects the OS random source (N2, N3,
  N4b, R1). No test inside the process can refuse N3 or N4b.
- Two variants pass under the bounds exception (B1, B2).
- Of the earlier rounds' passing variants, N5, N6 and N7 are now caught.
  N1 and D2 are now caught at their earlier sizes. Bigger bounds still
  pass (B1, B2).

A note on the rule: my agent definition fails the slice on any pass except
a bound. The definition checked in at the reviewed commit (founder
decision, 2026-11-29) does not fail it on class (c). Because W1 and W2 are
class (b), the verdict is `fail` under both. If W1 and W2 were fixed, the
verdict would depend on which rule applies.

## 1. Passed and counted: class (b)

### W1. Patch sorts the markers by start, then by end

Go sorts by `Start` only (`sort.Slice`). For two markers this sort is an
insertion sort, so markers with the same start stay in the order given.
This variant puts the shorter span first.

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -32,7 +32,7 @@ pub fn patch_seq_ref_markers<'a>(
         return Ok(Cow::Borrowed(data));
     }
     let mut ordered = markers.to_vec();
-    ordered.sort_by_key(|marker| marker.start);
+    ordered.sort_by_key(|marker| (marker.start, marker.end));
     let mut patched = Vec::with_capacity(data.len());
     let mut copied = 0;
     let mut after = data;
```

Result: no test caught it (`cargo nextest run` and `scripts/check full`
both pass). Input: data `[1234567890123456]`, markers
`(1234567890123456, 0, 1, 17)` then `(1234567890123456, 1, 1, 5)`, seqs
`[10, 11]`.

- Go and the commit: `reference to batch position 1: its marker's span 1:5 is not in the encoded data`
- W1: `reference to batch position 1: the encoded data holds "1234" at 1:5, not its marker 1234567890123456`

Class (b): adding a tie-break to a sort key is an ordinary thing to do and
needs no intent. It changes only which refusal a caller defect gets: two
markers with the same start, which `find_seq_ref_markers` never returns.

Test needed: a row in the patch table of `golden/gen/main.go`, "two spans
with one start, the longer given first": the input above, with Go's
refusal.

### W2. Patch sorts the markers by start, then by batch position

```diff
--- a/crates/gotoes/src/seq_ref/patch.rs
+++ b/crates/gotoes/src/seq_ref/patch.rs
@@ -32,7 +32,7 @@ pub fn patch_seq_ref_markers<'a>(
         return Ok(Cow::Borrowed(data));
     }
     let mut ordered = markers.to_vec();
-    ordered.sort_by_key(|marker| marker.start);
+    ordered.sort_by_key(|marker| (marker.start, marker.batch_index));
     let mut patched = Vec::with_capacity(data.len());
     let mut copied = 0;
     let mut after = data;
```

Result: no test caught it (`cargo nextest run` and `scripts/check full`
both pass). The table's rows "one marker given twice" and "one located
marker given twice" give the lower batch position first, so the order
does not change for them. Input: data `[1234567890123456]`, markers
`(1234567890123456, 1, 1, 17)` then `(1234567890123456, 0, 1, 17)`, seqs
`[10, 11]`.

- Go and the commit: `reference to batch position 0: its marker's span 1:17 is not in the encoded data`
- W2: `reference to batch position 1: its marker's span 1:17 is not in the encoded data`

Class (b), for the same reason as W1.

Test needed: a row in the patch table, "one marker given twice, the higher
batch position first": the input above, with Go's refusal naming
position 0.

The Go results for both inputs come from a scratch copy of
`seq_ref_find.go` and `seq_ref_patch.go` with a small test added. The
commit's results come from a scratch integration test that uses the public
API. Neither file is kept.

## 2. Passed: class (c), deliberate edits to `random_seq_ref_marker`

`random_seq_ref_marker` is `draw_marker(getrandom::u64)`. Tests cannot
supply the OS random source or make it fail, so whatever stands in that
one line is checked only by statistics on its output. Each variant below
needs a deliberate edit there, beside a seam (`draw_marker`) that the tests
do cover.

### N2. 32 random bits spread over all 53 (earlier round, re-run)

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -36,7 +36,12 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    draw_marker(getrandom::u64)
+    draw_marker(|| {
+        getrandom::u32().map(|bits| {
+            let bits = u64::from(bits);
+            (bits << 21) | (bits >> 11)
+        })
+    })
 }
```

Result: no test caught it. A test that refuses it: check that the low 21
bits of the offset are not a function of the high bits. N3 passes any such
test.

### N3. A deterministic generator (earlier round, re-run)

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -36,7 +36,16 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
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
```

Result: no test caught it. No test inside one process can refuse it. The
only check is in review: the body must be `draw_marker(getrandom::u64)`.

### N4b. The source's error text is replaced (earlier round, re-run)

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -37,6 +37,7 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
     draw_marker(getrandom::u64)
+        .map_err(|_| SeqRefError::Draw("the random source failed".to_owned()))
 }
```

Result: no test caught it. No test inside the process can refuse it, as
for N3.

### R1. Modulo reduction in place of rejection (new)

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -36,7 +36,7 @@ pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;
 pub fn random_seq_ref_marker() -> Result<i64, SeqRefError> {
-    draw_marker(getrandom::u64)
+    draw_marker(|| getrandom::u64().map(|bits| bits % SPAN))
 }
```

Result: no test caught it. The bias is about 1 part in 2,300, too small
for any sampling test to detect. If the same modulo is written in
`marker_from_random_bits`, which a careless author would edit first, the
draw-count tests catch it. Putting it here, beside a seam that is tested,
is class (c).

## 3. Passed under the bounds exception (not counted)

### B1. `SeqRefMarkers` remembers only the last 512 markers

The tests check for repeats at distances of 1, 2, 151 and 301 markers
(`given_the_first_marker_again_after_three_hundred_others...`), a range of
sizes. Any bound above 301 passes.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -1,6 +1,6 @@
-use std::collections::HashSet;
+use std::collections::VecDeque;
@@ -75,14 +75,14 @@
-    used: HashSet<i64>,
+    used: VecDeque<i64>,
@@
-        let used = HashSet::new();
+        let used = VecDeque::new();
@@ -106,7 +106,11 @@
-            if self.used.insert(marker) {
+            if !self.used.contains(&marker) {
+                if self.used.len() == 512 {
+                    self.used.pop_front();
+                }
+                self.used.push_back(marker);
                 return Ok(marker);
```

Result: no test caught it.

### B2. The draw stops rejecting after 64 offsets past the range

The tests use 0, 1, 3 and 50 rejected offsets in a row. Sixty-four in a
row happen with probability about 0.11^64 per marker.

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -56,11 +56,16 @@ pub(super) fn draw_marker<C: fmt::Display>(
 ) -> Result<i64, E> {
+    let mut rejected = 0;
     loop {
         let offset = random_bits()? & OFFSET_BITS;
         if offset < SPAN {
             return Ok(MIN_SEQ_REF_MARKER + offset.cast_signed());
         }
+        rejected += 1;
+        if rejected > 63 {
+            return Ok(MIN_SEQ_REF_MARKER + (offset % SPAN).cast_signed());
+        }
     }
```

Result: no test caught it.

## 4. Tried and caught

| Variant | Caught by |
| --- | --- |
| N5 (earlier), patch drops a marker given twice (`ordered.dedup()`) | `table_tests::given_each_patch_case_when_patched_then_the_result_is_gos` ("one located marker given twice") |
| N6 (earlier), find drops a repeated reference | `table_tests::given_each_find_case_when_found_then_the_result_is_gos` ("one reference given twice") |
| N7 (earlier), private-use characters quoted as `\u` and four digits | `error_tests::given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is` |
| Find counts at most two occurrences (`occurrences.take(1).count()` for the others) | find table ("repeated three times", "overlapping itself twice") |
| Find searches each marker after the previous marker's end (assumes data order) | find table, `patch_tests::given_two_markers_in_nested_data...`, `public_api::given_only_public_items_then_markers_are_handed_out_found_and_patched` |
| `SeqRefMarkers::next` remembers only the draws of the current call | twelve marker tests, including both public API marker tests |

```diff
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -67,3 +67,3 @@
-    let others = occurrences.count();
+    let others = occurrences.take(1).count();
```

```diff
--- a/crates/gotoes/src/seq_ref/find.rs
+++ b/crates/gotoes/src/seq_ref/find.rs
@@ -46,3 +46,12 @@
-    markers.iter().map(|marker| locate(data, *marker)).collect()
+    let mut from = 0;
+    let mut out = Vec::new();
+    for marker in markers {
+        let mut found = locate(&data[from..], *marker)?;
+        found.start += from;
+        found.end += from;
+        from = found.end;
+        out.push(found);
+    }
+    Ok(out)
```

```diff
--- a/crates/gotoes/src/seq_ref/markers.rs
+++ b/crates/gotoes/src/seq_ref/markers.rs
@@ -103,3 +103,5 @@
     pub fn next(&mut self) -> Result<i64, E> {
+        self.used.clear();
+        let mut last = None;
         for _ in 0..MAX_SEQ_REF_MARKER_DRAWS {
@@ -108,3 +110,4 @@
-            if self.used.insert(marker) {
+            if last != Some(marker) {
+                self.used.insert(marker);
                 return Ok(marker);
             }
+            last = Some(marker);
```

I also read the find table (82 rows), the patch table (74 rows), the three
256-byte tables and the marker tests against these possible mistakes:
- byte-boundary and ordering mistakes in find: refusals checked kind by
  kind across markers, results returned sorted, a lossy UTF-8 search, a
  zero-padded or unsigned format of the marker;
- off-by-one mistakes in the patch span checks: an end equal to the
  length, adjacent spans, an overlap of one byte;
- sorting by `end`;
- each end of the marker range, and draw counts of 7 and 9;
- upper-case hexadecimal in the quoting.

Each of these is refused by a row I can name. I did not run them all.

### Tried, no observable difference

- `sort_unstable_by_key` in patch: passes the suite. For 2, 12, 13, 20,
  21 and 50 markers with the same span it names the same position as the
  commit and as Go (position 1). I found no input where it is wrong, so it
  is not counted. Go itself uses the unstable `sort.Slice`.

## 5. Tests needed

1. Patch table row: two spans with the same start, the longer given
   first (refuses W1).
2. Patch table row: one marker given twice with the same span, the higher
   batch position first (refuses W2).

Both rows need Go's output, from `golden/gen/main.go`. A row with both
features would refuse both variants together: same start, the longer
span given first with the higher batch position. Separate rows say more.
