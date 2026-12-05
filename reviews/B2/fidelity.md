Commit: 35cdca3c960741f5a65c2c35bd05b9376bb94dc9
Verdict: pass

# Fidelity review, slice B2 (second round)

Re-check on `35cdca3`: `git diff 8945e0f 35cdca3` changes one line of `TIDY.md` and nothing else. That line is B1 item 13, which now says the item was done by the `refactor:` commit e351026. No test, source or MAPPING.md line changed, so the second-round review below still holds.

Second round, on `8945e0f`. The first round was on `ab97cde13d290bf0a989d1f87fbe44603be49126` and failed with two findings. `git diff ab97cde 8945e0f` resolves both. Each finding below says how.

- **Finding 1 (`assert.Same` not ported): resolved.** `crates/gotoes/src/error/go_types_tests.rs` now has `given_an_error_held_directly_once_or_twice_then_detail_lends_that_value`. Its comment names the three Go tests. Using `std::ptr::eq`, it checks that `detail()` lends the held `EventAlreadyExists` itself: directly (seq 100, Go's input), through `BackoffError::Stream`, and through `SnapshotError::Store(BackoffError::Stream(..))`. A negative check shows that an equal copy is not accepted. It also checks that an `IdempotencyConflict`'s `detail()` lends itself (seq 42, `SchemaTypeDiffers`, Go's inputs). The rows below marked weakened or missing for this finding are now ported.
- **Finding 2 (pointer cases not recorded): resolved.** The MAPPING tests row (area A, B2) now records that the "direct pointer" and "wrapped pointer" cases have no Rust form, because an error type has no value and pointer forms in Rust. It also says where `assert.Same` went (`std::ptr::eq` on `detail()`). These cases are now not applicable, with a recorded reason.

Other changes in `ab97cde..8945e0f` were checked:
- The client's `Refusal::conflict_reason` now reads a known reason from the body whatever the sequence. This is closer to Go's client, which keeps the reason it is sent, and it is recorded in the MAPPING `Refusal` row. It is tested in `details.rs` `given_a_conflict_whose_detail_cannot_be_held_then_only_a_known_reason_is_given`. The assertion `conflict_reason() == None` was removed from the table of bodies that give no detail. That table now has a case with a sequence below 0 and a known reason, which gives a reason, so the removal follows the recorded rule and is not a loosening.
- New tests in `crates/gotoes-client/src/unsupported_query/tests.rs` check each `UnsupportedQuery` text and its `NotSupported` detail. The texts are this port's own: Go's `eventclient` uses other operation names. The file says there is no Go test.
- The memory store `Error` match arms now list every variant instead of `_`. No behaviour changed.

The tables below give the state at `8945e0f`. The first round's text is kept, with the status changed where a finding was resolved.


Base `758acdb`. Slice diff: `git diff 758acdb ab97cde -- . ':!reviews/D1b' ':!crates/gotoes-projection/src'`. Go reference `/home/user/gotoes` at `d9c89c7`.

Rust test files read: `crates/gotoes/src/error/go_types_tests.rs` (GT), `crates/gotoes-memorystore/src/error/tests.rs` (MS), `crates/gotoes-client/tests/client/details.rs`, `crates/gotoes-server/src/routes/error_body_detail_tests.rs`, `crates/gotoes-server/tests/errors/*.rs`, and the existing tests this slice edited (memory store append, query and trait tests, `event/builder_tests.rs`, public API tests). The edits to existing tests are mechanical (struct variants changed to the held `gotoes` types, `EventMetadata::new(..).with_origin(..)`); no assertion was removed or loosened.

## First-round findings (both resolved at `8945e0f`)

1. **Weakened: `assert.Same` (the helper returns the error it found, not a copy) is not ported.** Go asserts pointer identity in `TestIsEventAlreadyExists/with ErrEventAlreadyExists`, in `TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields`, and as the whole point of `TestIsEventAlreadyExists_GivenAWrappedPointer_WhenClassified_ThenReturnsThatSamePointer`. The Rust form of this is that `detail()` lends a reference to the held value. MAPPING.md (area A, B2, the `detail` row) says "Borrowed, so nothing is cloned". Every Rust test puts `error.clone()` into the wrapper and compares `detail()` with `&error` by `PartialEq`. A `detail()` that returned a reference to some other equal value would pass. Rust can state the Go assertion: `std::ptr::eq` between the reference in `detail()` and the value held in the wrapper (for example `&once` matched to `BackoffError::Stream(inner)`), through zero, one and two wrappers. No MAPPING row records the identity check as having no Rust form.

2. **Missing (no recorded reason): the "direct pointer" and "wrapped pointer" cases of both tables in `errors_classify_test.go`.** The comment in GT says "the nil, pointer and joined cases have no Rust form". The MAPPING row for these tests (area A, B2, row "`errors_test.go`, `errors_classify_test.go`, `replica_behind_error_test.go`") records only "joined with an unrelated error" and the nil cases. The pointer cases do look like they have no Rust form, because Rust has no value/pointer split for an error type. But that reason has to be a MAPPING row, and none says it. Fix: add the pointer cases to that row's notes. With finding 1 fixed, the identity part is checked anyway.

## Table of Go tests

### `errors_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestErrEventAlreadyExists` / error message | ported | GT `given_an_existing_event_then_the_text_names_its_sequence_or_0_for_none`; MS `given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0` |
| `TestErrEventAlreadyExists` / zero sequence | ported (0 as `None`) | same two tests |
| `TestErrEventAlreadyExists` / negative sequence | not applicable | MAPPING area M, memory store errors' tests row: "the negative case has no `Seq` form" (decision 25) |
| `TestIsEventAlreadyExists` / with ErrEventAlreadyExists | ported (finding 1 resolved) | MS `given_each_error_then_exactly_its_own_classification_answers_true`; GT `given_an_existing_event_then_its_kind_sequence_and_detail_are_its_own`; `assert.Same`: GT `given_an_error_held_directly_once_or_twice_then_detail_lends_that_value` (seq 100) |
| `TestIsEventAlreadyExists` / with different error type | ported | MS (`EventNotFound` is not `is_event_already_exists`); GT `given_another_error_wrapped_then_it_has_no_existing_event_detail` |
| `TestIsEventAlreadyExists` / with nil error | not applicable | MAPPING area A, B2, `detail` row and tests row: the nil cases have no Rust form |
| `TestErrIdempotencyConflict_GivenASequenceAndReason_WhenFormatted_ThenDescribesTheConflict` | ported | GT `given_a_conflict_then_the_text_names_the_sequence_and_reason_and_both_are_read_back`; MS `given_a_conflict_then_the_text_names_its_sequence_and_reason` |
| `TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields` | ported (finding 1 resolved) | GT `given_a_conflict_then_the_text_names_the_sequence_and_reason_and_both_are_read_back`; MS classification test; `assert.Same`: GT `given_an_error_held_directly_once_or_twice_then_detail_lends_that_value` (seq 42, `SchemaTypeDiffers`) |
| `TestErrEventEvicted` / error message | ported | GT `given_an_evicted_event_then_the_text_names_it_and_the_oldest` |
| `TestErrEventEvicted` / zero sequences, negative sequences | not applicable | MAPPING area A, B2, `EventEvicted` row (decision 25) |
| `TestErrorConstants` / ErrStreamClosed | ported (before this slice) | `crates/gotoes-memorystore/src/lifecycle/tests.rs:121` (`stream closed`); MS `given_a_sentinel_then_it_has_no_detail_and_holds_nothing`; MAPPING area A row 83 (sentinels are store unit variants) |

### `errors_classify_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestIsEventAlreadyExists_Given...` / direct value | ported | GT `given_an_existing_event_directly_once_or_twice_wrapped_then_its_detail_and_sequence_are_read` |
| / direct pointer | not applicable (finding 2 resolved) | MAPPING area A, B2, tests row: no value and pointer forms in Rust |
| / wrapped value | ported | same GT test (`BackoffError::Stream`) |
| / wrapped pointer | not applicable (finding 2 resolved) | MAPPING area A, B2, tests row |
| / twice wrapped value | ported | same GT test (`SnapshotError::Store(BackoffError::Stream(..))`) |
| / joined with an unrelated error | not applicable | MAPPING area A, B2, tests row (`errors.Join`) |
| / unrelated error | ported | GT `given_another_error_wrapped_then_it_has_no_existing_event_detail` (`RetriesExceeded`) |
| / the other idempotency error | ported | same GT test; MS classification test |
| / nil error, typed nil pointer, wrapped typed nil pointer | not applicable | MAPPING area A, B2, tests row and `detail` row (nil cases) |
| `TestIsIdempotencyConflict_Given...` / direct value, wrapped value, twice wrapped value (sequence and reason) | ported | GT `given_a_conflict_directly_once_or_twice_wrapped_then_its_detail_and_reason_are_read` |
| / direct pointer, wrapped pointer | not applicable (finding 2 resolved) | MAPPING area A, B2, tests row |
| / joined with an unrelated error | not applicable | MAPPING tests row |
| / unrelated error | ported | same GT test (`SnapshotError::Build`: no detail, no reason) |
| / the other idempotency error | ported | same GT test (`Stream(EventAlreadyExists)`: no reason); MS `!exists.is_idempotency_conflict()` |
| / nil error, typed nil pointer, wrapped typed nil pointer | not applicable | MAPPING (nil cases) |
| `TestIsEventAlreadyExists_GivenAWrappedPointer_WhenClassified_ThenReturnsThatSamePointer` | ported (finding 1 resolved) | GT `given_an_error_held_directly_once_or_twice_then_detail_lends_that_value` (`std::ptr::eq` through one and two wrappers) |

### `errors_single_answer_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestIdempotencyErrorsAreClassifiedOnlyByTheRootHelpers` | not applicable | MAPPING area A, B2, row "`errors_single_answer_test.go`" → none, with reason |

### `replica_behind_error_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestReplicaBehindError_GivenAMissedRead_...IsErrReplicaBehind` | ported | GT `given_a_replica_behind_then_the_text_names_the_endpoint_and_both_sequences` (text, kind) and `given_a_wrapped_read_error_then_its_detail_is_the_held_one` (through `BackoffError::Stream`: kind, held text, detail); an unrelated error is not `is_replica_behind` in `crates/gotoes/src/error/tests.rs:63`. The "read: " prefix is `fmt.Errorf`'s; Rust wrappers are transparent (decision 43), so the held text is compared |
| `TestSequenceNotCommittedError_GivenASequenceAboveTheHighest_...` | ported | GT `given_a_sequence_above_the_highest_then_the_text_names_both` (text, kind, not replica behind); through a wrapper: MS `given_a_variant_holding_one_of_gos_types_then_its_detail_is_the_held_one` (`Error::SequenceNotCommitted`: held text, kind, detail) |

### `internal/eventclient/client.go:91-98` (no Go test in scope)

Ported in `crates/gotoes-client/tests/client/details.rs` (sequence and reason of a 409 conflict read back as `IdempotencyConflict`). `TestClientAddEvent_GivenAConflictingRetry_...` (`idempotency_test.go`) was already ported in `crates/gotoes-client/tests/client/append.rs:272` and this slice does not change it.

## Rust tests that assert behaviour no Go test or Go source supports

None of these fails the review. Each comes from `PROTOCOL.md` or a recorded MAPPING decision. They are listed because the brief asks for them.

- `details.rs` `given_a_value_the_type_cannot_hold_then_there_is_no_detail_and_the_kind_stays` and `given_a_conflict_with_another_reason_then_its_sequence_is_still_given`: for a negative sequence or a reason other than Go's two, there is no `detail` and no `conflict_reason`. Go's client keeps any `int64` and any reason text. This divergence is recorded in MAPPING area B (`Refusal` row) and sent to the founder (`TIDY.md`, "2026-12-05, slice B2").
- `details.rs` and `append.rs`: a 409 `event_already_exists` comes back as `EventAlreadyExists`. Go's client turns every 409 into `ErrIdempotencyConflict`. This is recorded in MAPPING area B (crate intro, line 864) as the protocol's answer.
- `error_body_detail_tests.rs`: the fields of the four kinds on the wire, `EventEvicted` answered `internal`, and `given_a_detail_of_another_kind_then_no_field_is_taken_from_it_and_it_is_internal` (`kind()` and `detail()` disagree). Go has no server of this protocol. The first two follow `PROTOCOL.md` section 10 and the MAPPING `EventEvicted` row. The rule for a kind and detail that disagree is this port's own; no Go source or MAPPING row states it, only the `detail` row's statement that the two agree.
- GT `given_any_of_the_types_then_it_has_no_source_and_no_batch_position`: matches Go's source (no `Unwrap` on these types; Go has no position).

## Result

Every Go test and table case in scope is ported, or is not applicable with a reason in a MAPPING.md row. Nothing is missing or weakened.
