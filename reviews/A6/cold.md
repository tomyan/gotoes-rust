Commit: a0bb7cf77a3920506cb37ab5f0da069993064575
Verdict: pass

# Cold review, slice A6 (sequence reference markers), second confirm pass

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. Reviewed before at
0677654a2fe0bcb3533b7d26b0659e21cdaf2c2b and
55919d5523aa6194b596fc001594f2499e0460ac; this pass covers
`git diff 55919d5 a0bb7cf`. Go reference: my own clone of `gotoesdev/gotoes`
at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

No open finding.

## Earlier findings

- Round 1, two comments saying every refusal's text is Go's word for word:
  closed at 55919d5, still closed.
- Round 2, `crates/gotoes/src/seq_ref/error_tests.rs:131-133` naming Go's
  escapes as the characters themselves: closed. The comment now reads
  `\u0085`, ` `, `­`, ` `, `​`, `﻿`, `͸`,
  `` and `\U000e0001`, each as ASCII text. A search for any byte above
  0x7F (`grep -nP '[^\x00-\x7F]'`) finds none in
  `crates/gotoes/src/seq_ref.rs`, `crates/gotoes/src/seq_ref/` or
  `crates/gotoes/tests/public_api.rs`. The forms are Go's: ` `,
  ` `, `﻿`, `͸`, `\u0085` and `­` appeared in Go's output
  in my differential runs, and U+E000 (private use) and U+0378 (not assigned)
  are in no category `unicode.IsPrint` accepts.

## What I checked at this commit

**No library code changed.** Outside `reviews/`, the diff from 55919d5
touches only `error_tests.rs`, `markers_tests.rs`, `table_tests.rs`,
`golden/gen/main.go` and `golden/seq_ref.json`. `MAPPING.md`, `lib.rs`,
`public-items.txt`, `public-surface.txt` and every non-test file under
`crates/gotoes/src/` are as they were, so the review of the library at
55919d5 stands: the order of checks in find and patch is Go's, the draw is
uniform and in range, the one `#[expect]` reason holds, the public items match
the `MAPPING.md` rows, and every difference from Go is a recorded row. The
differential runs against Go (1,000,000 cases, no difference outside the
recorded class of quoted unprintable characters) were on this library code.

**Gate.** `scripts/check full` exits 0.

**Reference file.** `golden/gen/main.go` of this commit, run in my Go clone,
writes a `seq_ref.json` identical byte for byte to the committed one, and the
other four files likewise. The four new rows give a reference, or a located
marker, twice. For the two patch rows the two markers have the same span, so
the result depends on the order of equal starts; with two or three markers
Go's `sort.Slice` is an insertion sort and keeps the order given, which is the
order the `MAPPING.md` row records for the port.

**New tests and comments.** `error_tests.rs`: two more characters, U+0378 and
U+E000, with byte lengths 2 and 3, which are right. `markers_tests.rs`: a
marker handed out 300 draws earlier is drawn again (304 calls: 301, two passed
over, one used), and fifty offsets past the range in a row are each thrown
away, which is Go's `crypto/rand.Int` having no bound on its draws. The table
test's counts (82 find cases, 74 patch cases, 49 refused) are those of the
regenerated file; the gate would fail otherwise. Nothing in them is untrue of
Go or of `MAPPING.md`.

## Not checked by this review

Go's `sort.Slice` with more than twelve markers whose spans start at the same
offset. Every such input is refused by both; which marker the refusal names
can differ. The `MAPPING.md` row `store.PatchSeqRefMarkers` records it as
proposed.
