Commit: 0271e8f16c5e91f638d1963c1b68b14dd2598355
Verdict: fail

# Fidelity review, slice P1 (table names, derived names, schema SQL text)

Reviewed commit `0271e8f16c5e91f638d1963c1b68b14dd2598355` against base `53cf1948420b42639f87c771d3ea54f9bb51c5dd`. Go reference: gotoesdev/gotoes `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (`golden/SOURCE`). The commit is a rebase of the handover's `f0297ef`; `git range-diff` shows only the LEDGER/MAPPING context lines moved.

Go test files read: `postgresstore/table_name_test.go`, `table_name_internal_test.go`, `notification_channel_test.go`, `schema_sql_test.go`, `apply_schema_test.go`, and the helper `internal_table_name_test.go`.

## What was run

- `cargo test -p gotoes-postgres --test names_and_schema` (timeout 600 s, separate target directory): 42 passed, 0 failed, 0.04 s. The commit message says 41 tests; 42 run.
- Golden regeneration: in a clean detached worktree of Go `9bdd029` (`git status` empty), the three commands in the header of `golden/gen/postgres_names_gen_test.go.txt`, with `go1.24.7`. Output is byte for byte `golden/postgres_names.json` (`cmp` identical; sha256 `09dca4dd0713ddf189c5feb1d457513951962fb8d4cc995dcced81f8c57db6f9` for both).
- Every Go table case of `TestTableName_*` (except the non-UTF-8 one) is a case in the golden file, where `validation_accepts_what_go_accepts_and_refuses_with_gos_text` compares the whole error text. That is a stricter check than Go's substring checks.
- A Go program printed `strconv.Quote` and `strconv.QuoteRune` for every literal in `go_quote_tests.rs`. All match.

## Go tests and their status

| Go test / case | Status | Rust |
|---|---|---|
| `TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted` / "the default events" | ported | `table_name_tests::an_unquoted_identifier_that_fits_is_accepted`; also golden |
| … / "a leading underscore" | ported | same |
| … / "digits after the first character" | ported | same |
| … / "the longest name whose index names fit 63 bytes" | ported | same |
| … the assertion that `NewWithTable` returns a non-nil store | missing (deferral not recorded) | The constructor does not exist yet, and no `MAPPING.md` row names `New`/`NewWithTable`/`validateConfig` or carries this assertion forward. See finding 1. |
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
| … the assertions that the store is nil and that `NewWithTable` and `ApplySchema` return the same error, before touching the database (all 16 cases) | missing (deferral not fully recorded) | Ported only against `validate_table_name`. The `ApplySchema` row in `MAPPING.md` says "later slices" and has empty notes. It does not say that this comparison is carried forward. The constructor has no row. The deferral is written only in `handover/P1.md`, on another branch. See finding 1. |
| `TestDerivedIdentifiers_AreTheSchemaIndexAndConstraintNames` | ported | `table_name_tests::the_derived_identifiers_are_the_schema_index_and_constraint_names`; golden `derived_identifiers_are_gos_in_gos_order` |
| `TestLongestDerivedIdentifier_IsTheOwnerSchemaTypeSeqDescIndex` | ported | `table_name_tests::the_longest_derived_identifier_is_the_owner_schema_type_seq_desc_index` (all three assertions) |
| `TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex` | not applicable (deferred) | `MAPPING.md` row `postgresstore/schema.sql`, not yet mapped. Needs a database. |
| `TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds` | not applicable (deferred) | `MAPPING.md` row `ApplySchema`, …, not yet mapped. Needs a database. |
| `TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged` | not applicable (deferred) | same |
| `TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds` | not applicable (deferred) | same |
| `TestApplySchema_GivenATableOfTheOldSQLFileShape_WhenApplied_ThenItFailsNamingOwnerAndStartNamesEveryDifference` | not applicable (deferred) | same |
| `TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | missing (deferral not recorded) | Needs a database and the append. No `MAPPING.md` row names `notifyCommitted` or this test. The P1 row covers only `notificationChannel`. See finding 2. |
| `TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified` | missing (deferral not recorded) | same |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence` | missing (deferral not recorded) | same |
| `TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder` | missing (deferral not recorded) | same |
| `internalTestTableName` (helper, not a test) | not applicable (deferred) | `MAPPING.md` row `internalTestTableName`, not yet mapped |

These have no Go test, but Go code supports them, and the golden or a hand-written test checks them: `createTableSQL` (byte for byte on 163 names, plus `schema_tests.rs`), `notificationChannel` (golden, `the_notification_channel_is_the_table_name`), `maxIdentifierBytes`, `describeByte` (all 256 values), `%q` (417 names).

## Findings

1. **The constructor/ApplySchema half of `TestTableName_*` is deferred without a `MAPPING.md` row.** Both Go tests reach the check through `NewWithTable`, and the refusal test through `ApplySchema` too. They assert `store == nil` and `constructErr.Error() == applyErr.Error()`. Rust checks only `validate_table_name`. Deferring this is reasonable, because neither entry point exists yet. But `MAPPING.md` must record it. Fix: add a row for `New`/`NewWithTable` (and `validateConfig`) as not yet mapped, and in that row and the `ApplySchema` row, name the `TestTableName_*` assertions (non-nil store on acceptance; nil store and the same error from both entry points on refusal) as carried to those slices. `TestConstructors_ValidateInputOnce` (`validate_test.go`) has the same table-name cases ("Events", 32 and 33 bytes) and should go with them.
2. **`notification_channel_test.go`'s four tests and `notifyCommitted` are not in `MAPPING.md`.** P1 ports part of `notification_channel.go`. The rest of that file (`notifyCommitted`: one `pg_notify` per batch carrying the highest sequence, sent after commit, failure logged at Warn) and its four database tests have no row. Fix: add a not-yet-mapped row for `notifyCommitted` with the append slice (E2) that names the four tests.
3. No Rust test asserts behaviour that Go does not support. `each_refusal_is_its_own_error_value` checks the Rust-only `TableNameError` variants, which the proposed `MAPPING.md` row approves. `the_function_does_not_check_the_name_it_is_given` matches Go's `createTableSQL`, which does no validation. Every `go_quote_tests.rs` literal was checked against Go's `strconv`.
4. For information, not a fidelity failure: `MAPPING.md` records that `go_quote` follows Rust's Unicode 17 tables while Go 1.24 uses Unicode 15, so the two differ on 10,615 code points. The golden has none of them, so no test shows the difference.

Verdict is fail only because of findings 1 and 2. Both are fixed by adding `MAPPING.md` rows. No test code needs to change. Everything ported is complete and at least as strict as Go.
