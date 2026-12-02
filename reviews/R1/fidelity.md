Commit: b99b9cedfb3ddfbec7d9aa2c437f17183890c1dd
Verdict: pass

# Fidelity review of slice R1

## Confirm at b99b9ce

The first review was of `0834031da63b64110728dfaadc4dc210b25a14a1` (pass).
The slice commit was amended to `b99b9ce` to correct its message.

- `git diff 0834031 b99b9ce` is empty. Both commits have tree
  `6b487a7c27428f625b399d7bec6fa5fef938c4e4` and parent `c2b67a7`, and the
  same author time. Only the committer time and the message differ.
- The two messages differ in one line only (line 30). It now gives the
  Go 1.24.7 texts as `"ev\u1c89ents"` and `'\u1c89'`, with a literal
  backslash, and these are what Go writes (see "The new U+1C89 test").
  The rest of the message is unchanged and was checked against the diff in
  the first review. The message is true.
- The code and tests are the same as at 0834031, so every finding below
  carries forward unchanged.

Base: `c2b67a7` (origin/main). Go: `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`.

R1 adds no Go port. It deletes `src/schema_check/expected.rs` and
`src/schema_check/go_quote.rs`, moves `go_quote_table.rs` to crate level,
moves `RETIRED_COLUMNS` into `src/schema.rs`, and replaces the `%q` writer
in `src/go_quote.rs`, which was built on `escape_debug`, with one built from
Go's table. This review checks that every Go test standing behind the moved or
deleted code still has a Rust test that asserts as much as before.

## Method

- Listed every `#[test]` function in `crates/gotoes-postgres` at the base
  and at the commit. None was removed or renamed. Two were added:
  `a_character_assigned_after_go_s_unicode_version_is_written_as_an_escape`
  and
  `a_retired_column_is_not_a_column_of_the_table_and_the_text_does_not_create_it`.
- Read the diff of every changed test file. The only test-side changes are
  in `schema_check/golden_tests.rs` and `schema_check/tests.rs`, where
  `ExpectedSchema` is replaced by `crate::schema`, and in the two added tests.
  Every assertion kept its comparison (`assert_eq!` on whole values) and its
  count.
- No golden JSON file changed. The only file under `golden/` that changed is a
  path in the comment of `golden/gen/postgres_schema_check_gen_test.go.txt`.
- Ran `cargo test -p gotoes-postgres` under `timeout 300`: exit 0, with
  228 + 2 + 32 + 44 + 5 tests passing.
- Ran a throwaway Go 1.24.7 program, outside the Go checkout, to check the
  U+1C89 texts (below).

## Go tests and their status

### `postgresstore/start_schema_check_test.go` (schema_check.go, schema.go, retired_columns.go)

| Go test / case | Status | Rust test |
|---|---|---|
| `TestStart_GivenNoTable_ThenTheErrorNamesTheTable` | ported | `schema_check::tests::given_no_table_then_the_error_names_the_table` |
| `TestStart_GivenATableThatDiffersFromApplySchema_...` (the test, which asserts all 9 cases) | ported | `schema_check::tests::given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference` (asserts 9 cases, Go's substrings and the full text) |
| case "a missing column" | ported | same, `column_breaks` |
| case "a differently typed column" | ported | same |
| case "a nullable column that must be NOT NULL" | ported | same |
| case "a retired column" | ported | same; reads `schema::RETIRED_COLUMNS` through `differences_from` |
| case "a missing index" | ported | same, `index_breaks` |
| case "an index on other columns" | ported | same |
| case "a unique index with the right name and columns" | ported | same, `unique_breaks` |
| case "an invalid index" | ported | same |
| case "a missing unique constraint" | ported | same |
| `TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds` | ported | `given_a_column_the_operator_added_then_the_table_is_accepted` |
| `TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds` | ported (catalogue part; the store's part is a later slice, as before) | `given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted` |

### `postgresstore/apply_schema_test.go` (only the assertions on Start's error, as ported in P5)

| Go test | Status | Rust test |
|---|---|---|
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_...` (Start must refuse the outdated table, which includes the retired column) | ported | `given_the_shapes_the_migrations_handle_then_the_table_is_refused` |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_...` (Start's error) | ported | `given_a_table_of_the_old_sql_file_shape_then_the_error_names_every_difference` |

R1 does not touch the other tests in this file (ApplySchema against a
database). Their status is unchanged from the base and is outside this slice.

### Reference table `golden/postgres_schema_check.json` (generator over `schema.go`, `schema_check.go`, `retired_columns.go`, `%q`)

| Section | Status | Rust test | Read in full |
|---|---|---|---|
| `queries` | ported | `the_query_texts_are_the_ones_go_sends` | whole map compared |
| `expected` (definition for 11 table names: columns, indexes, constraints, retired columns) | ported, now against `crate::schema` | `the_expected_schema_is_go_s_definition_for_every_table_name` | count 11 asserted; each of the four lists compared with `assert_eq!` for every name, as before |
| `cases` (4910 catalogues) | ported | `every_catalogue_gets_go_s_result_or_go_s_error_text`, `the_differences_are_the_sentences_of_go_s_error_in_its_order` | count 4910 and 94 accepted asserted; full error text compared |
| `quotes` (`%q` of 287 texts) | ported, now against the one `go_quote::quote` | `a_string_is_quoted_as_go_s_percent_q_quotes_it` | count 287 asserted; exact text |
| `not_printable` (`strconv.IsPrint` ranges) | ported | `the_table_of_code_points_go_escapes_is_the_one_go_reports` | whole slice compared with `go_quote_table::NOT_PRINTABLE` |
| boundary characters of every range | ported, now against the one writer | `every_boundary_of_the_table_is_quoted_as_the_table_says` | more than 4000 code points checked |

### Reference table `golden/postgres_records.json`, `go_quote` section (`%q` of a checkpoint id)

| Section | Status | Rust test | Read in full |
|---|---|---|---|
| `go_quote` (41 strings) | ported, unchanged test now running against the writer built from Go's table | `go_text::tests::every_golden_string_is_quoted_as_the_q_verb_quotes_it` | `golden_tests::golden()` asserts the count 41 |

### `%q` (`strconv.Quote`, `strconv.QuoteRune`) in table-name and checkpoint errors

| Go test / case | Status | Rust test |
|---|---|---|
| `TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted` (4 cases) | ported, unchanged | `table_name_tests::an_unquoted_identifier_that_fits_is_accepted` |
| `TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_...`: 7 character cases, whose texts are written with `%q` / `QuoteRune` | ported, unchanged | `a_name_that_is_not_an_unquoted_identifier_is_refused` |
| same, leading digit, empty, two non-ASCII cases, U+FFFD | ported, unchanged | `a_name_with_a_leading_digit_or_no_bytes_or_a_byte_outside_ascii_is_refused` |
| same, the three length cases | ported, unchanged | `a_name_whose_longest_index_name_is_over_63_bytes_is_refused` |
| same, case "not UTF-8" | not applicable | MAPPING.md row "a table name that is not UTF-8" (left out) |
| `TestDerivedIdentifiers_AreTheSchemaIndexAndConstraintNames` | ported, unchanged | `the_derived_identifiers_are_the_schema_index_and_constraint_names` |
| `TestLongestDerivedIdentifier_IsTheOwnerSchemaTypeSeqDescIndex` | ported, unchanged | `the_longest_derived_identifier_is_the_owner_schema_type_seq_desc_index` |
| `TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_...` | ported, unchanged | `checkpoint::tests::a_payload_that_does_not_decode_fails_the_read_naming_the_row` |
| `TestWatermark_GivenACheckpointWhoseIdAndPayloadDisagree_...` | ported, unchanged | `checkpoint::tests::an_id_and_a_payload_that_disagree_fail_the_read_naming_the_row`; `the_id_in_an_error_is_quoted_as_go_quotes_it` |
| hand-written `%q` cases (no Go test; Go 1.24 `strconv` output) | kept, all unchanged | the 10 tests in `tests/names_and_schema/go_quote_tests.rs`, now running against the writer built from Go's table |

Missing: none. Weakened: none.

## The new U+1C89 test

`a_character_assigned_after_go_s_unicode_version_is_written_as_an_escape`
asserts `quote("ev\u{1c89}ents") == "\"ev\\u1c89ents\""` and
`quote_char('\u{1c89}') == "'\\u1c89'"`. A throwaway program run with
go1.24.7 (`unicode.Version` 15.0.0) gives:

    fmt.Sprintf("%q", "ev\u1c89ents")  -> "ev\u1c89ents"
    fmt.Sprintf("%q", '\u1c89')        -> '\u1c89'
    strconv.IsPrint('\u1c89')          -> false

(Go source literals; rerun at the confirm with go1.24.7, `unicode.Version`
15.0.0, same output. At 0834031 this block in the report itself showed the
outputs with the literal character, the same fault as the commit message;
corrected here.)

The test asserts exactly what Go 1.24 writes. Before R1 the crate-level writer
would have printed the character. The same character falls within a
`NOT_PRINTABLE` range that the whole-table comparison checks against Go's
reference.

## Rust tests that assert behaviour Go does not support

None. The new test
`a_retired_column_is_not_a_column_of_the_table_and_the_text_does_not_create_it`
is supported by Go's source: `retired_columns.go` holds the one name, and
`createTableSQL` writes only `eventColumnsSchema`, which does not contain it.

## Other findings (no effect on the verdict)

1. Fixed in b99b9ce. At 0834031 the commit message gave the Go 1.24.7 texts
   with the literal character U+1C89 (bytes `341 262 211`), the printed form
   Go does not write. The amended message gives `"ev\u1c89ents"` and
   `'\u1c89'` (checked byte by byte: backslash, `u`, `1c89`), which is what
   go1.24.7 writes and what the test asserts.
2. `schema_check::tests::Rows::applied` and `differences_from` both read
   `crate::schema`, so the hand-written schema-check tests do not on their
   own check the definition against Go. That was already so with
   `ExpectedSchema` at the base. The check comes from
   `the_expected_schema_is_go_s_definition_for_every_table_name` and from
   `schema_tests.rs` (against Go's `createTableSQL` text), both of which
   still compare in full. This is not a regression.
