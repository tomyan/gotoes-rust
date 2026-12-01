Commit: 98dde751cddbef9b0c12e02ed2855e081be662cb
Verdict: pass

# Fidelity review, slice P1 (table names, derived names, schema SQL text)

Reviewed commit `98dde751cddbef9b0c12e02ed2855e081be662cb`. This is the second review. The first, at `0271e8f16c5e91f638d1963c1b68b14dd2598355` (base `53cf1948420b42639f87c771d3ea54f9bb51c5dd`), failed on two missing `MAPPING.md` rows. `98dde75` changes only `MAPPING.md` (three rows) and the header comment of `go_quote_tests.rs`; the code, the tests and the golden files are unchanged. Go reference: gotoesdev/gotoes `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (`golden/SOURCE`). `0271e8f` is a rebase of the handover's `f0297ef`; `git range-diff` shows only the LEDGER/MAPPING context lines moved.

Go test files read: `postgresstore/table_name_test.go`, `table_name_internal_test.go`, `notification_channel_test.go`, `schema_sql_test.go`, `apply_schema_test.go`, and the helper `internal_table_name_test.go`.

## What was run

- `cargo test -p gotoes-postgres --test names_and_schema` (timeout 600 s, separate target directory), at `0271e8f` and again at `98dde75`: 42 passed, 0 failed, 0.04 s. The commit message says 41 tests; 42 run.
- Golden regeneration: in a clean detached worktree of Go `9bdd029` (`git status` empty), the three commands in the header of `golden/gen/postgres_names_gen_test.go.txt`, with `go1.24.7`. Output is byte for byte `golden/postgres_names.json` (the file and its generator are unchanged between `0271e8f` and `98dde75`) (`cmp` identical; sha256 `09dca4dd0713ddf189c5feb1d457513951962fb8d4cc995dcced81f8c57db6f9` for both).
- Every Go table case of `TestTableName_*` (except the non-UTF-8 one) is a case in the golden file, where `validation_accepts_what_go_accepts_and_refuses_with_gos_text` compares the whole error text. That is a stricter check than Go's substring checks.
- A Go program printed `strconv.Quote` and `strconv.QuoteRune` for every literal in `go_quote_tests.rs`. All match.

## Go tests and their status

| Go test / case | Status | Rust |
|---|---|---|
| `TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted` / "the default events" | ported | `table_name_tests::an_unquoted_identifier_that_fits_is_accepted`; also golden |
| … / "a leading underscore" | ported | same |
| … / "digits after the first character" | ported | same |
| … / "the longest name whose index names fit 63 bytes" | ported | same |
| … the assertion that `NewWithTable` returns a non-nil store | not applicable (deferred) | `MAPPING.md` row `New`, `NewWithTable`, `validateConfig`, not yet mapped, names the constructor half of `TestTableName_*`. |
| `TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_IsRefusedByTheConstructorAndApplySchema` / "upper case" | ported | `table_name_tests::a_name_that_is_not_an_unquoted_identifier_is_refused`; full text in golden |
| … / "upper case after the first character" | ported | same |
| … / "a hyphen" | ported | same |
| … / "a space" | ported | same |
| … / "a double quote" | ported | same |
| … / "a semicolon" | ported | same |
| … / "a dot" | ported | same |
| … / "a leading digit" | ported | `table_name_tests::a_name_with_a_leading_digit_or_no_bytes_or_a_byte_outside_ascii_is_refused` |
| … / "empty" | ported | same |
| … / "non-ASCII, named by its first byte" | ported | same |
| … / "non-ASCII first" | ported | same |
| … / "not UTF-8, the table named in Go-quoted form" | not applicable | `MAPPING.md` row "a table name that is not UTF-8", left out: a `&str` cannot hold it. `describe_byte(0xff)` = "the byte 0xff" is still checked (`every_byte_value_is_described_as_go_describes_it`). |
| … / "a literal U+FFFD …" | ported | `a_name_with_a_leading_digit_or_no_bytes_or_a_byte_outside_ascii_is_refused` |
| … / "one byte over the index-name boundary" (33) | ported | `table_name_tests::a_name_whose_longest_index_name_is_over_63_bytes_is_refused` |
| … / "63 bytes, which fits but whose index names do not" | ported | same |
| … / "64 bytes, over the limit by itself" | ported | same |
| … the assertions that the store is nil and that `NewWithTable` and `ApplySchema` return the same error, before touching the database (all 16 cases) | not applicable (deferred) | The rule itself is ported against `validate_table_name`. The entry-point half is owed by two `MAPPING.md` rows: the `ApplySchema` row ("refuses each name `validateTableName` refuses, with the same error") and the `New`, `NewWithTable`, `validateConfig` row ("no store and the error `validateTableName` returns"). Together they cover the same-error comparison. |
| `TestDerivedIdentifiers_AreTheSchemaIndexAndConstraintNames` | ported | `table_name_tests::the_derived_identifiers_are_the_schema_index_and_constraint_names`; golden `derived_identifiers_are_gos_in_gos_order` |
| `TestLongestDerivedIdentifier_IsTheOwnerSchemaTypeSeqDescIndex` | ported | `table_name_tests::the_longest_derived_identifier_is_the_owner_schema_type_seq_desc_index` (all three assertions) |
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex` | not applicable (deferred) | `MAPPING.md` row `postgresstore/schema.sql`, not yet mapped. Needs a database. |
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | not applicable (deferred) | `MAPPING.md` row `ApplySchema`, …, not yet mapped. Needs a database. |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | not applicable (deferred) | same |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds` | not applicable (deferred) | same |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_WhenApplied_ThenItFailsNamingOwnerAndStartNamesEveryDifference` | not applicable (deferred) | same |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | not applicable (deferred) | `MAPPING.md` row `notifyCommitted`, not yet mapped, slice E2: names this test as `TestAddEvent_*Notified`. Needs a database. |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | not applicable (deferred) | `notifyCommitted` row, as `TestAppendEventFromSnapshot_*Notified` |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | not applicable (deferred) | `notifyCommitted` row, one of "the two `TestAddEventBatch_*` tests" |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | not applicable (deferred) | `notifyCommitted` row, one of "the two `TestAddEventBatch_*` tests" |
| `internalTestTableName` (helper, not a test) | not applicable (deferred) | `MAPPING.md` row `internalTestTableName`, not yet mapped |

These have no Go test, but Go code supports them, and the golden or a hand-written test checks them: `createTableSQL` (byte for byte on 163 names, plus `schema_tests.rs`), `notificationChannel` (golden, `the_notification_channel_is_the_table_name`), `maxIdentifierBytes`, `describeByte` (all 256 values), `%q` (417 names).

Also owed by the new constructor row, and outside this slice's files: `TestConstructors_ValidateInputOnce` (`validate_test.go`). Its table-name cases ("Events", 32 and 33 bytes) are checked here against `validate_table_name` and the golden file.

## Findings

1. Resolved at `98dde75`. The constructor and `ApplySchema` halves of `TestTableName_*` are now owed by the `ApplySchema` row and by the new `New`, `NewWithTable`, `validateConfig` row. The new row also names `TestConstructors_ValidateInputOnce`. I checked the names against Go `9bdd029`: `TestTableName_*` matches exactly the two tests in `table_name_test.go`, and `TestConstructors_ValidateInputOnce` exists in `validate_test.go`.
2. Resolved at `98dde75`. The new `notifyCommitted` row (slice E2) names the four tests of `notification_channel_test.go`. Each name pattern matches exactly one test, except "the two `TestAddEventBatch_*` tests", which matches the file's two `TestAddEventBatch_` tests. The file has no other tests.
3. No Rust test asserts behaviour that Go does not support. `each_refusal_is_its_own_error_value` checks the Rust-only `TableNameError` variants, which the proposed `MAPPING.md` row approves. `the_function_does_not_check_the_name_it_is_given` matches Go's `createTableSQL`, which does no validation. In the first review I checked every `go_quote_tests.rs` literal against Go 1.24.7 `strconv.Quote`/`QuoteRune`; all matched. The rewritten header comment says the non-golden texts are what Go 1.24 returns, which is accurate.
4. For information, not a fidelity failure: `MAPPING.md` records that `go_quote` follows Rust's Unicode 17 tables while Go 1.24 uses Unicode 15, so the two differ on 10,615 code points. The golden has none of them, so no test shows the difference.
5. Minor: the commit message of `0271e8f` says 41 tests; 42 run.

Nothing is missing or weakened. Every Go test case is either ported (as strictly as Go or more) or named in a `MAPPING.md` row as left out or owed by a later slice.
