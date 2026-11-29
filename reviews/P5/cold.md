Commit: 1f245c9fb5448fc6f71d1c2677ba7bea45d0848b
Verdict: pass

# Cold review of slice P5 (schema check)

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`postgresstore/schema_check.go`,
`schema.go`, `retired_columns.go`).

## What I ran

- `scripts/check full` on the commit: exit code 0.
- The generator, as its header says: copied
  `golden/gen/postgres_schema_check_gen_test.go.txt` into the Go checkout as
  `postgresstore/zz_gen_test.go`, ran
  `go test ./postgresstore -run '^TestZZGenPostgresSchemaCheckGolden$' -count=1`
  with Go 1.24.7 and `DATABASE_URL` unset, and removed the copy. The output is
  byte for byte `golden/postgres_schema_check.json` (`cmp`). The Go checkout is
  clean afterwards.
- Not run: the mutation gate (`scripts/check deep`). The commit message's
  figures (57 mutants, 55 caught, 2 unviable) are not checked here.

## Findings that change behaviour, public API or the truth of a statement

None.

## What I compared, and how

1. Behaviour against Go.
   - `checkSchema` (schema_check.go:19-37) against `check_schema`
     (schema_check.rs:88-104) and `Display` (schema_check.rs:61-81): the two
     error texts are Go's. Held by 1022 generated cases, which pass and which I
     regenerated.
   - `differencesFrom` (schema_check.go:137-151) against `differences_from`
     (schema_check.rs:135-155): columns, retired columns, indexes, constraints,
     in that order.
   - `columnDifferences` (schema_check.go:153-172) against
     `column_differences` (schema_check.rs:157-181): type, nullability,
     default, identity, same sentences, same order, one sentence for a missing
     column.
   - `indexDifferences` (schema_check.go:174-190) against `index_differences`
     (schema_check.rs:183-201); `namedDifference` (schema_check.go:219-228)
     against `constraint_difference` (schema_check.rs:203-215); `nullability`
     and `identity` (schema_check.go:192-207) against schema_check.rs:218-230.
     Same.
   - `eventColumnsSchema`, `eventIndexesSchema`, `eventConstraintsSchema`,
     `indexName`, `constraintName` (schema.go:40-72) and `retiredColumns`
     (retired_columns.go:18) against expected.rs:63-149: the twelve columns,
     eight indexes, two constraints and one retired name, read side by side,
     equal and in Go's order.
   - The four query texts (schema_check.go:21, 63-64, 72-77, 96-100) against
     queries.rs:8-30: equal to what Go's `database/sql` handed the generator's
     driver, by the `queries` entry of the regenerated file.
   - Two rows with one name: Go's map assignment keeps the later
     (schema_check.go:88, 112, 130); `collect` into a `HashMap` does the same
     (schema_check.rs:111-130), and the generator has cases for both orders.
   - `%q` (schema_check.go:166) against go_quote.rs: `strconv.Quote` escapes a
     quote and a backslash first, then prints what `IsPrint` accepts, then
     `\a \b \f \n \r \t \v`, then `\x` below U+0020 and for U+007F, `\u` below
     U+10000 and `\U` above. go_quote.rs:21-36 does the same. The reference
     file holds Go's result for every code point below U+0100, and the table
     in go_quote_table.rs is equal to the list the generator writes by asking
     `strconv.IsPrint` about every code point from U+0080 to U+10FFFF, so for
     every `char` the result is Go 1.24.7's.
2. Nothing found that the slice settles where Go leaves it open, beyond what
   `MAPPING.md` already states and marks as a Go finding (note 1 below).
3. Public surface. `lib.rs` adds only a private `mod schema_check`; the crate
   still exports nothing. Every item of the slice is `pub(crate)` or narrower
   and has a row in the section "Schema check (slice P5)"; names, fields,
   field types and signatures match the rows. The rows are `proposed`.
4. No failure is swallowed or defaulted in this slice: it runs no query and
   scans no row, and there is no wait. The query failures and the `NULL` index
   definition are listed in `MAPPING.md` as not yet mapped.
5. One relaxed lint: `expect(dead_code)` under `cfg_attr(not(test), ...)` on
   `mod schema_check` (lib.rs:29-36). The reason holds: nothing outside the
   module's tests uses it yet, and the build would fail if the lint stopped
   firing. No `allow` in the new files.
6. Comments and documents. The test comments that name Go tests name tests
   that exist, and the nine `schemaBreaks` cases carry Go's `wanted`
   substrings (start_schema_check_test.go:48-120). The counts stated in the
   commit message and asserted by the tests (1022 cases, eight table names, 17
   tests) are right.

## Notes that do not change the verdict

1. Go release. The module's `go.mod` says `go 1.23.0` and
   `toolchain go1.23.11`; the reference file and the table of code points were
   written with Go 1.24.7, as `MAPPING.md` and the file's `go_version` say. To
   my knowledge both releases carry Unicode 15.0.0, so `strconv.IsPrint` is
   the same in both; I had no 1.23.11 toolchain to confirm it. The statement
   in `MAPPING.md` is true as written. The founder may want the reference
   generated with the toolchain the Go module names.
2. A Go string can hold bytes that are not UTF-8, and `%q` writes each such
   byte as `\x..`; `ColumnRow.default_sql` is a `String` and cannot. Nothing in
   this slice reads a row, so nothing differs yet; the slice that scans the
   rows has to say what it does with such a default. The S1 row for
   `event_frame` records the same limit; the P5 rows do not.
3. `TableCatalogue` derives `Default` (schema_check.rs:35) and nothing uses
   it, tests included. It is `pub(crate)` and inert.
4. `schema_check.rs:86-87` and `:107-108` link to `TABLE_EXISTS_QUERY`,
   `COLUMNS_QUERY`, `INDEXES_QUERY` and `CONSTRAINTS_QUERY`, which are not in
   scope in that file (they are `queries::...`). Rustdoc does not build private
   items in the gate, so the gate does not see it.
