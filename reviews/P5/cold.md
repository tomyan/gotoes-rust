Commit: f616dd22c108745228ed1fe5a9dd920184a70764
Verdict: pass

# Cold review of slice P5 (schema check), confirm pass

Commit reviewed f616dd2 (the branch head fad77ad adds only review reports on
top of it). The earlier pass was on c6f52bb; base 192333c (main). Go
reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

## What I ran

- `scripts/check full` in a scratch worktree at exactly f616dd2 with
  `CARGO_TARGET_DIR` unset: exit code 0 ("full gate passed"). The worktree was
  removed afterwards.
- The generator at f616dd2, as its header says, in a scratch worktree of the
  Go repository at 9bdd029 with Go 1.24.7 and `DATABASE_URL` unset. The
  output is byte for byte `golden/postgres_schema_check.json` at f616dd2
  (`cmp`). It holds 2585 cases, 61 of them accepted. The Go worktree was
  removed, and `/home/user/gotoes` is unchanged.
- I compared the reference file at c6f52bb with the one at f616dd2. The
  first 2039 cases are identical. `go_version`, `queries`, `expected`,
  `quotes` and `not_printable` are unchanged. All 546 new cases are refused
  by Go.
- Not run: the mutation gate (`scripts/check deep`).

## What f616dd2 changes

- No library code. In `golden_tests.rs` only the case count changes, at
  line 5 and at line 182 (2039 to 2585). The count of accepted cases stays
  at 61, which matches the regenerated file.
- The generator, `golden/gen/postgres_schema_check_gen_test.go.txt:418-490,
  675-683`, adds `genTextVariants` and `genTextEdits`. These take each type,
  default, index definition and constraint definition of `schema.go`. For
  each, they remove each space one at a time, double each space one at a
  time, and append each of the six suffixes. A default with a cast is also
  given without it. Each case is run under `events` and one other table
  name. The comments say what the code does:
  - `genSuffixes` lists the six kinds its comment names.
  - The new cases come after the old ones and leave them unchanged, as I
    confirmed above.
  - Go's `go.mod` says `go 1.23.0`, so each loop variable captured in a
    closure is a fresh variable per iteration.
- `MAPPING.md`: see the earlier findings below. No other row changed.

## Earlier findings against f616dd2

1. **`schema.sql` was mapped to P1's `create_table_sql` (`MAPPING.md:285`).
   Closed.** The row's Go column now reads "the table definition of
   `createTableSQL` and `columnDDL` (`schema.go`)" and no longer names
   `schema.sql`. `schema.sql` now appears only in P1's row
   (`MAPPING.md:180`, "with the start-up schema check", not yet mapped). It
   is consistent with P5's row for `TestSchemaSQL_...` (owed, needs a
   database). The note on duplication in the row is unchanged and still
   true:
   - the table definition is in both `src/schema.rs` and
     `src/schema_check/expected.rs`;
   - Go's `%q` is in both `src/go_quote.rs` and
     `src/schema_check/go_quote.rs`, and the two differ on 10,615 code
     points under Rust 1.97, as measured in the earlier pass;
   - the choice is left to the founder.
2. **"The crate exports nothing yet" was false. Closed.** The sentence is
   gone from the sections for P1 (line 159), P3 (line 185), P2 (line 200)
   and P5 (line 277). No other occurrence is left in `MAPPING.md`. What
   remains of each introduction is true, that the items are `pub(crate)`.
   The crate exports `ReaderError`, `ReaderErrorCause` and `ReaderStep`
   (`lib.rs:73`), and those are P9's, which its own section says.

## Unchanged from the earlier pass

The library code is the code reviewed at c6f52bb, so the findings recorded
there still hold:

- `check_schema`, `differences_from`, `from_rows`, the expected definition,
  the four query texts and `go_quote` are equal in behaviour to
  `schema_check.go:19-228`, `schema.go:40-72` and `retired_columns.go:18`.
- The only items added are `pub(crate)` ones that match their rows.
- There is one `expect(dead_code)`, and its reason holds.
- No query is run and nothing waits.
- There are no conflict markers at f616dd2, and nothing from another slice
  is in the slice's diff. The edits to the P1, P2 and P3 introductions are
  the removal of the one false sentence asked for by finding 2.

## Findings that change behaviour, public API or the truth of a statement

None.

## Notes that do not change the verdict

1. The `%q` table is written from Go 1.24.7 while `go.mod` names toolchain
   go1.23.11. Both use Unicode 15.0.0, but I could not check against
   go1.23.11. This is recorded in the `%q` row, as a question for the
   founder.
2. P1's `src/go_quote.rs` gives text other than Go's for those 10,615 code
   points. That is P1's, and it is recorded in row 285.
