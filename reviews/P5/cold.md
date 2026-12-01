Commit: c6f52bb250be18fc810b0ae420baad461fd1ecb1
Verdict: fail

# Cold review of slice P5 (schema check), on main

Base 192333c71ee4972a53120ecc3b39bac579641974 (main). Commit reviewed
c6f52bb, the eight commits 7add662..c6f52bb copied from the shared branch
`ccr-db1906cb-kak5qg`. Go reference: gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`postgresstore/schema_check.go`,
`schema.go`, `retired_columns.go`, `table_name.go`,
`start_schema_check_test.go`, `apply_schema_test.go`).

## What I ran

- `scripts/check full` in the checkout at c6f52bb with `CARGO_TARGET_DIR`
  unset: exit code 0 ("full gate passed").
- The generator, as its header says, in a separate worktree of the Go
  repository at 9bdd029 with Go 1.24.7 and `DATABASE_URL` unset. Its output is
  byte for byte `golden/postgres_schema_check.json` at c6f52bb (`cmp`). The
  worktree was removed afterwards; `/home/user/gotoes` is unchanged.
- A small program in a scratch directory comparing, for every `char` from
  U+0080, P1's `go_quote::is_printable` (Rust 1.97's `escape_debug`) with
  P5's `NOT_PRINTABLE` table: they disagree on 10,615 code points (the first
  is U+088F; for example U+0897, assigned in Unicode 16). The `MAPPING.md`
  statement that the two `%q` give different text holds.
- Not run: the mutation gate (`scripts/check deep`).

## Findings that change the truth of a statement

1. `MAPPING.md:285` (the row restored by c6f52bb) maps `schema.sql` to
   P1's `schema::create_table_sql` and "the definition in `src/schema.rs`",
   with status `proposed`. P1's own row, `MAPPING.md:180`, says
   `postgresstore/schema.sql` is "with the start-up schema check", "not yet
   mapped", and that its spelling differs from `createTableSQL`'s so no
   comparison of text holds. Go agrees with P1's row: `schema.go:13-14` says
   `schema.sql` states the table for operators and is pinned by
   `schema_sql_test.go`, which needs a database; nothing in Rust ports it.
   So `MAPPING.md` now gives `schema.sql` two contradictory entries, and the
   one in P5's row is false. The effect is that `schema.sql` is owed by no
   one: P1 defers it to the start-up schema check, and the schema check's
   row says it is already mapped to P1. Before c6f52bb (at 38fe155) P5's row
   said "none yet ... not yet mapped", which was consistent. The same row
   also repeats `createTableSQL`, `columnDDL`, already approved by P1's row
   at `MAPPING.md:176`, as a second `proposed` row in P5's section; that is
   harmless only if the two rows say the same thing, and here they differ on
   `schema.sql`. Fix: drop `schema.sql` from the Go column of row 285 (or
   point it at row 180), or keep the row only for the duplication note.

2. `MAPPING.md:277`, the introduction of "Schema check (slice P5)", says
   "The crate exports nothing yet." At c6f52bb, and already at the base,
   `crates/gotoes-postgres/src/lib.rs:73` has
   `pub use reader_error::{ReaderError, ReaderErrorCause, ReaderStep};` and
   `public-items.txt` lists those three. The sentence was true on the
   branch where P5 was first written; on main it is false. The rest of the
   sentence ("every item in this section is internal ... `pub(crate)` here")
   is true.

## What I checked and found equal to Go

- `check_schema` and `SchemaCheckError`'s `Display`
  (`src/schema_check.rs:61-104`) against `checkSchema`
  (`schema_check.go:19-37`): the same two texts word for word; `None` stands
  for `to_regclass` answering false, after which Go reads no catalogue.
- `differences_from` and its helpers (`schema_check.rs:135-230`) against
  `differencesFrom`, `columnDifferences`, `retiredColumnsPresent`,
  `indexDifferences`, `namedDifference`, `nullability`, `identity`
  (`schema_check.go:137-228`): same checks, same sentences, same order
  (columns, then retired columns, then indexes, then constraints); a missing
  column or index stops that item's checks as Go's early return does.
- `TableCatalogue::from_rows` keeps the later of two rows with one name, as
  Go's map assignment does (`schema_check.go:88, 112, 130`).
- `expected.rs:63-149` against `eventColumnsSchema`, `eventIndexesSchema`,
  `eventConstraintsSchema`, `indexName`, `constraintName`
  (`schema.go:40-72`) and `retiredColumns` (`retired_columns.go:18`), and by
  the `expected` entry of the regenerated file for eleven table names.
- The four query texts (`queries.rs:8-30`) against `schema_check.go:21,
  63-64, 72-77, 96-100`, and by the `queries` entry of the regenerated file.
- `go_quote` (`schema_check/go_quote.rs`) against `strconv.Quote`: quote and
  backslash escaped; printable by `IsPrint` kept; `\a \b \f \n \r \t \v`;
  other code points below U+0080 as `\x..`, below U+10000 as `\u....`, else
  `\U........`. U+0080-U+00A0 and U+00AD are in the table. A Rust `String`
  holds no surrogate and no invalid UTF-8, so Go's `\x` for bad bytes and
  its U+FFFD substitution do not arise; the `%q` row of `MAPPING.md` records
  the bad-bytes case as owed by the slice that scans rows.
- Every case of the regenerated file (2039, 61 accepted) is compared on its
  whole error text (`golden_tests.rs:180-193`).
- The Go test names cited in `tests.rs` (lines 142, 293, 318, 327, 336, 404)
  each exist once in `postgresstore` at 9bdd029.
- The generator's comment on table names
  (`golden/gen/postgres_schema_check_gen_test.go.txt:540-544`) is true:
  `validateTableName` (`table_name.go:25-33`) accepts the first five and
  refuses the rest; its phrase for the capital in `Quotes` is Go's own
  ("an unquoted identifier has only lower-case letters").

## Public surface, lints, failures, waits

- `lib.rs` adds only the private `mod schema_check`; every item in it is
  `pub(crate)` or narrower and matches its row in "Schema check (slice P5)".
  `public-surface.txt` gains only the derives and impls of those items.
- The one relaxed lint is `expect(dead_code)` under
  `cfg_attr(not(test), ...)` on `mod schema_check` (`lib.rs:62-69`). The
  reason holds: no non-test code calls the module yet. No `allow`.
- No query is run, no row is scanned and nothing waits, so there is no
  failure to swallow and no wait to bound in this slice.

## The copy onto main

- The diff 192333c..c6f52bb touches only P5's paths, one `LEDGER.md` line,
  the P5 section of `MAPPING.md`, the P5 lines of `public-surface.txt`, and
  `lib.rs`'s `mod schema_check`. Nothing from another slice came across.
- No conflict marker in the tree at c6f52bb (`git grep` for lines starting
  `<<<<<<<`, `=======` or `>>>>>>>`).
- The P5 section of `MAPPING.md` is line for line the shared branch's. P5's
  code, golden file and generator are identical to the shared branch's tip;
  only `reviews/P5/cold.md` and `reviews/P5/fidelity.md` differ (the branch
  holds later reviews).
- Each slice commit's message names Go commit 9bdd029.

## Is the duplication honestly recorded

Yes, as to the duplication itself. Row 285 says the table definition is in
both `src/schema.rs` (P1) and `src/schema_check/expected.rs` (P5), each held
to Go by a reference file (P1's by `tests/names_and_schema/golden_tests.rs`,
P5's by `golden_tests.rs`), and that Go's `%q` is in both `src/go_quote.rs`
(Rust's Unicode tables) and `src/schema_check/go_quote.rs` (a table from Go),
which give different text where the tables differ. I confirmed that
difference (10,615 code points under Rust 1.97). It leaves the choice to the
founder, as the rules require. The finding against the row is only its
mapping of `schema.sql` (finding 1).

## Notes that do not change the verdict

1. The `%q` table is written from Go 1.24.7 while Go's `go.mod` names
   toolchain go1.23.11; both releases use Unicode 15.0.0, so the table is
   expected to be the same, but it was not checked against 1.23.11. Recorded
   in the `%q` row; a question for the founder, as before.
2. P1's `src/go_quote.rs` gives text other than Go's for those 10,615 code
   points under the current toolchain. That is P1's, and is recorded in row
   285; it is noted here because whichever `%q` the founder keeps decides
   whether the crate matches Go there.
