Commit: 55919d5523aa6194b596fc001594f2499e0460ac
Verdict: fail

# Cold review, slice A6 (sequence reference markers), confirm pass

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. First reviewed at
0677654a2fe0bcb3533b7d26b0659e21cdaf2c2b; this pass covers
`git diff 0677654 55919d5`. Go reference: my own clone of `gotoesdev/gotoes`
at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

The library code, the public surface, `MAPPING.md` and the reference file are
right. One comment added by the fix commit says the opposite of what Go does.

## Finding

### 1. A new test comment says Go writes five unprintable characters as themselves

`crates/gotoes/src/seq_ref/error_tests.rs:131-133`:

    // This is the one text that is not Go's. Go's `%q` writes each of these
    // characters, which its `unicode.IsPrint` calls unprintable, as `\u0085`,
    // `<U+00A0>`, `<U+00AD>`, `<U+2028>`, `<U+200B>`, `<U+FEFF>` and `\U000e0001`.

Between the backticks on line 133 the file holds the characters themselves
(bytes `c2 a0`, `c2 ad`, `e2 80 a8`, `e2 80 8b`, `ef bb bf`; seen with
`cat -A`), not the escapes. Only the first and the last entry are escapes. As
written, the comment says Go writes those five as they are, which is what this
port does and what Go does not: Go writes ` `, `­`, ` `,
`​` and `﻿`.

How I know: Go's output from my differential run, for example

    the encoded data holds "78901234562﻿" at 9:23, not its marker 1111111111111111
    the encoded data holds "2\xff͸7 \xe2\x82" at 19:28, not its marker 6543210987654321
    the encoded data holds " \xf0\x9f" at 13:18, not its marker 1234567890123456

To close it: write the five entries as ASCII text, backslash, `u` and four
digits, as the first entry is. It looks as if the escapes were turned into
characters when the file was written. No code or test change is needed; the
test below the comment is right.

## The first review's finding and notes

- Finding 1 (two comments saying every text is Go's word for word): closed.
  `error.rs:1-7` and `error_tests.rs:1-5` now name the exception, and agree
  with `quote.rs` and the `MAPPING.md` row.
- `patch.rs` `unwrap_or_default()`: gone. The bytes after the last span come
  from `split_at_checked`.
- `markers.rs` "the one the stores use": now "the one Go's stores pass; this
  repository has no store yet". True.
- Derives missing from the `MAPPING.md` rows: now listed for `SeqRefMarker`
  and `SeqRefError`, with the field types, and they match the code and
  `public-surface.txt`.

## What I checked at this commit

**Gate.** `scripts/check full` exits 0.

**Reference file.** `golden/gen/main.go` of this commit, run in my Go clone,
writes a `seq_ref.json` identical byte for byte to the committed one, and the
other four files likewise.

**`patch.rs`, the restructured span check.** `split_at_checked(end)` fails
exactly when `end > data.len()`; on `data[..end]`, `get(copied..start)` and
`get(start..)` are both `Some` exactly when `copied <= start <= end`. That is
Go's `Start < copied || End > len(data) || Start > End` negated
(`seq_ref_patch.go:46`), with one refusal for all three as in Go. The digits
check and then the batch position check follow, in Go's order. `after` is set
by every marker and markers are not empty past the early return, so the tail
copied is `data[last end..]`.

**Differential run against Go, repeated on the new code.** The first run's
400,000 cases again, and 600,000 new ones from another seed (300,000 find,
300,000 patch; 445,159 refusals). No result or error text differs except the
recorded class (5,762 and 8,447 texts, Go's holding `\u` or `\U`). At most
three markers a case, as before.

**`draw_marker`.** It is `marker_from_random_bits` with the failure turned
into `SeqRefError::Draw` holding the source's text, which is what
`random_seq_ref_marker` did inline before; `random_seq_ref_marker` passes
`getrandom::u64`. The mask, the comparison with the span and the redraw are
unchanged, so the draw is still uniform and cannot leave [MIN, MAX]. It is
`pub(super)` and takes no part in the public surface. It is a seam used by
tests, and it is not test-only behaviour: the library's own function goes
through it.

**Public surface.** `lib.rs`, `public-items.txt` and `public-surface.txt` are
unchanged since 0677654. No `allow`; the one `#[expect]` is unchanged and its
reason still holds.

**`MAPPING.md`.** The changed rows are true: the find row's "for a positive
marker and for a negative one" (the new `negative_edges` table, 256 rows); the
error row's `\U` and eight digits, and "`seq_ref/error_tests.rs` holds the
form written here" (the new last test).

**New test comments.** The arithmetic in the comment over
`given_many_draws_when_drawn_then_they_are_spread_over_the_whole_range`
(`markers_tests.rs:411-421`) holds: 6.2e-9 expected equal pairs, about 2e-17
for two; the top offset bit is set in 0.44 of the range and no bit is set or
clear in more than 0.57 of it; 2 x 0.99^10,000 is about 4e-44.

I found no difference from Go that is not recorded.
