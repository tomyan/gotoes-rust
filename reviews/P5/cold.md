Commit: d454e15fab4cfa2f3ed82f76cae673250d721696
Verdict: pass

# Cold review of slice P5 (schema check), fourth confirm pass

- Commit reviewed: d454e15. The branch head, 14d05b1, adds only review
  reports on top of it.
- Previous pass: 1ae714c.
- Base: 192333c (main).
- Go reference: gotoesdev/gotoes at
  9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

## What I ran

- `scripts/check full` in a scratch worktree at exactly d454e15, with
  `CARGO_TARGET_DIR` unset.
  - Exit code 0 ("full gate passed").
  - The test run, once built, took 12.5 s for 520 tests. The gate allows
    30 s.
  - I removed the worktree afterwards.
- The generator at d454e15, run as its header says, in a scratch worktree
  of the Go repository at 9bdd029, with Go 1.24.7 and `DATABASE_URL` unset.
  - Its output is byte for byte `golden/postgres_schema_check.json` at
    d454e15 (`cmp`). The file is 8,449,257 bytes (8.06 MiB) and holds 4910
    cases, of which 94 are accepted.
  - I removed the Go worktree. `/home/user/gotoes` is unchanged.
- I compared the new reference file with the one at 1ae714c. The previous
  pass regenerated that one and found it identical to the committed file.
  - The first 4119 cases are identical.
  - `go_version`, `queries`, `expected`, `quotes` and `not_printable` are
    unchanged.
  - 791 cases are new. They are spread over all eleven table names.
- Not run: the mutation gate (`scripts/check deep`).

## The count of accepted cases

The count of accepted cases at `golden_tests.rs:184` is 94, and it is
right. 61 cases were accepted before. The other 33 are the new cases
"the retired column named ...". Each adds a column under one of the 33
variants of the retired name. That is 16 characters at the start, 16 at
the end, and `public.` in front.

A column under a name other than `erasure_on_newer_aggregate_event` is
neither retired nor defined. Go's `retiredColumnsPresent`
(`schema_check.go:209-217`) looks up the exact name. Go does not compare
columns the definition does not name; `checkSchema`'s doc comment
(`schema_check.go:16-18`) says such a column is not a difference.

All other 758 new cases are refused. The 791 new cases are made up as
follows:

| Group | Cases |
|---|---|
| Twelve columns, 33 variants of the name each | 396 |
| The identity of seq (no `public.`) | 32 |
| The retired column | 33 |
| Eight indexes, 33 each | 264 |
| Two constraints, 33 each | 66 |
| Total | 791 |

The count at `golden_tests.rs:5` and `:182` is 4910. No other file names
the old counts, and there are no conflict markers.

## What d454e15 changes

Outside `reviews/`, d454e15 changes three things:
- the generator;
- the reference file;
- the two counts in `golden_tests.rs`.

`MAPPING.md` and the library code are unchanged, as the tree diff shows.

## The generator's new comments

All are in `golden/gen/postgres_schema_check_gen_test.go.txt`.

1. **`genNameCharacters` (lines 573-575): true.** The list holds 16
   entries:
   - ten kinds of white space: the space, five ASCII controls, NEL, the
     no-break space, the line separator and the ideographic space;
   - three quoting characters: `"`, `'` and the backtick;
   - a semicolon, a full stop and the letter `x`.

   They are applied to looked-up names and to the identity of seq, as the
   comment says.
2. **`genNameVariants` (lines 580-581): true.** Each character is put at
   the start and at the end. `public.` is put in front only when
   `prefixed` is set.
3. **`genNameEdits` (lines 595-598): true.**
   - It changes a wanted column's name, or the retired column's name, or a
     derived index or constraint name, or the identity value of seq.
   - It leaves the rest of the catalogue as `genMatching` makes it.
   - It adds the retired column under the changed name.
   - Only seq has a non-empty identity in `schema.go`.
4. **The comment repeated before the index and constraint loops: true.**
   It says the name depends on the table, so the variant is made when the
   edit is applied, and the labels do not depend on the table.
   - `genNameVariants("", true)[k].label` depends only on the character,
     so it equals the label at position `k` for any name.
   - The order is the same for any name, so `[k].text` at apply time is
     the matching variant.
5. **The comment in `genCases` (lines 902-904): true.**
   - The new loop is the last one, and the earlier cases are unchanged.
   - Each edit runs on `genTables[i%len(genTables)]`.
   - Go's `go.mod` says `go 1.23.0`, so each loop variable captured in a
     closure is a fresh variable per iteration.

## Earlier findings

The confirm passes on 1ae714c, 0fa8321 and f616dd2 had none. The two
`MAPPING.md` findings of the first pass (c6f52bb) stay closed:
`MAPPING.md` is unchanged since f616dd2.

## Unchanged from the earlier passes

The library code is the code reviewed at c6f52bb and since. Its earlier
findings still hold:
- `check_schema`, `differences_from`, `from_rows`, the expected
  definition, the four query texts and `go_quote` behave as
  `schema_check.go:19-228`, `schema.go:40-72` and `retired_columns.go:18`
  do.
- Every item is `pub(crate)` and matches its row.
- The one `expect(dead_code)` has a true reason.
- No query is run and nothing waits.

## Findings that change behaviour, public API or the truth of a statement

None.

## Notes that do not change the verdict

1. The `%q` table is written from Go 1.24.7, while `go.mod` names toolchain
   go1.23.11. Both use Unicode 15.0.0, but I have not checked the table
   against 1.23.11. The `%q` row of `MAPPING.md` records this.
2. P1's `src/go_quote.rs` differs from Go on 10,615 code points under
   Rust 1.97. That is P1's, and row 285 records it.
3. The reference file is now about 8 MiB, and `golden_tests.rs` parses it
   once per test. The test run, at 12.5 s, is still within the 30 s gate.
