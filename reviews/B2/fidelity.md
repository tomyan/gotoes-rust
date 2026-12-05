Commit: ab97cde13d290bf0a989d1f87fbe44603be49126
Verdict: fail

# Fidelity review, slice B2

Base `758acdb`. Slice diff: `git diff 758acdb ab97cde -- . ':!reviews/D1b' ':!crates/gotoes-projection/src'`. Go reference `/home/user/gotoes` at `d9c89c7`.

Rust test files read: `crates/gotoes/src/error/go_types_tests.rs` (GT), `crates/gotoes-memorystore/src/error/tests.rs` (MS), `crates/gotoes-client/tests/client/details.rs`, `crates/gotoes-server/src/routes/error_body_detail_tests.rs`, `crates/gotoes-server/tests/errors/*.rs`, and the existing tests this slice edited (memory store append, query and trait tests, `event/builder_tests.rs`, public API tests). The edits to existing tests are mechanical (struct variants changed to the held `gotoes` types, `EventMetadata::new(..).with_origin(..)`); no assertion was removed or loosened.

## Findings that fail the review

1. **Weakened: `assert.Same` (the helper returns the error it found, not a copy) is not ported.** Go asserts pointer identity in `TestIsEventAlreadyExists/with ErrEventAlreadyExists`, in `TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields`, and as the whole point of `TestIsEventAlreadyExists_GivenAWrappedPointer_WhenClassified_ThenReturnsThatSamePointer`. The Rust form of this is that `detail()` lends a reference to the held value. MAPPING.md (area A, B2, the `detail` row) says "Borrowed, so nothing is cloned". Every Rust test puts `error.clone()` into the wrapper and compares `detail()` with `&error` by `PartialEq`. A `detail()` that returned a reference to some other equal value would pass. Rust can state the Go assertion: `std::ptr::eq` between the reference in `detail()` and the value held in the wrapper (for example `&once` matched to `BackoffError::Stream(inner)`), through zero, one and two wrappers. No MAPPING row records the identity check as having no Rust form.

2. **Missing (no recorded reason): the "direct pointer" and "wrapped pointer" cases of both tables in `errors_classify_test.go`.** The comment in GT says "the nil, pointer and joined cases have no Rust form". The MAPPING row for these tests (area A, B2, row "`errors_test.go`, `errors_classify_test.go`, `replica_behind_error_test.go`") records only "joined with an unrelated error" and the nil cases. The pointer cases do look like they have no Rust form, because Rust has no value/pointer split for an error type. But that reason has to be a MAPPING row, and none says it. Fix: add the pointer cases to that row's notes. With finding 1 fixed, the identity part is checked anyway.

## Table of Go tests

### `errors_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestErrEventAlreadyExists` / error message | ported | GT `given_an_existing_event_then_the_text_names_its_sequence_or_0_for_none`; MS `given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0` |
| `TestErrEventAlreadyExists` / zero sequence | ported (0 as `None`) | same two tests |
| `TestErrEventAlreadyExists` / negative sequence | not applicable | MAPPING area M, memory store errors' tests row: "the negative case has no `Seq` form" (decision 25) |
| `TestIsEventAlreadyExists` / with ErrEventAlreadyExists | **weakened** (finding 1) | MS `given_each_error_then_exactly_its_own_classification_answers_true` (seq 100, checks the classification only); GT `given_an_existing_event_then_its_kind_sequence_and_detail_are_its_own` (seq 42, sequence and detail). `assert.Same` is not ported |
| `TestIsEventAlreadyExists` / with different error type | ported | MS (`EventNotFound` is not `is_event_already_exists`); GT `given_another_error_wrapped_then_it_has_no_existing_event_detail` |
| `TestIsEventAlreadyExists` / with nil error | not applicable | MAPPING area A, B2, `detail` row and tests row: the nil cases have no Rust form |
| `TestErrIdempotencyConflict_GivenASequenceAndReason_WhenFormatted_ThenDescribesTheConflict` | ported | GT `given_a_conflict_then_the_text_names_the_sequence_and_reason_and_both_are_read_back`; MS `given_a_conflict_then_the_text_names_its_sequence_and_reason` |
| `TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields` | **weakened** (finding 1) | GT (the same test above: sequence 42, reason `SchemaTypeDiffers`, detail); MS classification test. `assert.Same` is not ported |
| `TestErrEventEvicted` / error message | ported | GT `given_an_evicted_event_then_the_text_names_it_and_the_oldest` |
| `TestErrEventEvicted` / zero sequences, negative sequences | not applicable | MAPPING area A, B2, `EventEvicted` row (decision 25) |
| `TestErrorConstants` / ErrStreamClosed | ported (before this slice) | `crates/gotoes-memorystore/src/lifecycle/tests.rs:121` (`stream closed`); MS `given_a_sentinel_then_it_has_no_detail_and_holds_nothing`; MAPPING area A row 83 (sentinels are store unit variants) |

### `errors_classify_test.go`

| Go test / case | Status | Rust |
|---|---|---|
| `TestIsEventAlreadyExists_Given...` / direct value | ported | GT `given_an_existing_event_directly_once_or_twice_wrapped_then_its_detail_and_sequence_are_read` |
| / direct pointer | **missing** (finding 2: no Rust form, but not recorded) | none |
| / wrapped value | ported | same GT test (`BackoffError::Stream`) |
| / wrapped pointer | **missing** (finding 2) | none |
| / twice wrapped value | ported | same GT test (`SnapshotError::Store(BackoffError::Stream(..))`) |
| / joined with an unrelated error | not applicable | MAPPING area A, B2, tests row (`errors.Join`) |
| / unrelated error | ported | GT `given_another_error_wrapped_then_it_has_no_existing_event_detail` (`RetriesExceeded`) |
| / the other idempotency error | ported | same GT test; MS classification test |
| / nil error, typed nil pointer, wrapped typed nil pointer | not applicable | MAPPING area A, B2, tests row and `detail` row (nil cases) |
| `TestIsIdempotencyConflict_Given...` / direct value, wrapped value, twice wrapped value (sequence and reason) | ported | GT `given_a_conflict_directly_once_or_twice_wrapped_then_its_detail_and_reason_are_read` |
| / direct pointer, wrapped pointer | **missing** (finding 2) | none |
| / joined with an unrelated error | not applicable | MAPPING tests row |
| / unrelated error | ported | same GT test (`SnapshotError::Build`: no detail, no reason) |
| / the other idempotency error | ported | same GT test (`Stream(EventAlreadyExists)`: no reason); MS `!exists.is_idempotency_conflict()` |
| / nil error, typed nil pointer, wrapped typed nil pointer | not applicable | MAPPING (nil cases) |
| `TestIsEventAlreadyExists_GivenAWrappedPointer_WhenClassified_ThenReturnsThatSamePointer` | **missing** (finding 1) | no Rust test checks that `detail()` borrows the held value |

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

## What closes the review

- Add identity assertions (`std::ptr::eq`) that `detail()` lends the held value, directly and through one and two wrappers, citing `TestIsEventAlreadyExists_GivenAWrappedPointer_...`, `TestIsEventAlreadyExists/with ErrEventAlreadyExists` and `TestIsIdempotencyConflict_GivenAConflict_...`.
- Record in the MAPPING tests row (area A, B2) that the "direct pointer" and "wrapped pointer" cases have no Rust form, and why.
