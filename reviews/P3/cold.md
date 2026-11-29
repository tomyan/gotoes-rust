Commit: dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4
Verdict: fail

Cold review of slice P3 (the SQL text of the PostgreSQL append statement), base
70acd17f9dfe228262cb94f9247f354d32679c90, Go reference
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (on Go `origin/main`).

The code has no finding: the text and the parameter order are Go's. The verdict
is fail because the slice makes two statements in the repository's records
untrue (findings 1 and 2). Neither needs a change under `crates/` or `golden/`.

## What was run

- `scripts/check full` at dda636c, working tree clean apart from the untracked
  `.claude/worktrees/`: exit code 0, 115 tests, of which 10 are in
  `gotoes-postgres` (`cargo nextest list -p gotoes-postgres`).
- The golden file was regenerated as the generator's header says, in the Go
  checkout at 9bdd029, written to a temporary path: `go test` exit 0, and `cmp`
  against `golden/postgres_append.json` exit 0 (byte-identical). The copied test
  file was removed; `git status` of the Go checkout is empty afterwards.
- `cargo mutants --list` on `append_statement_sql.rs`: 14 mutants, as the commit
  message says. The run itself was not repeated.

## Findings that fail the review

1. `FACTORY.md:114`, `scripts/gen-golden:2` and `:24-27`, `golden/SOURCE`,
   `golden/gen/postgres_append_gen_test.go.txt:6-7`. FACTORY.md says of
   `golden/`: "files generated from the Go code, with the Go commit in
   `golden/SOURCE`. `scripts/gen-golden` regenerates them." After this slice
   that is untrue for `golden/postgres_append.json`: `scripts/gen-golden` runs
   only `golden/gen/main.go` and copies its `*.json`; the new file is written by
   a Go test run by hand. The commit message says so, the record does not.
   The consequence is more than wording: `scripts/gen-golden`, run against a
   later Go commit, rewrites `golden/SOURCE` with that commit and leaves
   `postgres_append.json` as generated at 9bdd029, so `SOURCE` would then name
   a commit the file was not generated from, and the generator's header
   ("at the commit in golden/SOURCE") would send the next reviewer to the wrong
   commit. Nothing reports this. How I know: read `scripts/gen-golden`; it has
   no reference to the new generator. Changing the script needs a `factory:`
   commit; correcting FACTORY.md's sentence is the least that makes the record
   true.

2. `PLAN.md` section 7, `FACTORY.md:9`, `MAPPING.md:58` and `:69-70`.
   FACTORY.md says "Each slice has an ID from `PLAN.md`". `PLAN.md` has no
   slice `P3`: phase E is numbered 0 to 9, and the one-statement append is E.2,
   after E.0 (driver check, "If one does not, the plan stops") and E.1 (schema).
   This slice builds part of E.2 under an ID the plan does not hold and before
   E.0 and E.1, and `PLAN.md` is not changed by the commit. MAPPING.md itself
   uses both names ("slice P3", "with the append, slice E2"). How I know:
   `grep P3 PLAN.md` finds nothing; `git diff 70acd17 dda636c --stat` does not
   list `PLAN.md`. The Go prerequisite of phase E is met (`d9c89c7 Merge
   claude/live-start-rule` is an ancestor of 9bdd029). Whether to cut this piece
   out ahead of E.0 is the lead's or founder's decision, not the slice's; the
   plan must say it.

## Findings that do not fail the review

3. `MAPPING.md:64-68`: every row of the section has status `proposed`; no row in
   MAPPING.md is `approved`. The rule in CLAUDE.md is about public items and the
   crate exports none (`public-items.txt` is one empty line, `lib.rs` has no
   `pub`), so I do not count it against the slice. The items match their rows:
   the signature of `append_statement_text`, the fields of `AppendStatementText`,
   the variants of `AppendParameter` and `AppendColumn`, all `pub(crate)`.

4. Commit message: "the text and parameter order Go writes for 52 batch shapes".
   The file holds 52 cases: 23 shapes for each of two table names, and for each
   table three more cases of one of those shapes with optional values absent.
   The test (`tests.rs:90`) says "cases", correctly.

5. `crates/gotoes-postgres/src/lib.rs:5-11`: `expect(dead_code)` is on the
   module, under `cfg_attr(not(test))`, not on each item. The reason given is
   true at this commit: nothing outside the module's tests uses any item, and
   the gate passes in both builds, so the expectation is fulfilled outside tests
   and absent in them. It will fail the build when a later slice uses the
   module, which is the intent.

## Checked and found equal to Go

- Text: `statement_sql` (`append_statement_sql.rs:177-208`) against the format
  string of `buildAppendStatement` (`append_statement_sql.go:62-91`), line by
  line, including the leading newline, two tabs of indentation, three and four
  tabs inside, no trailing newline; the table is written twice and the sequence
  name once, in Go's argument order. Confirmed byte for byte by the golden test
  over 52 cases with two different table and sequence names, and the golden file
  is what Go writes (regenerated).
- Input row: `input_row` (`:130-147`) against `inputRow` (`.go:95-102`): `$1`
  for `created` in the fourth place, ten new parameters in the order id, owner,
  schema type, aggregate type, aggregate ID, namespace, data, erasure expiry,
  origin actor, origin agent; the casts `::text` and `::timestamptz` in the same
  places. The `\` line continuation at `:144` yields one space, as Go has.
- Patch: `patch_expression` (`:153-162`) against `patchExpression`
  (`.go:106-113`): same nesting, marker parameter numbered when its `replace` is
  written, so a row's markers follow its ten values and precede the next row's
  (`.go:53-55`, `.rs:106-109`).
- Data expression: `data_expression` (`:168-173`) against `.go:58-61`; an event
  with no markers gets no `WHEN` (`.go:54`, `.rs:107`).
- Rows joined with `",\n"` (`.go:91`, `.rs:114`); an empty batch writes
  `VALUES ` followed by nothing in both. Go never runs that text
  (`append_statement.go:35`); the Rust function has no caller yet.
- Positions: Go's `BatchIndex` is `int`, Rust takes `usize`. Go refuses a
  negative position, and any position not below the event's own, in
  `store.PrepareBatchEvent` (`internal/store/prepare_batch_event.go:28`) before
  the builder is reached, so no value the Go builder receives is lost. Neither
  builder checks positions, as the mapping row says.
- Names: neither side quotes or checks the two names in the builder; Go checks
  the table name in `validateTableName` (`postgresstore/table_name.go:25`), as
  the mapping row says. Both pass the names as arguments of the formatting call,
  not as part of the format.
- No failure is swallowed (the function cannot fail in either language), there
  is no wait, no `allow`, no `unwrap` or `expect` call in library code, and no
  test-only option.
- The doc comments of the module were read against the code and hold.
