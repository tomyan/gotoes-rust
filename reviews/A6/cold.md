Commit: 50906ebd56688465b88b0b5df4cf04f89d5b113d
Verdict: pass

# Cold review, slice A6 (sequence reference markers), at 50906eb after the rebase

Base 2ed3b47 (main). Go reference gotoesdev/gotoes at 9bdd029 (golden/SOURCE).
I judged the code at 50906eb on its own and did not rely on the earlier pass at a0bb7cf.

## Gate

`scripts/check full` at 50906eb exited 0. It ran format, structure, lints,
164 tests, doc tests, docs and dependencies, and printed "full gate passed".

## Golden reproduced

I checked out Go at 9bdd029 in a scratch worktree and ran
`golden/gen/main.go` from this commit against it. All five output files,
`seq_ref.json` among them, are byte-identical to `golden/` at 50906eb. The
three Go files (`internal/store/seq_ref_markers.go`, `seq_ref_find.go`,
`seq_ref_patch.go`) are also unchanged between 9bdd029 and the current Go
HEAD efa2219.

## Checked against Go, with no difference found

- `markers.rs:306,311` and `seq_ref_markers.go:34-35`: the constants match.
- `markers.rs:351-360` and Go's `crypto/rand.Int(span)`: span - 1 has a bit
  length of 53, so Go masks the drawn bytes to 53 bits and rejects any
  value >= span. Rust does the same with the low 53 bits of a u64. Both
  give a uniform draw, and "one draw in nine is thrown away" is correct
  (10^15 / 2^53, about 0.111).
- `markers.rs:398-409` and `seq_ref_markers.go:77-93`: the order matches
  (source error, then the range check, then the repeat check). The bound is
  8 draws in all, the same as Go, and the texts match.
- `find.rs:235-271` and `seq_ref_find.go:126-145`: the checks run in the
  same order (missing, repeated with an overlapping count, then longer
  token). `continues_number` is the same set of bytes. A negative marker
  is handled the same way. Every case and all 256 edge bytes are checked
  against the golden file in `table_tests.rs`.
- `patch.rs:436-504` and `seq_ref_patch.go:190-225`: `split_at_checked(end)`
  together with `get(copied..start)` and `get(start..)` refuses exactly
  `Start < copied || End > len || Start > End`. After that come the digit
  check and then the batch-position check, in Go's order. The texts match.
- `quote.rs` and Go's `%q` on `[]byte` (`strconv.Quote`): ASCII escapes,
  `\x7f` and invalid bytes written as `\x..` all match, and every
  single-byte value is checked against Go. The one difference, for
  non-ASCII characters that `unicode.IsPrint` refuses, is stated in
  `error.rs:1-7`, `quote.rs:11-15` and the MAPPING row.
- All 16 Go tests in `seq_ref_*_test.go` have a Rust form that names them.

## Public surface

The `lib.rs` exports and the public signatures match the A6 rows of
`MAPPING.md`. Those rows have the status "proposed", as every row of area A
does. `SeqRefMarkers` is not `Clone` and derives `Debug` only through
`S: Debug`, as the row says. `public-items.txt` lists exactly the eight new
names.

## Findings

None that changes behaviour, public API or the truth of a statement.

## Observations (not findings)

1. `patch.rs:445` uses a stable sort, so markers whose spans start at the
   same offset are checked in the order given. Go's `sort.Slice`
   (`seq_ref_patch.go:195`) leaves that order open, so the port does settle
   a point Go leaves open. The behaviour is recorded in the proposed
   `PatchSeqRefMarkers` row for the founder to approve, which is the
   required route. It is listed here so that the approval is not missed.
2. `markers.rs:354-359`: the rejection loop has no bound on draws. Go's
   `crypto/rand.Int` has none either, and the comment says so. It is a
   retry on random bits, not a wait.
3. `SeqRefError::Draw` carries the text of the `getrandom` error, which is
   not the text of Go's `crypto/rand` error. The row says "with the
   source's text". Go's module pins toolchain go1.23.11, where
   `crypto/rand` returns its errors. From Go 1.24, `crypto/rand` stops the
   program instead, so there the Go error path cannot be reached.
4. This is a factory matter, not the slice's: `public-surface.txt` records
   only the first line of the multi-line `pub use seq_ref::{` in `lib.rs`.
   It also records the private `impl fmt::Display for GoQuoted<'_>` and
   `impl SeqRefError {`, which has only private methods. No public item is
   missing, because `seq_ref.rs`'s `pub use` lines name all of them. Even
   so, the script does not record a braced `use` that spans more than one
   line in full.
