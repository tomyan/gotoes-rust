Commit: 0677654a2fe0bcb3533b7d26b0659e21cdaf2c2b
Verdict: fail

# Cold review, slice A6 (sequence reference markers)

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. Go reference: my own clone of
`gotoesdev/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514
(`internal/store/seq_ref_markers.go`, `seq_ref_find.go`, `seq_ref_patch.go`).

One finding. It is a statement, not behaviour: the code and `MAPPING.md` are
right and two comments contradict them.

## Finding

### 1. Two comments say every refusal's text is Go's word for word; one is not

- `crates/gotoes/src/seq_ref/error.rs:1-2`: "Go returns untyped errors; each
  text here is Go's, word for word."
- `crates/gotoes/src/seq_ref/error_tests.rs:1`: "The text of each refusal is
  Go's, word for word."

Neither is true of this commit. The text of `SeqRefError::SpanHoldsOtherBytes`
differs from Go's (`seq_ref_patch.go:50`, the `%q` verb) whenever the span
holds a UTF-8 character past ASCII that Go's `unicode.IsPrint` refuses. The
same commit says so in `crates/gotoes/src/seq_ref/quote.rs:12-16` and in the
`MAPPING.md` row "the errors these return", so the three places disagree.

How I know: I ran Go's `PatchSeqRefMarkers` and the Rust
`patch_seq_ref_markers` on the same 200,000 generated inputs (below). 5,762
refusals differed, every one in this way. Examples, Go first:

    the encoded data holds "͸12" at 0:4, not its marker 6543210987654321
    the encoded data holds "͸12" at 0:4, not its marker 6543210987654321

    the encoded data holds "78901234562﻿" at 9:23, not its marker 1111111111111111
    the encoded data holds "78901234562<U+FEFF>" at 9:23, not its marker 1111111111111111

Seen for U+0085, U+00A0, U+00AD, U+0378 (unassigned), U+2028, U+200B, U+FEFF
and U+E0001.

To close it: make both comments name the exception, as `quote.rs` does. No
code change is needed. The difference itself is recorded as a proposed row and
is not the finding.

## What I checked and found right

**Gate.** `scripts/check full` exits 0 on this commit (151 tests).

**Reference file.** `golden/gen/main.go`, copied into my Go clone under
`internal/` and run, writes a `seq_ref.json` identical byte for byte to the
committed one, and the other four files likewise. `golden/SOURCE` names
9bdd029.

**Find and patch against Go, beyond the reference file.** A Go program in my
clone (removed afterwards; the clone is clean) made 200,000 `FindSeqRefMarkers`
cases and 200,000 `PatchSeqRefMarkers` cases from marker digits (16 digits and
short ones that overlap each other: 12, 121, 123, 1212), number-continuing
bytes, invalid UTF-8, truncated and over-long sequences, an encoded surrogate,
and spans that were located then shifted, widened, shortened, given another
marker, or random, in shuffled order, with 0 to 5 sequences. A Rust program
using only the public items compared results and error texts. 296,645 of the
400,000 were refusals. Apart from the 5,762 of finding 1, none differed. The
generated cases had at most three markers, so Go's unstable sort was not
exercised beyond the size at which it is an insertion sort.

**Order of checks.** `find`: missing, then repeated (overlapping occurrences
counted), then inside a longer token, per marker in the order given, as
`seq_ref_find.go:35-50`. `patch`: span bounds, then the span's digits, then
the batch position, per marker in span order, as `seq_ref_patch.go:27-39,
45-52`. `data.get(copied..start)` and `data.get(start..end)` both `Some` is
the same condition as Go's `Start < copied || End > len(data) || Start > End`
negated.

**Random draw.** `SPAN` is 2^53 - 10^15 = 8,007,199,254,740,992, which needs
53 bits (it is above 2^52), so `OFFSET_BITS` is the right mask. An offset is
kept only when `offset < SPAN`, so the result is in [MIN, MAX] and can be
neither below nor above; a refused offset is thrown away and not reduced, so
there is no modulo bias. 10^15 / 2^53 is 0.111: "about one draw in nine" is
true. Go's `crypto/rand.Int` reads 7 bytes, clears the bits above the 53rd and
draws again when the value is not below the span: the same distribution. A
failure of `getrandom::u64` is returned as `SeqRefError::Draw`, not hidden.

**`SeqRefMarkers::next`.** Source error returned unchanged and first; out of
range refused without another draw; a repeat drawn again; eight draws; the
used set is unchanged by a refusal. As `seq_ref_markers.go:77-93`.

**The `#[expect]`** (`markers.rs:88-91`, `clippy::should_implement_trait`).
The reason holds: Go's method is `Next`, and the method returns a `Result` and
has no end, so it is not `Iterator::next`. It is the only relaxation in the
diff; there is no `allow`.

**Public items.** `lib.rs` re-exports eight names, the eight new lines of
`public-items.txt`, and each has a `MAPPING.md` row. `public-surface.txt` holds
each `pub`, `derive` and `impl` line of the new files. Signatures match the
rows: `random_seq_ref_marker() -> Result<i64, SeqRefError>`,
`SeqRefMarkers::new(source: S) -> Self`, `next(&mut self) -> Result<i64, E>`,
`find_seq_ref_markers(&[u8], &[SeqRefMarker]) -> Result<Vec<SeqRefMarker>, SeqRefError>`,
`patch_seq_ref_markers<'a>(&'a [u8], &[SeqRefMarker], &[i64]) -> Result<Cow<'a, [u8]>, SeqRefError>`,
the four fields of `SeqRefMarker`, the nine variants of `SeqRefError` with the
fields listed. `SeqRefMarkers` is not `Clone` and is `Debug` when `S` is.

**Recorded differences, each checked against its row.**

- `batch_index`, `start`, `end` as `usize`: recorded (row `store.SeqRefMarker`).
  Go's patch refuses a negative `BatchIndex` (`seq_ref_patch.go:31`) and a
  negative `Start` or `End` (`:46`), so the row's statement is true. Go's
  `FindSeqRefMarkers` accepts a negative `BatchIndex` and prints it in its
  refusals; such a marker cannot be written here. The row says they "cannot
  be" negative, which covers it.
- Non-ASCII printable-ness in the quoted text: recorded, accurately (row "the
  errors these return"). Go also writes `\U` and eight digits above U+FFFF,
  which `quote.rs` says and the row does not; the row is not wrong.
- `SeqRefsAsWritten` not ported: recorded, "not yet mapped".
- The draw error keeps its cause as text: recorded (row `RandomSeqRefMarker`).
  `source()` is `None`.
- `patch` returns a `Cow`: recorded (row `PatchSeqRefMarkers`).
- Also recorded and true: no named source type; 64 bits drawn and 53 kept;
  stable order for markers whose spans start at the same offset where Go's
  `sort.Slice` promises none. Two such markers are always refused (the first
  fails, or the second starts before the first's end), so only which refusal
  is returned can differ, and only when Go's sort reorders them.

I found no difference from Go that is not recorded.

## Notes, not findings

- `patch.rs:50`, `data.get(copied..).unwrap_or_default()`: the default cannot
  be taken, because `copied` is the `end` of a span already shown to be inside
  the data. Nothing is hidden.
- `markers.rs:61-63`: "`random_seq_ref_marker` is the one the stores use".
  No store exists in this repository yet; Go's comment says the same of its
  stores. The slices that add the stores will make it true or not.
- The `MAPPING.md` rows do not list the derives of `SeqRefError` (`Debug`,
  `Clone`, `PartialEq`, `Eq`) or of `SeqRefMarker` beyond `Copy` and
  `Default`. They are in `public-surface.txt` and used by
  `tests/public_api.rs`.
