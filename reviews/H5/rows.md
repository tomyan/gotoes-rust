Commit: add638d337b8f4b62017f2047839b5b61e7205ac
Verdict: pass

Second confirm review (founder decision 24) of slice H5's proposed row:
`MAPPING.md` "### Off loopback with an explicit opt-in (slice H5)" at
`add638d` (`git diff 3b3c8bf add638d -- MAPPING.md`). Earlier rounds were at
`e33617b` (three findings) and `3b3c8bf` (one finding). I reviewed commits
only, not the uncommitted changes in the working tree. No code exists; the
gate was not run.

Findings, checked against `add638d`:

- Round 1, finding 1 (the warning claimed to be listening before the
  bind): still fixed. The warning comes after the bind, names the bound
  address and makes no "listening on" claim.
- Round 1, finding 2 (the refusal text for a wrong value was not given
  exactly): still fixed. The code span is only the printed text, and
  `<value>` is defined outside it as Rust's `Debug` form of a string.
- Round 1, finding 3 (B1's row did not name the amendment): still fixed.
  B1's row and C3's write-timeout row name the opt-in and H5's row.
- Round 2, finding 1 (the row said each byte that is not UTF-8 is replaced
  by U+FFFD): fixed. The only change to `MAPPING.md` in this commit is one
  line of H5's row, which now reads "each sequence of bytes that is not
  UTF-8 replaced by one U+FFFD (`to_string_lossy`)". That matches
  `address.rs:58` and what I checked with rustc in round 2 (a truncated
  sequence of two bytes gives one U+FFFD). `Debug` does not escape U+FFFD,
  so replacing the bytes first and then writing the `Debug` form gives one
  definite output.

The rest of the row is unchanged since round 1 and still holds. The form
is one environment variable, with the reason recorded. The word value
`every-caller` says plainly that no caller is checked. The checks run in
the order arguments, variable, address. Refusals exit with status 2 and a
failed bind with status 1. A loopback address writes no warning. The
choices for the lead are recorded in `TIDY.md` "2026-12-18, slice H5":
items 1 (the form), 2 (the empty value) and 3 (a wrong value refuses a
loopback address too).

No finding remains open.
