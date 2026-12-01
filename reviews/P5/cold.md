Commit: 1ae714c0ed7d91e6e4506d7efb57060a409a1223
Verdict: pass

# Cold review of slice P5 (schema check), third confirm pass

- Commit reviewed: 1ae714c. The branch head, a9532f6, adds only review
  reports on top of it.
- The previous pass was on 0fa8321.
- Base: 192333c (main).
- Go reference: gotoesdev/gotoes at
  9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

## What I ran

- `scripts/check full` in a scratch worktree at exactly 1ae714c, with
  `CARGO_TARGET_DIR` unset.
  - The gate exited with code 0 ("full gate passed").
  - The test run, timed once the tests were built, took 12.1 s for 520
    tests, within the gate's 30 s.
  - I removed the worktree afterwards.
- The generator at 1ae714c, run as its header says.
  - It ran in a scratch worktree of the Go repository at 9bdd029, with
    Go 1.24.7 and `DATABASE_URL` unset.
  - Its output is byte for byte `golden/postgres_schema_check.json` at
    1ae714c (`cmp`). The file is 7,069,843 bytes and holds 4119 cases, of
    which 61 are accepted.
  - I removed the Go worktree; `/home/user/gotoes` is unchanged.
- I compared the new reference file with the one at 0fa8321, which the
  previous pass regenerated and found identical to that commit's file.
  - The first 3291 cases are identical.
  - `go_version`, `queries`, `expected`, `quotes` and `not_printable` are
    unchanged.
  - Go refuses all 828 new cases.
  - The new cases are spread over all eleven table names, 75 or 76 each.
- Not run: the mutation gate (`scripts/check deep`).

## What 1ae714c changes

Outside `reviews/`, the commit changes only three things:

- the generator;
- the reference file;
- the case count at `golden_tests.rs:5` and `:182`, from 3291 to 4119.

`MAPPING.md` and the library code are unchanged, as the tree diff shows. No
other file names the old count, and there are no conflict markers.

## The generator's new comments

All are in `golden/gen/postgres_schema_check_gen_test.go.txt`.

1. **`genOtherWhitespace` (lines 507-510): true.** The list is `\t \n \v
   \f \r`, which are five ASCII controls, then U+0085 (NEL), U+00A0
   (no-break space), U+2028 (line separator) and U+3000 (ideographic
   space). This is what the comment lists, and none of them is U+0020.
2. **`genWhitespaceVariants` (lines 512-515): true.**
   - For each character, the function makes three kinds of variant:
     - one with the character at the start;
     - one with it at the end, made only when the text is not empty;
     - one with it in place of each space, one space at a time.
   - An empty text has no space, so it gets one variant per character, as
     the comment says.
   - The replacement `text[:i] + ws + text[i+len(" "):]` swaps exactly one
     space, because the byte index from `range` falls on a space.
3. **`genWhitespaceEdits` (lines 535-536): true.** It covers every column's
   type and default, every index definition and every constraint definition
   of `schema.go`. These are the compared texts.
4. **The comment in `genCases` (lines 816-819): true.**
   - It says these cases come after every case above, so those cases keep
     their order. The loop is the last in the function, and the first 3291
     cases are unchanged.
   - It says each edit runs on one table name, taken in turn. The code
     uses `genTables[i%len(genTables)]`.
   - It says the compared text does not depend on the table name. That
     holds: the types, defaults and definitions of `schema.go` contain no
     table name. Only the names of indexes and constraints do, and these
     edits leave names unchanged.
5. **Loop variables in closures.** Go's `go.mod` says `go 1.23.0`, so each
   loop variable captured in a closure is fresh per iteration.

## Earlier findings

The passes on 0fa8321 and f616dd2 had none. The two `MAPPING.md` findings
of the first pass (c6f52bb) stay closed, because `MAPPING.md` is unchanged
since f616dd2.

## Unchanged from the earlier passes

The library code is the code reviewed at c6f52bb, f616dd2 and 0fa8321, so
the earlier findings still hold:

- `check_schema`, `differences_from`, `from_rows`, the expected definition,
  the four query texts and `go_quote` behave as `schema_check.go:19-228`,
  `schema.go:40-72` and `retired_columns.go:18` do.
- Every item is `pub(crate)` and matches its row in `MAPPING.md`.
- The one `expect(dead_code)` has a true reason.
- No query is run and nothing waits.

## Findings that change behaviour, public API or the truth of a statement

None.

## Notes that do not change the verdict

1. The `%q` table was written from Go 1.24.7, while `go.mod` names the
   toolchain go1.23.11. Both use Unicode 15.0.0, but I have not checked the
   table against go1.23.11. The `%q` row of `MAPPING.md` records this.
2. P1's `src/go_quote.rs` differs from Go on 10,615 code points under
   Rust 1.97. That is P1's code, and row 285 of `MAPPING.md` records it.
3. The reference file is now about 7 MB, and `golden_tests.rs` parses it
   several times, once per test. The test run stays well within the
   30 s gate.
