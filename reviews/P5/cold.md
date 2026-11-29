Commit: e3f7c2be60324d91d2c6589eaaa11fb4c911e3e3
Verdict: pass

# Cold review of slice P5 (schema check), confirm pass

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`postgresstore/schema_check.go`,
`schema.go`, `retired_columns.go`). The slice's commits are 1f245c9 (reviewed
before) and e3f7c2b (this pass). The diff was read for the slice's own paths
only; the history between base and commit also holds a merge of other slices.

## What I ran

- `scripts/check full` in a worktree at exactly e3f7c2b: exit code 0.
- The generator, as its header says: copied
  `golden/gen/postgres_schema_check_gen_test.go.txt` into the Go checkout as
  `postgresstore/zz_gen_test.go`, ran
  `go test ./postgresstore -run '^TestZZGenPostgresSchemaCheckGolden$' -count=1`
  with Go 1.24.7 and `DATABASE_URL` unset, and removed the copy. The output is
  byte for byte `golden/postgres_schema_check.json` at e3f7c2b (`cmp`). The Go
  checkout is clean afterwards and still at 9bdd029.
- Not run: the mutation gate (`scripts/check deep`).

## Findings that change behaviour, public API or the truth of a statement

None.

## What e3f7c2b changes, and what I checked

The library code changes in two ways only: `TableCatalogue` no longer derives
`Default` (schema_check.rs:35, and the matching line of `public-surface.txt`),
and three documentation links name their module (schema_check.rs:86, 107-108).
No comparison, sentence, query text or definition changed. I read
schema_check.rs, expected.rs, go_quote.rs and queries.rs at e3f7c2b against
the Go files again, line by line as listed in the first report; they are equal
in behaviour:

- `checkSchema` (schema_check.go:19-37) and `check_schema` with `Display`
  (schema_check.rs:61-104).
- `differencesFrom`, `columnDifferences`, `indexDifferences`,
  `retiredColumnsPresent`, `namedDifference`, `nullability`, `identity`
  (schema_check.go:137-228) and schema_check.rs:135-230.
- `eventColumnsSchema`, `eventIndexesSchema`, `eventConstraintsSchema`,
  `indexName`, `constraintName` (schema.go:40-72), `retiredColumns`
  (retired_columns.go:18) and expected.rs:63-149.
- The four query texts (schema_check.go:21, 63-64, 72-77, 96-100) and
  queries.rs:8-30, by the `queries` entry of the regenerated file.

The rest of the commit is cases. Counts stated in the commit message, the
test file's header and the assertions, checked against the regenerated file:
1308 cases; 39 that Go accepts; ten table names; the long name is 67 bytes, so
every derived index name is over 63 bytes (the shortest is `idx_` + 67 +
`_owner`, 77 bytes); the case "every defined item different in every way, and
the retired column" gives 75 differences, which is the largest count in the
file. `every_catalogue_gets_go_s_result_or_go_s_error_text`
(golden_tests.rs:180-193) compares the whole error text of every case.

The rewritten comment at tests.rs:404-408 says Go's `ApplySchema` on the old
SQL file's table "returns at its first step, the index on owner, and leaves
the table as it was". `ApplySchema` (apply_schema.go:24-38) first executes
`createTableSQL` (schema.go:76-94): `CREATE TABLE IF NOT EXISTS`, which does
nothing to a table that exists, then `CREATE INDEX ... idx_<table>_owner`,
which is the first index of `eventIndexesSchema` and fails for want of the
column. Nothing before the failure changes the table. The statement holds.

The addition to the `%q` row of `MAPPING.md` says Go's `go.mod` names
toolchain go1.23.11: it does (`go.mod` lines 3 and 5). The rest of the
addition is the first report's notes 1 and 2, stated accurately.

Public surface: `lib.rs` still adds only the private `mod schema_check`; every
item is `pub(crate)` or narrower and matches its row in "Schema check (slice
P5)". Removing `Default` from `TableCatalogue` contradicts no row. The rows
are `proposed`.

Relaxed lints: only `expect(dead_code)` under `cfg_attr(not(test), ...)` on
`mod schema_check` (lib.rs:29-36); the reason still holds. No `allow` in the
slice's files.

No query is run, no row is scanned and nothing waits in this slice, so there
is no failure to swallow and no wait to bound.

## Earlier findings against the new commit

The first report had no finding that failed it and four notes.

1. Go release of the reference file (1.24.7, where `go.mod` names 1.23.11).
   Now recorded in the `%q` row of `MAPPING.md`. The reference is still
   written with 1.24.7; I still had no 1.23.11 toolchain. Unchanged as a
   question for the founder.
2. A `String` row cannot hold bytes that are not UTF-8. Now recorded in the
   same row, as something the slice that scans rows has to settle. Closed for
   this slice.
3. `TableCatalogue` derived an unused `Default`. Removed. Closed.
4. Documentation links to the query constants did not resolve. They now name
   `queries::`. Closed.

## Notes that do not change the verdict

1. `golden/gen/postgres_schema_check_gen_test.go.txt:431-434` says "The last
   five are not names the store's constructors accept (the fifth makes index
   names of more than 63 bytes)". The first part is true: Go's
   `validateTableName` (table_name.go:25-33) refuses the 67-byte name, the name
   with a dot, the one with a capital, the one between spaces and the empty
   one, and accepts the five before them. "The fifth" is true only when
   counted from the end of the list. The 67-byte name is the sixth of the list
   and the first of the last five; the fifth of the list is `_` and the fifth
   of the last five is the empty name, and neither makes a long index name.
   I read it as "fifth from the end", which the words "the last five" allow,
   and so do not count it as a false statement; "the first of them" would
   leave no second reading. If the lead reads it the other way, it is a
   finding of kind 6 in a comment of the generator, with no effect on the
   file it writes.
