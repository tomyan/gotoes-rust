Commit: b99b9cedfb3ddfbec7d9aa2c437f17183890c1dd
Verdict: pass

Cold review of slice R1 against base c2b67a70ef64ab7d33f7e7753df8bdff149af770,
Go reference 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. This is the confirm
pass. The first pass reviewed 0834031da63b64110728dfaadc4dc210b25a14a1 and
failed it on one finding.

Gate: `scripts/check full` exited 0 at b99b9ce (run in a detached worktree
at that commit; last line "full gate passed").

## Earlier finding, checked against b99b9ce

1. Commit message gave the U+1C89 texts with the bare character. Fixed.
   `git diff 0834031 b99b9ce` is empty, and both commits have tree
   6b487a7c27428f625b399d7bec6fa5fef938c4e4 and parent c2b67a7. So only the
   message changed. A diff of the two messages differs in line 30 alone. It
   now reads `texts are "evᲉents" and 'Ᲊ'`, and `od -c` shows
   ASCII backslash-u escapes, not bytes E1 B2 89. These are the texts Go
   1.24.7 writes for `strconv.Quote` and `strconv.QuoteRune` (checked with
   `go run` under go1.24.7 in the first pass). They are also the texts that
   `crates/gotoes-postgres/tests/names_and_schema/go_quote_tests.rs:107-114`
   asserts. The rest of the message is the same as before, and the first
   pass found it true (see below).

## Findings

None.

## Checked and found true (carried forward from the first pass; the tree is unchanged)


- Behaviour against Go. `TableCatalogue::differences_from`
  (`crates/gotoes-postgres/src/schema_check.rs:137-158`) has the same order
  and sentences as Go's `differencesFrom`, `columnDifferences`,
  `indexDifferences` and `namedDifference`
  (`postgresstore/schema_check.go:137-228`). Index and constraint names come
  from `index_name` and `constraint_name`, as Go's `indexName` and
  `constraintName` do. The values of `EVENT_COLUMNS`, `EVENT_INDEXES`,
  `EVENT_CONSTRAINTS` and `RETIRED_COLUMNS` in `src/schema.rs` match the
  values of the deleted `src/schema_check/expected.rs`, field by field.
  `RETIRED_COLUMNS` matches Go's `retired_columns.go`.
- The one `%q` writer (`src/go_quote.rs`). For `"`, `\`, the ASCII range and
  the escape forms, it does what both earlier writers did. `quote_char`
  escapes `'` and leaves `"` alone, which matches Go (`'"'`, `'\''`, checked
  with go1.24.7). Printability now comes from `NOT_PRINTABLE`, which is
  unchanged except that its visibility went from `pub(super)` to
  `pub(crate)`. The tests still compare it with the reference file.
- Tests. `cargo nextest list` at the base and at this commit differ only by
  the two new tests
  (`go_quote_tests::a_character_assigned_after_go_s_unicode_version_is_written_as_an_escape`
  and
  `schema_tests::a_retired_column_is_not_a_column_of_the_table_and_the_text_does_not_create_it`).
  No test was removed. The rewritten golden and unit tests read the same
  values as before: the reference schema for 11 table names, the 287
  `quotes` cases, the boundary walk of the table, and the 41 `go_quote`
  cases of `postgres_records.json`. They now read them through the one
  definition and the one writer.
- Public surface. Every changed item is `pub(crate)` or private. The four
  lines removed from `public-surface.txt` are the derives and the `impl` of
  the deleted `expected.rs`, as the message says.
- `MAPPING.md`. The rewritten rows (lines 169, 309-310, 318, 346, 348) say
  what the code does. No row or comment outside `TIDY.md` and the history
  text of `MAPPING.md` still names `ExpectedSchema`, `ExpectedColumn`,
  `ExpectedDefinition`, `schema_check/go_quote` or `escape_debug`.
- `TIDY.md`, `LEDGER.md` and the generator comment
  (`golden/gen/postgres_schema_check_gen_test.go.txt:20`) are true.
- The new `#[cfg_attr(not(test), expect(dead_code, ...))]` on
  `mod go_quote_table` (`src/lib.rs:79-86`) uses the same reason as its
  neighbours. Outside tests, the table is reached only through `go_quote`,
  which nothing uses yet.
- The rest of the commit message (what moved, what was deleted, which
  callers use `crate::go_quote`) is true.
