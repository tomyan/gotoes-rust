Commit: 7f45a380138ba241a5b80a6cf7eab677f07e8049
Verdict: pass

# Test adversary, slice E2a, confirm check after round 2

This is a confirm check, not a third round, so it adds no new variants. Its
input is the round-2 report at cf8de7c, committed as a408631. Commit
7f45a38 adds tests aimed at the round-2 survivors.

Method: each survivor diff from round 1 and round 2 was applied in a
throwaway worktree at 7f45a38. Then `cargo nextest run -p gotoes-postgres
--no-fail-fast` was run under `timeout 600`, against the run's PostgreSQL
cluster (the nextest setup script `scripts/test-postgres`). The diffs are
the same as in the earlier reports. They and the logs are in the session
scratchpad, `adv2-E2a-tools/` (`confirm.py`, `run3.py`, `confirm.out`).

## Unchanged suite

416 of 416 pass.

## Round-1 survivors

| Variant | Class | Refused by |
|---|---|---|
| v01, primary key read before the code check | (a) | `classify_tests::given_a_closed_connection_when_the_statement_is_sent_then_it_fails_as_the_statement`, `classify_tests::given_data_that_is_not_json_on_a_table_with_no_primary_key_then_it_fails_as_the_statement` |
| p01b, Go's shape of the same fault | (a) | the same two tests |
| v02, after a conflict the loop runs in reverse | (a) | `classify_tests::given_both_keys_of_a_batch_stored_first_when_appended_then_the_first_position_is_reported` |
| p02b, after a conflict the last stored position is kept | (a) | the same test |
| v17, `existing` row compared with `as_written` | (b) | `classify_tests::given_a_stored_reference_sent_again_when_the_statement_finds_it_then_it_conflicts` |
| v28, read after a conflict compared with `as_written` | (b) | `classify_tests::given_a_reference_stored_first_by_another_session_then_it_conflicts` |
| v29, earlier in-batch position compared with `as_written` | (b) | `classify_tests::given_a_stored_reference_sent_again_before_a_repeated_key_then_it_conflicts` |
| v18, `_pkey` suffix in place of the primary key's name | (c) | `classify_tests::given_a_renamed_primary_key_when_a_gap_marker_takes_the_sequence_then_the_retry_succeeds` |

## Round-2 survivors

| Variant | Class | Refused by |
|---|---|---|
| n16, any class-23 code classified like 23505 | (a) | `classify_tests::given_a_check_constraint_that_refuses_the_event_then_it_fails_as_the_statement` |
| n15, a 23505 with no constraint name taken as the primary key's | (c) | `classify_tests::given_a_unique_violation_naming_no_constraint_then_it_is_not_a_taken_sequence` |
| n02, notification as a named statement | (c) | `unnamed_tests::given_an_append_when_it_notifies_then_no_statement_is_prepared` |
| n03, identity sequence read as a named statement | (c) | `unnamed_tests::given_a_first_append_when_it_reads_the_identity_sequence_then_no_statement_is_prepared` |
| n04, primary key read as a named statement | (c) | `unnamed_tests::given_a_taken_sequence_when_the_primary_key_is_read_then_no_statement_is_prepared` |

## Equivalent variants

Round 2 found three variants that no input tells apart from the code as
written: n10 (append parameters declared `varchar`), n19 (sequence-name
parameter declared `varchar`) and n18 (`rows.last()` for a stored event).
They still pass at 7f45a38, as expected, and are not survivors.

## Result

No class (a) or (b) survivor remains, and no class (c) variant passes. The
verdict is pass.
