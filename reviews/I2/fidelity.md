Commit: 48b999dc15c681b47ac8533778363836be213fd5
Verdict: pass

# Fidelity review, slice I2 (`gotoes-protocol`, the idiom pass)

Confirm pass at `48b999d` (the merge of origin/main `f77c894`, founder decision 31): `git diff --stat 2699202 48b999d` adds one line to `PLAN.md` and changes nothing else; `54c85bf..2699202` changes `reviews/I2/` only. No code or test changed, so the verdict holds.

Confirm pass at `54c85bf` (the merge of origin/main `458d056`, slice I5b): `git diff d20d1be 54c85bf -- crates/gotoes-protocol` is empty. The merge does not touch `crates/gotoes`, `crates/gotoes-server`, the Cargo files or any `gotoes_protocol` row in MAPPING.md. `cargo test -p gotoes-protocol` passes: 127 tests and 6 doctests. The verdict holds.

Confirm pass at `d20d1be`: `git diff --stat 1f23ccc d20d1be` changes only `TIDY.md` (one line, the wording of item 6) and `reviews/I2/`. No code or test changed, so the verdict holds.

## Confirm pass at `1f23ccc`

`git diff --stat d8e4044 1f23ccc` changes `TIDY.md` and `reviews/I2/` only (`adversary.md`, `cold.md`, `fidelity.md`). No code or test changed, so the tests are the same as at `d8e4044` and the verdict below holds. The new `TIDY.md` items 6 and 7 record the adversary's capped survivor wn7 and the `scripts/review-check` gap. wn7 is about how a known `IdempotencyConflictReason` is padded, which only this port has. No Go test or PROTOCOL.md rule covers it, so it does not change the fidelity verdict.

## Confirm pass at `d8e4044`

Reviewed `git diff 57f94e3 d8e4044` (commits `984b5b2`, `2a61660`, `98541e3`, `d8e4044`). In `crates/gotoes-protocol` the diff only adds lines to test files: no test, case or assertion was removed or loosened. `cargo test -p gotoes-protocol` at `d8e4044`: 127 tests and 6 doctests pass.

| Change | Status | Test |
|---|---|---|
| `impl Display for ErrorKind` (writes `name()` through `Formatter::pad`; MAPPING row "§10 table of kinds") | tested | `error::tests::given_the_table_of_section_10_then_each_kind_has_its_name_and_status` (now also `to_string() == name` for all 20 kinds); `error::tests::given_a_width_then_the_kind_s_name_is_padded` (width, fill/alignment and precision, known and `Unknown`) |
| `WireName` writes unknown text through `Formatter::pad` (MAPPING row for `WireName`) | tested | `wire_name::tests::given_a_width_then_known_and_other_names_are_padded_alike`; the unformatted text is unchanged (`[starting]`), and every earlier `to_string()` assertion still passes |
| Added cases | asserts more | `given_a_kind_the_table_does_not_hold...` adds statuses 200, 204 and 302; `given_any_other_text_then_it_is_kept_as_other` adds `hole-open`, `reader-failing` and `Hole_Open`; `health::tests::given_a_store_s_health_with_offsets_then_the_response_keeps_them` (the conversion copies the times with their offsets, and the existing test checks that encoding writes UTC) |

None of the new assertions goes beyond Go, PROTOCOL.md or an approved MAPPING row. Padding comes from the MAPPING rows above. Keeping the offset follows from `From<&Health>` copying the time, which the "§9 health" row says it does. Sections 1 to 4 below are from the first round at `57f94e3` and still hold at `d8e4044`.


Base `ba372f0`, reviewed commit `57f94e3`. Go reference `gotoesdev/gotoes` at `d9c89c7`; protocol reference `PROTOCOL.md` at gotoes-meta `095fe02`.

How this was checked: `git diff ba372f0 57f94e3 -- crates/gotoes-protocol`, test by test; the list of `#[test]` functions at both commits compared by name; `cargo test -p gotoes-protocol` run at `57f94e3` (124 tests and 6 doctests, all pass). The working tree was at `57f94e3` and clean.

## 1. Tests the crate had at the base

All 108 test functions at the base still exist at `57f94e3` under the same name except one that was renamed and split, and one that moved file. None was deleted. The table lists every test the slice changed, with what it asserts now compared with the base. Tests the slice did not touch are left out: their assertions are byte for byte the same.

| Base test (file) | Status | Rust test at `57f94e3` | Notes |
|---|---|---|---|
| `given_a_response_then_seq_decodes` (append/response_tests) | ported | same name | Each row now compared with `AppendResponse { seq: Seq }` and also with `From<Seq>`: asserts more. |
| `given_a_response_then_it_encodes_as_seq_alone` | ported | same name | Same JSON compared exactly. |
| `given_a_response_of_another_shape_or_out_of_range_then_it_is_refused_by_field` (`RESPONSE_REFUSALS`) | ported | same name | Every base row kept with the same exact message; `1e0` and `7E0` added (decision 8). |
| `given_a_response_with_a_field_the_protocol_does_not_define_then_it_is_ignored` | ported | same name | Same inputs, same value. |
| `given_a_response_with_a_field_written_twice_then_the_last_value_counts` (append) | ported | same name | `seq.get()` compared with the same integers. |
| `given_a_response_then_seqs_decode_and_encode_in_order` (batch/tests) | ported | same name | Same values, same encoding; `From<Vec<Seq>>` checked too. |
| `given_a_response_of_another_shape_then_it_is_refused_by_field` (batch `RESPONSE_REFUSALS`) | ported | same name | Every base row kept; `[7.0]` and `[1,1e0]` added (decision 8). |
| `given_a_response_with_a_field_written_twice_then_the_last_value_counts` (batch) | ported | same name | Same values, same two refusal messages. |
| `given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` (batch/tests) | ported | same name, now in `seq_ref/tests.rs` | Same body, same indices `-1` and `i64::MIN`, same position and problem; goes through `CheckedBatch::try_from` in place of `validate_seq_refs`. |
| every test in `error/decode_tests.rs` | ported | same names | Status passed as `StatusCode` through `code(u16)`; inputs, messages and expected kinds unchanged. `reason` compared as `WireName::from(PayloadDiffers)`, which is equal only to the decoded text `payload differs`. |
| `given_body_too_large_with_another_status_then_the_kind_decides` | ported | same name | `status() == 413` kept (`StatusCode: PartialEq<u16>`). |
| `given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes` | ported | same name | `Unknown { status: code(502), kind: "" }` compared exactly. |
| every test in `error/tests.rs` (table, each kind, unknown kind, empty fields, ignored fields, empty message) | ported | same names | Same rows, same statuses (all seven "other" statuses kept), same exact encodings. |
| `given_the_reasons_then_they_are_go_s_text` | ported | same name | The base asserted the two constants' text and decoded one reason. It now decodes both of Go's reasons (`internal/store/idempotency.go`: `schema type differs`, `payload differs`) to the known variant and checks the encoding writes the same text back: asserts more. The constants are gone by decision 12 (row "§10 table of kinds"). |
| `given_extra_fields_that_are_null_or_empty_text_then_null_is_absent_and_empty_text_is_kept` | ported | same name | Empty `reason` compared with `read(String::new())`, the "other" text `""`. |
| `given_a_decode_error_then_it_is_an_error_with_no_source` | ported | same name | Adds `kind() == Other`. |
| every test in `health/tests.rs` | ported | same names | `state`/`condition` compared as `WireName`. Known names compared with `WireName::from(..)`; unknown names (`starting`, `disk_full`, `""`) checked as `known() == None` and the exact text. `given_a_state_or_condition_go_does_not_define...` also checks the unknown state encodes back as sent: asserts more. |
| `given_sections_2_and_11_then_each_constant_is_the_number_written_there` (limits) | ported | same name | Unchanged. |
| `given_sections_9_and_11_then_each_time_limit_is_the_number_written_there` | ported, two assertions not applicable | same name | 5000 ms, 60000 ms, 15 s kept. `MAX_LIVE_CONNECTION` (5 min) and `FRAME_WRITE_TIMEOUT` (15 s) are removed by founder decision 13; MAPPING row "§2 sequences; §11 limits" records it. |
| `given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped` | ported | same name | All nine base rows kept in `Duration` form (0, 1, 4999, 5000, 5001, 59999, 60000, 60001 ms, `u64::MAX` ms); nanosecond edges and `Duration::MAX` added. |
| every test in `seq_ref/tests.rs` | ported | same names | Same batches, same expected `position` and `problem`. Each `validate_seq_refs() == Ok(())` became `passes(..)`, which also checks every checked event's aggregate ID and its references as `SeqRefMarker` (same marker, same index, `start`/`end` 0), borrowed and owned: asserts more. One passing case added (`[(A,2),(B,1),(C,0)]`). Range constants now `gotoes::MIN_SEQ_REF_MARKER`/`MAX_SEQ_REF_MARKER` (decision 12) with the same values asserted. |
| `given_the_batch_example_then_its_references_pass_the_checks_that_need_no_store` (tests/examples) | ported | same name | `CheckedBatch::try_from` succeeds, and the checked reference holds the same marker and index. |
| `given_the_conflict_examples_then_position_is_present_for_a_batch_only` | ported | same name | Same kinds compared exactly. |
| the round-trip example tests (tests/examples) | ported | same names | Status now compared as `StatusCode`. |
| `given_only_public_items_then_an_append_is_built_encoded_and_decoded` (tests/public_api) | ported | same name | Same encoding. |
| `given_only_public_items_then_a_batch_is_built_checked_encoded_and_decoded` | ported | split: `given_only_public_items_then_a_batch_is_built_encoded_and_decoded`, `given_only_public_items_then_a_batch_is_checked_and_taken_apart` | The check, the round trip and the response round trip are all still asserted. |
| `given_only_public_items_then_a_refused_reference_is_read` | ported | same name, plus `given_only_public_items_then_a_repeated_marker_is_read_through_the_crate_error` | The base built a `MarkerRepeated` error by hand to check `Clone`, `Debug` and no source; the new test gets that error from a real batch (position 2) and checks the same three things. |
| `given_only_public_items_then_a_health_body_is_built_encoded_and_decoded` | ported | same name | Round trip kept; built through `From<&Health>`. |
| `given_only_public_items_then_every_error_kind_is_built_encoded_and_decoded` | ported | same name | Same kinds; made through `ErrorBody::new`. |
| `given_only_public_items_then_a_refused_error_body_is_read` | ported | same name | Adds kind and crate `Error` checks. |
| `given_only_public_items_then_the_limits_are_read` | ported | same name | Same values. |
| `given_only_public_items_then_the_time_limits_are_read` | ported, one assertion not applicable | same name | `MAX_LIVE_CONNECTION` and `FRAME_WRITE_TIMEOUT` removed (decision 13, same MAPPING row). `HEARTBEAT_INTERVAL` is now compared with 15 s directly. |

## 2. Go items behind the slice

| Go test | Status | Rust test | Notes |
|---|---|---|---|
| `TestIdempotencyConflictReason_GivenStoredAndPreparedContent_WhenCompared_ThenClassifiesTheDuplicate` (`internal/store/idempotency_test.go`) | ported (in `gotoes`, unchanged by this slice) | `crates/gotoes/src/idempotency/tests.rs` | The classification belongs to `gotoes`. This crate only reads the two reason texts. They are tested by `error::tests::given_the_reasons_then_they_are_go_s_text`, `wire_name::tests::given_each_reason_go_defines_then_it_is_read_as_known` and `given_any_other_text_then_it_is_kept_as_other`. |
| `TestRandomSeqRefMarker_...` and the four `TestSeqRefMarkers_...` (`internal/store/seq_ref_markers_test.go`) | ported (in `gotoes`, unchanged) | `crates/gotoes/src/seq_ref/markers_tests.rs` | Drawing markers is not in this crate. Its use of `MinSeqRefMarker`/`MaxSeqRefMarker` is tested by `seq_ref::tests::given_the_range_of_section_5_then_the_constants_are_its_ends` and the out-of-range cases (`MIN-1`, `MAX+1`). |
| `internal/health` state and condition names (no Go test file; checked against `golden/health.json`) | ported | `wire_name::tests::given_each_name_go_defines_then_it_is_read_as_known` | 3 states and 14 conditions, the same count as `internal/health/health.go`. Each is read as the known value with the same text. |

## 3. PROTOCOL.md rules and founder decisions

| Rule | Status | Rust test |
|---|---|---|
| Decision 8: `7.0`, `1e0`, `-0` refused as a sequence, in `AppendResponse` | ported | `append::response_tests::given_a_response_of_another_shape_or_out_of_range_then_it_is_refused_by_field` (`7.0`, `1e0`, `7E0`, `-0`) |
| Decision 8, in `BatchResponse` | ported | `batch::tests::given_a_response_of_another_shape_then_it_is_refused_by_field` (`[-0]`, `[7.0]`, `[1,1e0]`) |
| Decision 8, in the sequences of an error body | ported | `error::decode_tests::given_a_sequence_written_as_a_number_that_is_not_an_integer_then_the_body_is_refused` (every sequence field of the four kinds that carry one) |
| §9 / §10 / W12: an unknown `state`, `condition` or `reason` is kept as the text sent and written back | ported | `health::tests::given_a_state_or_condition_go_does_not_define...`, `error::tests::given_a_reason_go_does_not_define_then_it_is_kept_as_the_text_sent`, `wire_name::tests::*`, `public_api::given_only_public_items_then_a_condition_this_crate_does_not_know_is_kept` |
| §5 structural rules (range, repeat, earlier `batch_index`, order, position) | ported | `seq_ref::tests::*` (unchanged cases, now through `CheckedBatch`) |
| §9 wait default and cap | ported | `limits::tests::*` |
| §10 status per kind, now `StatusCode` | ported | `error::tests::given_the_table_of_section_10_then_each_kind_has_its_name_and_status` |
| §2, §4, §5, §9, §10, §11 decoding rules the crate had at the base | ported | unchanged tests, section 1 |

## 4. Rust tests that assert behaviour outside Go and PROTOCOL.md

None of the new assertions goes beyond what Go, PROTOCOL.md, a founder decision or an approved MAPPING row supports:

- `WireName` equality (`given_two_names_then_they_are_equal_exactly_when_their_text_is`): MAPPING row for `WireName`, rows review finding 4.
- `HealthResponse::from(&Health)` / `HealthEntry::from(&HealthReason)`, with times written in UTC: MAPPING row "§9 health", PROTOCOL.md §2 times.
- `ErrorDecodeError::kind() == Other`, `BatchSeqRefError::kind() == InvalidSeqRef`, crate `Error` text and kind (`crate_error::tests`): founder decision 4, MAPPING row "W-4".
- `CheckedEvent::seq_refs` with `start`/`end` 0: MAPPING row for `CheckedBatch`.
- The error-body decision 8 test also refuses `0.0` and `1E2`, which the decision does not name. They fail for the same reason the named three fail (the field must be a JSON integer, and MAPPING's §10 row says so). This is no new behaviour.
- Refusing `-0` differs from Go, whose decoder reads 0. This follows decision 8 and is recorded in MAPPING's §4 row.

## Observations (do not affect the verdict)

1. Resolved at the confirm pass. The first round said that no test checked the 5-minute live-connection limit or the 15-second frame-write timeout of section 11. That was wrong: `crates/gotoes-server/src/settings/tests.rs`, `given_the_defaults_then_they_are_five_minutes_and_fifteen_seconds` (lines 121-122), asserts `DEFAULT_MAX_CONNECTION_DURATION` = 300 s and `DEFAULT_WRITE_TIMEOUT` = 15 s. The two assertions removed from `gotoes-protocol` therefore have their equivalent in `gotoes-server`.
2. TIDY.md "2026-12-04, slice I2" item 4 records an existing difference from Go: `-0` in a request's `marker`/`batch_index` is refused, where Go reads 0. Slice W1 introduced it and this slice does not change it. It is listed here for the founder's wording of decision 8. It is not a test gap.
