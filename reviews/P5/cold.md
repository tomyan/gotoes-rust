Commit: c15923bf23fde5a1b4dacf23638708d92e0a7a6e
Verdict: fail

# Cold review of slice P5 (schema check), third pass

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`postgresstore/schema_check.go`,
`schema.go`, `retired_columns.go`). The slice's commits are 1f245c9, e3f7c2b
(both reviewed before) and c15923b (this pass). The diff was read for the
slice's own paths only; the history between base and commit also holds merges
of other slices, among them slice P1 (944c73e), merged after e3f7c2b.

The library code of the slice is equal to Go in behaviour and is unchanged
since e3f7c2b. The verdict is fail for three statements that are false at
this commit: one row of the slice's section of `MAPPING.md`, and two comments
of the generator, one of which is also the name of 35 cases of the reference
file. None changes what the Rust code does.

## What I ran

- `scripts/check full` in a `git worktree` at exactly c15923b: exit code 0.
  The worktree is removed.
- The generator, as its header says: copied
  `golden/gen/postgres_schema_check_gen_test.go.txt` of c15923b into the Go
  checkout as `postgresstore/zz_gen_test.go`, ran
  `go test ./postgresstore -run '^TestZZGenPostgresSchemaCheckGolden$' -count=1`
  with Go 1.24.7 and `DATABASE_URL` unset, and removed the copy. The output is
  byte for byte `golden/postgres_schema_check.json` at c15923b (`cmp`). The Go
  checkout is clean afterwards and still at 9bdd029.
- Not run: the mutation gate (`scripts/check deep`).

## Findings that change the truth of a statement

1. `MAPPING.md:129`, in the section "Schema check (slice P5)": the row for
   `createTableSQL`, `columnDDL` (`schema.go`) says "none yet", "With
   `ApplySchema`", status "not yet mapped". At c15923b that is false. Slice P1
   is in this commit's tree: `crates/gotoes-postgres/src/schema.rs:135` is
   `create_table_sql`, line 155 is `column_ddl`, and `MAPPING.md:77`, in the
   section "Table names and schema text (slice P1)", maps the same two Go
   items to them. The file gives two answers for one Go item. The same row
   goes on: "If that slice holds the definition too, the two are to be made
   one; this slice was built without sight of it." That condition now holds
   and the row does not say so:
   - the table definition is held twice: `schema.rs:63-116` (`EVENT_COLUMNS`,
     `EVENT_INDEXES`, `EVENT_CONSTRAINTS`, `index_name`, `constraint_name`,
     `IDENTITY_ALWAYS`) and `schema_check/expected.rs:51-149`. `MAPPING.md:74`
     and `MAPPING.md:125-126` each map `schemaColumn`, `schemaIndex`,
     `schemaConstraint` and `identityAlways` to a different Rust item.
   - Go's `%q` is written twice, and the two do not give the same text.
     `schema_check/go_quote.rs` decides what is printable from a table
     written from Go 1.24.7 (Unicode 15). `src/go_quote.rs` uses Rust's own
     tables, and `MAPPING.md:70` says of it that Rust prints, and Go escapes,
     the 10,615 characters assigned between Unicode 15 and 17. So one crate
     holds two functions for one Go verb that disagree on those characters;
     only the P5 one is held to Go's output on them (by the `not_printable`
     entry of the reference file). Which of the two the crate keeps is the
     founder's decision; `MAPPING.md:136` and `MAPPING.md:70` should not both
     stand as they are.
   How I know: read `MAPPING.md`, `src/schema.rs`, `src/go_quote.rs` and
   `src/lib.rs` at c15923b. At e3f7c2b the tree had no `schema.rs`, so the
   row was true when the earlier passes read it.

2. `golden/gen/postgres_schema_check_gen_test.go.txt:540-542`, the comment
   rewritten in this commit: "The store's constructors accept the first five
   only: the two long names make index names of more than 63 bytes, and the
   last four hold a character an unquoted identifier may not." The last of
   the four is the empty name, which holds no character. Go refuses it for
   being empty (`table_name.go:26-28`, "table name is empty"), before it
   looks at any character. The rest of the sentence is true: the first five
   pass `validateTableName` (the longest derived name of
   `carrier_quotes_2026` is 50 bytes), both long names (67 and 214 bytes) are
   refused by `checkDerivedNameLength`, and `delivery.events`, `Quotes` and
   ` quotes ` are refused by `checkTableNameCharacters`. No effect on the
   file the generator writes.

3. `golden/gen/postgres_schema_check_gen_test.go.txt:200-212` and `:251`:
   "genAlias is another name PostgreSQL accepts for the type, which
   format_type never prints", used for the cases named "column <name> of the
   type under its other name" (35 case names of
   `golden/postgres_schema_check.json` hold those words). For `bigint` the
   function gives `int8` and for `timestamp with time zone` it gives
   `timestamptz`; those are other names of the same types. For `text` it
   gives `varchar` and for `jsonb` (its fall-through) it gives `json`.
   `varchar` is PostgreSQL's name for `character varying`, a type distinct
   from `text`, and `json` is a type distinct from `jsonb`. So nine of the
   twelve columns' cases (eight `text`, one `jsonb`) are named "under its
   other name" and hold another type, which the cases "of another type"
   already hold. The cases are correct records of what Go returns
   ("column id has type varchar, want text"); their name and the comment say
   something the values are not. The commit message repeats it: "a type under
   its other name". No effect on the Rust code or on whether a test passes.

## What c15923b changes, and what I checked

The commit changes three files: the generator, the reference file, and four
numbers in `schema_check/golden_tests.rs` (2039 cases, 61 that Go accepts,
eleven table names). No library line of the slice differs from e3f7c2b
(`git diff e3f7c2b c15923b` over `schema_check.rs` and `schema_check/` shows
`golden_tests.rs` only). "The new cases passed without a change to the code"
in the commit message is true.

I read the library code again against Go, without relying on the earlier
report:

- `checkSchema` (schema_check.go:19-37) and `check_schema` with `Display`
  (schema_check.rs:61-104): the two texts are Go's.
- `differencesFrom`, `columnDifferences`, `indexDifferences`,
  `retiredColumnsPresent`, `namedDifference`, `nullability`, `identity`
  (schema_check.go:137-228) and schema_check.rs:135-230: same order (type,
  nullability, default, identity; definition, unique, invalid), same
  sentences, `%q` on the default only.
- `eventColumnsSchema`, `eventIndexesSchema`, `eventConstraintsSchema`,
  `indexName`, `constraintName` (schema.go:40-72), `retiredColumns`
  (retired_columns.go:18) and expected.rs:63-149: equal value for value.
- The four query texts (schema_check.go:21, 63-64, 72-77, 96-100) and
  queries.rs:8-30.

Counts stated by the commit, checked against the regenerated file: 2039
cases; 61 with an empty error; eleven table names, of 6, 6, 19, 1, 1, 67,
214, 15, 6, 8 and 0 bytes, so "a table name of 214 bytes" is true; the
largest number of differences in one case is still 75. The 22 newly accepted
cases are what Go accepts for the reason their names give: an index
definition already in lower case put in lower case (six indexes, two tables
each), a column named as the retired one with a prefix, a space on one side
or double quotes, and forty added columns.

Public surface: `lib.rs` declares `schema_check` as a private module; every
item of the slice is `pub(crate)` or narrower and matches its row.
`public-items.txt` is empty. The rows are `proposed`.

Relaxed lints: only `expect(dead_code)` under `cfg_attr(not(test), ...)` on
`mod schema_check` (lib.rs:33-40); the reason holds. No `allow` in the
slice's files.

No query is run, no row is scanned and nothing waits in this slice, so there
is no failure to swallow and no wait to bound.

## Earlier findings against the new commit

The first report had four notes and the second one note; none failed a pass.

1. Go release of the reference file (1.24.7, where `go.mod` names 1.23.11).
   Recorded in `MAPPING.md:136`. Still written with 1.24.7. Unchanged as a
   question for the founder, and now part of finding 1 above, since the
   crate's other `%q` follows a third set of tables.
2. A `String` row cannot hold bytes that are not UTF-8. Recorded in
   `MAPPING.md:136` for the slice that scans rows. Closed for this slice.
3. `TableCatalogue` derived an unused `Default`. Still removed. Closed.
4. Documentation links to the query constants. Still name `queries::`.
   Closed.
5. Second report's note: the generator's comment said "the fifth" of a list
   whose fifth was another name. The comment is rewritten and no longer says
   it. Closed, but the sentence that replaced it is finding 2 above.
