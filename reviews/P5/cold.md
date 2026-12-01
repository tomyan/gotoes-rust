Commit: 0fa8321a820dbc18782389eb2e0be981d8dcf0e8
Verdict: pass

# Cold review of slice P5 (schema check), second confirm pass

I reviewed commit 0fa8321. The branch head, 00bffdb, adds only review
reports on top of it. The previous pass was on f616dd2. The base is
192333c (main). Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

## What I ran

- `scripts/check full` in a scratch worktree at exactly 0fa8321, with
  `CARGO_TARGET_DIR` unset: exit code 0 ("full gate passed"). I removed the
  worktree afterwards.
- The generator at 0fa8321, run as its header says, in a scratch worktree
  of the Go repository at 9bdd029 with Go 1.24.7 and `DATABASE_URL` unset.
  - Its output is byte for byte `golden/postgres_schema_check.json` at
    0fa8321 (`cmp`).
  - The file holds 3291 cases, of which 61 are accepted.
  - I removed the Go worktree. `/home/user/gotoes` is unchanged.
- I compared this file with the one at f616dd2, which the previous pass
  regenerated and found identical to that commit's file.
  - The first 2585 cases are identical.
  - Every other entry is unchanged: `go_version`, `queries`, `expected`,
    `quotes` and `not_printable`.
  - Go refuses all 706 new cases.
- Not run: the mutation gate (`scripts/check deep`).

## What 0fa8321 changes

Outside `reviews/`, 0fa8321 changes three files:
- the generator;
- the reference file;
- the case count at `golden_tests.rs:5` and `:182`, from 2585 to 3291.

The tree diff confirms that `MAPPING.md` and the library code are unchanged.
No other file still names the old count.

## The generator's new comments

File: `golden/gen/postgres_schema_check_gen_test.go.txt`.

1. **`genSpaceInsertions` (lines 450-453): true.** The comment says it
   inserts one space between two characters that have none between them, at
   each such place in turn. The loop runs `i` from 1 to `len(text)-1` and
   skips a place only where either neighbour is a space. Every compared text
   is ASCII, so indexing by byte is indexing by character.
2. **"A space at the end is one of genSuffixes": true.** `genSuffixes`
   (line 421) holds `" "`. `genTextVariants` appends it to every type,
   default, index definition and constraint definition.
3. **"A space at the start is a case of its own for every type and
   definition": true.**
   - Types: "of the type after a space" (line 250).
   - Index definitions: "with its definition after a space" (line 346).
   - Constraint definitions: "with its definition after a space"
     (line 403).
4. **`genSpaceEdits` (lines 466-468) puts one space before each non-empty
   default, "which no other case does for every default": true.** Before
   this commit, the one case with a leading space in a default was the
   literal `" ''::text"` (line 283). That is a space before the default of
   `origin_actor` and `origin_agent` only, not before `owner`'s. The new
   cases cover all three columns with a non-empty default: owner,
   origin_actor and origin_agent, each under two table names.
5. **The comment in `genCases` (lines 741-742): true.** It says these cases
   come after every case above, so that those cases keep their order. The
   loop is the last in `genCases`, and the first 2585 cases are unchanged.
   The comment's first sentence, "one space inserted into each compared text
   where it has none", also covers the leading space before each default.
   That reading is accurate.
6. **Loop variables captured in closures are a fresh variable per
   iteration.** Go's `go.mod` says `go 1.23.0`.

## Earlier findings

- The previous pass (f616dd2) had none.
- Both findings of the first pass (c6f52bb) concerned `MAPPING.md`. They
  stay closed, because the file is unchanged since f616dd2:
  - `schema.sql` is no longer mapped to P1's `create_table_sql`.
  - "The crate exports nothing yet" is gone.

## Unchanged from the earlier passes

The library code is the code reviewed at c6f52bb and f616dd2. The
findings recorded there still hold:

- `check_schema`, `differences_from`, `from_rows`, the expected definition,
  the four query texts and `go_quote` behave as `schema_check.go:19-228`,
  `schema.go:40-72` and `retired_columns.go:18` do.
- Every item is `pub(crate)` and matches its row.
- The one `expect(dead_code)` has a true reason.
- No query is run and nothing waits.
- There are no conflict markers at 0fa8321.

## Findings that change behaviour, public API or the truth of a statement

None.

## Notes that do not change the verdict

1. The `%q` table is written from Go 1.24.7, while `go.mod` names toolchain
   go1.23.11. Both use Unicode 15.0.0, but I have not checked the table
   against 1.23.11. This is recorded in the `%q` row of `MAPPING.md`.
2. P1's `src/go_quote.rs` differs from Go on 10,615 code points under Rust
   1.97. That is P1's, and row 285 of `MAPPING.md` records it.
