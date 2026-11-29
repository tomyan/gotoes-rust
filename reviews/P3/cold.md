Commit: e1ee89e342cd5f37364247098921372e3cf1f245
Verdict: pass

Confirm pass of the cold review of slice P3 (the SQL text of the PostgreSQL
append statement), base 70acd17f9dfe228262cb94f9247f354d32679c90, Go reference
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The earlier report was at
dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4, verdict fail, on two findings about
the records. Both are fixed. The library code is unchanged since dda636c
(`git diff dda636c e1ee89e -- crates/gotoes-postgres/src/append_statement_sql.rs`
is empty); it was read again against Go and nothing that fails the review was
found.

## What was run

- `scripts/check full` with HEAD at e1ee89e: exit code 0 ("full gate passed").
  The only difference in the working tree was `reviews/P3/fidelity.md`, another
  reviewer's report.
- The golden file was regenerated as the generator's header says, in the Go
  checkout at 9bdd029 with `/usr/local/go/bin/go`, written to a temporary path:
  `go test` exit 0, and `cmp` against `golden/postgres_append.json` exit 0
  (byte-identical, 58 cases). The copied test file was removed; `git status` of
  the Go checkout is empty afterwards.
- Not run: `scripts/check deep` and the mutation gate.

## The earlier findings

1. Fixed. `FACTORY.md:114` now names `golden/postgres_append.json` as written by
   a generator run by hand, says `scripts/gen-golden` does not rewrite it, and
   says what follows for `golden/SOURCE`. Checked against `scripts/gen-golden`:
   it runs only `golden/gen/main.go` and copies that program's `*.json`; it has
   no reference to the append generator. The sentence is true for this slice's
   file. See note A for a file of another slice.

2. Fixed. `PLAN.md:149-150` now holds slice `P3`, says it is a part of E.2 cut
   out ahead of E.0 and E.1, says what remains of E.2, and says `MAPPING.md`
   calls the remainder "slice E2". `MAPPING.md:71` (a new row) records the Go
   tests the remainder owes; the counts in it were checked in the Go checkout:
   `append_statement_order_test.go` 2 tests, `..._duplicate_test.go` 3,
   `..._race_test.go` 1, `..._shapes_test.go` 1. PLAN.md attributes the cut to
   "the lead's instruction of 2026-11-29"; I have no way to check that an
   instruction was given, only that the plan now says so.

3. (Did not fail.) Unchanged: every row of the section is `proposed`; the items
   are `pub(crate)` and the crate exports nothing (`public-items.txt` is one
   empty line), so the rule about public items does not apply. The items match
   their rows.

4. (Did not fail.) The commit message of dda636c cannot change. The message of
   e1ee89e says "58 in all" and "six cases": 25 shapes for each of two tables,
   three cases per table with optional values absent, and two pairs of names,
   which is 58; two new shapes for two tables and two pairs of names is six.
   `tests.rs:90` asserts 58 and `tests.rs:126` asserts 4 cases without an
   erasure expiry; both agree with the generator.

5. (Did not fail.) Unchanged, and the reason on `lib.rs:5-11` still holds: the
   gate passes in both builds.

## A correction to the earlier report

The earlier report said "The Go prerequisite of phase E is met (`d9c89c7 Merge
claude/live-start-rule` is an ancestor of 9bdd029)". That is the wrong way
round. The Go checkout is shallow, so ancestry cannot be read from it; GitHub's
comparison of 9bdd029 with `main` gives merge base 9bdd029, `main` ahead by 2,
behind by 0, and `git ls-remote origin refs/heads/main` gives d9c89c7. So:

- 9bdd029 is on merged `main`. The rule "port from merged `main` only" holds.
- `claude/live-start-rule` merged after 9bdd029 (d9c89c7, dated 2026-11-29).
  The slice is ported from the commit before the merge that `PLAN.md:137` makes
  the prerequisite of phase E.
- For this slice that changes nothing: `git diff d9c89c7 9bdd029` over
  `postgresstore/append_statement_sql.go`, `append_statement.go`,
  `append_statement_cache.go`, `append_statement_sql_test.go`,
  `append_statement_as_written_test.go`, `table_name.go` and
  `internal/store/prepare_batch_event.go` is empty, and in
  `docs/design/event-storage.md` only the paragraph under "Start positions"
  differs, not "Appends are one statement". The text Go writes is the same at
  both commits.

Not a finding against the slice. For the lead: `PLAN.md:3` says Go `main` is at
9bdd029, which is no longer so, and `LEDGER.md` has no entry for the two commits
merged since; they touch 30 files, none of them this slice's.

## Notes that do not fail the review

A. `FACTORY.md:114` lists two files under `golden/` that `scripts/gen-golden`
   does not write and says the script "rewrites neither hand-written file".
   There is a third: `golden/postgres_query.json`, written by
   `golden/gen/postgres_query_gen_test.go.txt`, whose header says
   "scripts/gen-golden does not run it". FACTORY.md does not name it
   (`grep -c postgres_query FACTORY.md` is 0), so "`scripts/gen-golden`
   regenerates them" is untrue for that file. It is slice P2's file, added by
   895257a and not under review here; the same defect as the earlier finding 1,
   to be raised against P2.

B. `golden/gen/postgres_append_gen_test.go.txt:248-250`: "validateTableName
   refuses the first of these table names and both of the second pair, so they
   are never run". The conclusion holds: both table names (`Quote_Events`,
   ` quote's {data} {values} `) fail `checkTableNameCharacters`
   (`postgresstore/table_name.go:40-60`), which is enough. The wording is loose:
   `validateTableName` is only ever given a table name, never a sequence name,
   so "both of the second pair" describes a check Go does not make on the
   second name.

C. The golden test's `GoldenCase` (`tests.rs:13-22`) does not read the
   generator's `origin_agent` field. Nothing is lost: the generator itself
   stops (`go.txt:200-201`, `:208-211`) if the text or the argument count
   changes with the optional values, or if an empty argument is not an origin
   agent, and the file was regenerated without such a stop.

## Checked and found equal to Go

- Text: `statement_sql` (`append_statement_sql.rs:177-208`) against the format
  string of `buildAppendStatement` (`append_statement_sql.go:62-91`), line by
  line: leading newline, two tabs of indentation, three and four inside, no
  trailing newline, the table twice and the sequence name once in Go's argument
  order. Held byte for byte by `tests.rs:88` over 58 cases that Go wrote.
- Input row: `input_row` (`.rs:130-147`) against `inputRow` (`.go:95-102`):
  `$1` for `created` in the fourth place, then ten new parameters in Go's order
  of `s.arg` calls, with `::text` and `::timestamptz` in the same places.
- Patch: `patch_expression` (`.rs:153-162`) against `patchExpression`
  (`.go:106-113`); a row's markers are numbered after its ten values and before
  the next row's (`.go:53-55`, `.rs:105-110`); no `WHEN` for an event with no
  markers (`.go:54`, `.rs:107`); `data_expression` (`.rs:168-173`) against
  `.go:58-61`; rows joined with `",\n"`.
- Names with braces: the Rust names are arguments of `format!`, not part of the
  format string, as Go's are arguments of `Sprintf`; the two new golden cases
  with `{data}`, `{values}`, `{table}`, `{sequence_name}` in the names and
  `tests.rs:338` hold it.
- Positions: Go's `BatchIndex` is `int`, Rust takes `usize`. Go refuses a
  negative position and any position not below the event's own in
  `store.PrepareBatchEvent` (`internal/store/prepare_batch_event.go:27-28`)
  before the builder runs, so the Go builder receives no value Rust cannot
  hold. Neither builder checks positions; the new golden shapes (the event's
  own position, a later one, one past the batch) record that Go writes them as
  given, and Rust does the same.
- Empty batch: both write `VALUES ` followed by nothing; Go returns before
  building (`append_statement.go:35`), and the Rust function has no caller yet.
- The function cannot fail in either language; there is no wait, no `allow`,
  no `unwrap`, `expect` call or panic in library code, and no option that
  exists for tests.
- The doc comments of the module, the comments of the tests and the mapping
  rows were read against the code and against Go, and hold, apart from note B.
