Commit: 756a02ac85cb414495894ba810513bfbe61b61a1
Verdict: pass

# Fidelity review, slice K1 (`gotoes-client`, the requests that are not streams)

Base `8fa936d`. Go reference `gotoesdev/gotoes` at `d9c89c7`; protocol reference `PROTOCOL.md` at gotoes-meta `fa21491`. Round 2: first reviewed at `4099a5f` (pass), then confirmed at `b5feaac`, `3358f31`, `af9a761`, `199ef83` and `13d347d`, reviewed again at `aba12fe` (fail, finding F1) and at `543ed34` (pass, F1 resolved; see "Round 3"). It was then confirmed at `756a02a`, which merges main's `3718020` (slice E4 in `gotoes-postgres`, and a factory commit); `git diff 543ed34 756a02a` is empty for `crates/gotoes-client`, `crates/gotoes`, `crates/gotoes-protocol` and `Cargo.toml`. `3358f31` merges origin/main `ea462d8` (slice M1); `af9a761` merges origin/main `7d85a78` (tidy-T6); `199ef83` merges main's `9dfc22e`, which changes only `FACTORY.md`, `TIDY.md` and `scripts/check` (a clippy stage for `gotoes-postgres` without its default features). None of those three merges changes `crates/gotoes-client`, `crates/gotoes` or `Cargo.toml`. `2522af8` merges main's `e162f16` (slice A8, the store traits of `gotoes`). `13d347d` renames `Client::get_event_by_seq` to `event_by_seq`, A8's name; the rename is the only change in `crates/gotoes-client` (code, doc example, `public-surface.txt`, and four calls in `tests/client/read.rs`). The MAPPING §9 row changes only the name and adds why. The K1 section's intro changes only in tense. The Go-tests row is unchanged. `gotoes-protocol` is unchanged, and `Cargo.toml` adds only the workspace dependency `futures-core`.

`af9a761` changes `gotoes-protocol`, whose decoder tests some rows below rely on. I checked each change:
- The batch response tests moved from `src/batch/tests.rs` to `src/batch/tests/response_tests.rs`. Every removed line reappears there verbatim, apart from the module header and an import.
- `ErrorKind::read` and its constants moved from `src/error_body/kind.rs` to `src/error_body/kind/read.rs`, unchanged.
- `impl Display for ErrorKind` moved from `error_body.rs` to `kind.rs`, unchanged.
- `wire_name::read` now uses `FromStr` in place of the private `KnownName` trait, whose implementations each called `parse`, so its behaviour is the same.
- The test files for error bodies, health and the append response are unchanged. Every `gotoes-protocol` test this report cites exists at `af9a761` and passes.

`cargo test -p gotoes-client -p gotoes-protocol` was run at `af9a761` in the clean tree (CARGO_BUILD_JOBS=4, timeout 900 s), and `cargo test -p gotoes-client` again at `199ef83`, `13d347d`, `aba12fe`, `543ed34` and `756a02a`. All pass; from `aba12fe` on there are 71 integration tests. `gotoes-client` has 79 tests: 69 integration (64 at `4099a5f`), 3 unit, 2 public-API and 5 doc tests. `gotoes-protocol` has 137, in four suites of 115, 4, 12 and 6.

## Round 3: `StoreError::existing_seq` at `aba12fe`, and its fix at `543ed34`

`aba12fe` implements slice A8's `StoreError::existing_seq` on `Refusal` and `Error`. It returns the `sequence` of `event_already_exists` and `idempotency_conflict` when that sequence is 1 or above, and `None` otherwise. The MAPPING §10 rows and `TIDY.md` item 8 record it.

A8 defines `existing_seq` as "Go's `Sequence` of `ErrEventAlreadyExists` and `ErrIdempotencyConflict`, which code generic over a store reads" (`crates/gotoes/src/error/store_error.rs`; MAPPING.md row of `StoreError`). It is therefore the Rust form of the value Go's ported tests read:
- `TestClientAddEvent_GivenAConflictingRetry_...` asserts `require.Equal(t, firstSeq, conflict.Sequence)`.
- Section 4, which replaces Go's expected result for `TestClientAddEvent_GivenAnIdenticalRetry_...`, says a client "returns that sequence together with `ErrEventAlreadyExists`, as the embedded stores do". The embedded stores return it through `existing_seq`.

**Finding F1 (weakened at `aba12fe`, resolved at `543ed34`).** The two ported idempotency tests read the stored sequence only from the wire body (`refusal.body().kind`), never from `existing_seq`, and no other test ties `existing_seq` to the sequence the server sent:
- `errors::given_each_kind_...` asserts `existing_seq() == Some(7)` for both kinds, but every body in its table sends sequence 7.
- `given_a_stored_sequence_below_1_...` and `given_an_error_that_is_not_a_refusal_...` assert only `None`.

So a fixed value passes the whole suite. On an export of `aba12fe` in the scratchpad, I changed `Refusal::existing_seq` to `Seq::try_from(sequence).ok().and(Seq::try_from(7).ok())`: all 71 client integration tests still pass. The repository was not changed.

The Go assertion `conflict.Sequence == firstSeq` is therefore not made on the error a caller of the store traits reads. Before `aba12fe` that error had no such accessor, and the body was the only form, so this was not a finding in rounds 1 and 2.

**Fix.** Assert `existing_seq` in both ported tests, with the sequence each server sends:
- `append::given_a_conflicting_retry_then_the_error_is_a_typed_conflict_with_the_stored_sequence`: `assert_eq!(error.existing_seq(), Some(seq(12345)))`.
- `append::given_an_identical_retry_then_the_error_carries_the_original_sequence`: `assert_eq!(error.existing_seq(), Some(first))`.

Either assertion kills the mutant above. Giving each kind's row in the KINDS table a sequence other than 7 would also tie `existing_seq` to the body, but it would not make the ported tests read what Go reads.

**Resolution at `543ed34`.** `git diff aba12fe 543ed34` changes three places:
- `append::given_an_identical_retry_then_the_error_carries_the_original_sequence` now asserts `error.existing_seq() == Some(first)`.
- `append::given_a_conflicting_retry_then_the_error_is_a_typed_conflict_with_the_stored_sequence` now asserts `error.existing_seq() == Some(seq(12345))`.
- `Refusal`'s doc example reads the stored sequence through `existing_seq`; its doc test is compiled, not run.

Nothing else in `crates/` changes; `TIDY.md` item 10, C2, now names `event_by_seq`. The mutant above, run again on an export of `543ed34`, now fails exactly those two tests, at `append.rs:261` and `append.rs:293`. Both now make Go's `conflict.Sequence == firstSeq` assertion on the error a caller of the store traits reads.

The new tests assert behaviour that Go source or A8's row supports:
- `existing_seq` for the two kinds comes from Go's `client.go:94-97` and A8's row.
- `None` for a sequence of 0 is A8's row: "`None` where Go's `Sequence` is 0".
- `None` for a sequence of −3, and for an `Error::Response`, follow from `Seq` (1 or above) and from the provided default.

## Changes since `4099a5f` (`a79809e`, and the merge `b5feaac`)

- No test was removed, and no assertion was removed or loosened. The ported Go tests in `append.rs` and `read.rs` are unchanged, as are `errors.rs` and the decoder tests of `gotoes-protocol` that this report relies on. The MAPPING row "Go's tests of `internal/eventclient` at `d9c89c7`" is unchanged.
- `append_batch` now takes `&BatchRequest`; the batch tests changed only to pass a reference. Every client call in `batch.rs` and `retry.rs` is now wrapped in `support::Within`, a 5 s deadline, which adds a check and asserts nothing less.
- Added or strengthened:
  - `retry::given_a_response_cut_off_inside_its_body_then_it_is_no_answer_and_is_made_again` now asserts two attempts (round-1 note 1).
  - The base URL table adds `NoHost` (`http://:8080`), `ws`, `ftp`, a bare `?`, and user information written as `<user information>` in the error (round-1 note 3).
  - `health::given_a_state_that_disagrees_with_the_status_then_the_health_is_returned_as_sent` covers 200 with `failed` and 503 with `ok` (round-1 note 4).
  - `health::given_a_400_with_an_error_body_then_it_is_a_refusal`.
  - `batch::given_a_batch_whose_attempt_passes_its_deadline_then_it_is_not_sent_again`.
  - `retry::given_a_response_that_stops_inside_its_body_then_the_attempt_deadline_ends_it`.
  - `retry::given_a_first_attempt_longer_than_the_retry_deadline_then_no_other_attempt_is_made`.
  - `append::given_a_base_url_with_a_path_then_the_route_is_under_it` adds `quote-store//`.
- `prepare_one` uses `gotoes::BatchContext` (the API from `main`) in place of `SeqRefMarkers`. The append request tests and the refusal-before-sending tests are unchanged and pass.

## Go tests (`internal/eventclient`)

The three files hold eight test functions and no table cases. Rust tests use the delivery-quote domain (CLAUDE.md), not Go's literal names.

| Go test | File | Status | Rust test / reason |
|---|---|---|---|
| `TestClient_AddEvent` | `client_test.go` | ported | `append::given_an_event_when_appended_then_the_request_is_section_4s_and_the_sequence_is_returned`. Go asserts no error and `seq > 0`. Rust asserts the exact sequence (12345), the method, the path, the content type and the whole request body. It asserts more than Go. |
| `TestClient_QueryEvents` | `client_test.go` | not applicable | MAPPING.md, row "Go's tests of `internal/eventclient` at `d9c89c7`": the historical query (section 6) is not in this slice. |
| `TestClient_Streaming` | `client_test.go` | not applicable | Same MAPPING row: the live stream (section 7) is not in this slice. |
| `TestClient_WaitForSequence` | `client_test.go` | ported | `read::given_a_visible_sequence_then_the_wait_returns_and_otherwise_it_is_an_error`. 204 gives `Ok(())`. A sequence that is not visible gets 408 `wait_timeout`, which the client returns as `Error::Refused` with kind `Other` and body kind `WaitTimeout`. Go only checks `require.Error`. Rust also asserts both request targets with `timeout_ms=5000`. |
| `TestClientAddEvent_GivenAnIdenticalRetry_WhenAppended_ThenReturnsTheOriginalSequenceAsSuccess` | `idempotency_test.go` | ported, with the protocol's expected result (F1 resolved at `543ed34`) | `append::given_an_identical_retry_then_the_error_carries_the_original_sequence`. Go expects success with the first sequence. The protocol (section 4, decision S4) answers 409 `event_already_exists` with the sequence, and the client returns it "together with `ErrEventAlreadyExists`". Rust asserts `Error::Refused`, status 409, `is_event_already_exists`, and `sequence == first`. The MAPPING row records this difference, and the reference for this slice is the protocol, so this is not a weakening. |
| `TestClientAddEvent_GivenAConflictingRetry_WhenAppended_ThenReturnsATypedConflict` | `idempotency_test.go` | ported (F1 resolved at `543ed34`) | `append::given_a_conflicting_retry_then_the_error_is_a_typed_conflict_with_the_stored_sequence`. Rust asserts a typed conflict with sequence 12345, reason `payload differs` and no position. Go's `conflictSeq == 0` has no counterpart because Rust returns `Result`, so an error carries no sequence. The server's answer is canned, so no first append is made. Go's `firstSeq` is the canned 12345. |
| `TestClientAddEventBatch_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | `unsupported_test.go` | not applicable | MAPPING row: the protocol has the batch route (section 5). It is tested in `batch::*`. |
| `TestClientGetEventBySeq_GivenNoHTTPEndpoint_WhenCalled_ThenReturnsTypedNotSupported` | `unsupported_test.go` | not applicable | MAPPING row: the protocol has the route (section 9). It is tested in `read::*`. |
| `TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption` | `unsupported_test.go` | not applicable | MAPPING row: the query is not in this slice. The protocol carries `from_primary` (section 6). |
| `TestQueryEvents_GivenAtLeastSequence_ThenNextReturnsNotSupportedNamingTheOption` | `unsupported_test.go` | not applicable | MAPPING row: the query is not in this slice. The protocol carries `at_least_sequence` (section 6). |

Missing: none. Weakened: none (F1 resolved at `543ed34`).

## Protocol requirements on a client (sections 2, 3, 4, 5, 9, 10)

"Client" means `crates/gotoes-client/tests/client/`. "Protocol crate" means the unit tests of the `gotoes-protocol` decoder that the client calls unchanged: `AppendResponse`, `BatchResponse`, `HealthResponse` and `ErrorBody::decode` (`src/response.rs`, `src/append.rs`, `src/read.rs`).

| Requirement | Status | Rust tests |
|---|---|---|
| §2 / W4: ignore response fields the protocol does not define | asserted | Client: `read::given_fields_the_protocol_does_not_define_then_they_are_ignored` (event object) and `errors::given_an_append_response_with_fields_..._read_leniently` (append). Protocol crate: `batch/tests/response_tests.rs` `given_a_response_then_seqs_decode_and_encode_in_order` (`served_by`); `health/tests.rs` `given_a_field_the_protocol_does_not_define_then_it_is_ignored`; `error_body/tests.rs` `given_fields_the_kind_does_not_carry_then_they_are_ignored`. |
| §2 / W18: a defined field written twice in a response is read as its last value | asserted | Client: `read::given_fields_written_twice_then_each_is_read_as_its_last_value` (top level, `metadata`, nested `origin`, and an undefined field written twice) and the append leniency test above (`{"seq":7,"seq":9}`). Protocol crate: batch `given_a_response_with_a_field_written_twice_then_the_last_value_counts`, health `given_empty_text_or_a_field_written_twice_then_the_body_decodes`, error body `given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes`. |
| §2 / S5 / W14: refuse a success sequence below 1 or above 2^53 − 1, and accept 2^53 − 1 | asserted | Client: `errors::given_an_append_answered_200_with_a_body_section_2_refuses_...` (0, −1, 2^53); `read::given_an_event_object_section_2_refuses_...` (2^53, 0); `read::given_the_largest_sequence_then_the_event_is_read`; append leniency (2^53 − 1); `batch::given_a_batch_answered_with_a_sequence_section_2_refuses_...` (0). Protocol crate: batch `given_a_sequence_out_of_range_at_any_position_...` (above the maximum). Error-body sequences are not bounded: protocol crate `given_a_sequence_out_of_the_success_range_in_an_error_body_then_it_is_kept`. |
| §2 / W19: refuse `7.0`, `1e0` and `-0` in integer fields of a response | asserted | Client: append (`7.0`, `1e0`, `-0`); event object (`12346.0`, `1.2346e4`, `-0`); batch (`12347.0`); error body (`sequence: 7.0` gives `Error::Response`). Protocol crate: batch `seqs` (`-0`, `7.0`, `1e0`); error body `given_a_sequence_written_as_a_number_that_is_not_an_integer_...` and `given_a_position_written_7_0_1e0_or_minus_0_...`. |
| §3: `Authorization` sent on every request when set, and not sent when unset | asserted | `append::given_an_authorization_value_then_it_is_sent_and_without_one_none_is` and `health::given_an_authorization_value_then_health_sends_it_too`. Every route builds its request in `exchange::http_request`. |
| §3: 401 `unauthenticated` and 403 `forbidden` are not given a typed error | asserted | `errors::given_each_kind_...` (kind `Other`) and `health::given_another_error_status_...` (401). |
| §4: request shape; empty owner sent absent; namespace `default`; no `origin` and no `seq_refs`; erasure written in UTC | asserted | `append::*`. Each request body is decoded strictly by `gotoes_protocol::AppendRequest`. |
| §4 / S4: 409 `event_already_exists` with the stored sequence, returned together with the error | asserted: on the wire body and through `existing_seq` (`Some(first)`) | `append::given_an_identical_retry_...` and `errors::given_each_kind_...`. |
| §4: 409 `idempotency_conflict` with `sequence` and `reason` | asserted: on the wire body and through `existing_seq` (`Some(12345)`) | `append::given_a_conflicting_retry_...` |
| §5: batch sent as given; sequences returned in order; W8 empty batch; W11 `position` on a batch refusal | asserted | `batch::given_a_batch_then_it_is_sent_as_given_...`, `batch::given_an_empty_batch_...`, `batch::given_a_batch_refused_at_a_position_...` |
| §9: GET event by sequence; 404 `event_not_found` with the requested `sequence` | asserted | `read::given_an_event_then_it_is_read_...` and `read::given_no_visible_event_...` |
| §9: wait 204 and 408 `wait_timeout`; `timeout_ms` (default 5000) | asserted | `read::given_a_visible_sequence_...` and `read::given_a_wait_timeout_then_it_is_sent_in_whole_milliseconds` |
| §9 / W12: unknown `state` and `condition` kept as text | asserted | `health::given_a_state_and_condition_this_crate_does_not_know_...` |
| §9 / W13: `reasons` absent, `null` or `[]` | asserted | `health::given_reasons_absent_or_null_then_there_are_none`. `[]` is covered by `given_a_failed_server_answering_503_...`. |
| §9: 503 with a health body (`failed`) | asserted | `health::given_a_failed_server_answering_503_then_its_health_is_read` |
| §10: every kind in the table turned back into its typed error | asserted | `errors::given_each_kind_...`: all 20 kinds at their statuses, with their extra fields, the `StoreErrorKind` and the `Display` text. |
| §10: an unknown kind carries the status, the kind and the message, with no typed error guessed | asserted | `errors::given_an_unknown_kind_...` (503 `carrier_unreachable`) and the KINDS row 418 `quota_exceeded` (the message appears in `Display`). |
| §10: a body that is not an error body (a proxy's 413 with no body among them) carries the status and the body | asserted | `errors::given_an_error_status_without_an_error_body_...`: 413 `""`, 502 HTML, a missing `kind`, a body outside `error`. `health::given_a_body_that_is_neither_health_nor_an_error_...` (503 HTML). |
| §10 / W10: the kind decides over the status; a missing or wrong-typed extra field makes the body malformed | asserted | `errors::given_a_known_kind_at_another_status_then_the_kind_decides` (`store_closed` at 500); `NOT_ERROR_BODIES` rows: `event_already_exists` without `sequence`, with `"7"`, and with `7.0`. |
| §10 / W12: a `reason` the client does not know is not refused | asserted (protocol crate) | `error_body/tests.rs` `given_a_reason_go_does_not_define_then_it_is_kept_as_the_text_sent`. The client passes every error body through `ErrorBody::decode`. No client-level test sends an unknown reason. |

Missing: none. Weakened: none.

## Rust tests that assert behaviour no Go test or Go source supports

Go's `eventclient` has no retry (its README) and no client of this protocol. Each item below is supported by a MAPPING.md row of this slice and by its `TIDY.md` entry for the founder, not by Go. They are listed as the brief requires. None is a fidelity failure.

- Retries (MAPPING row "retries"). The whole of `retry.rs`, `batch::given_a_batch_whose_connection_closes_unanswered_then_it_is_not_sent_again`, `batch::given_a_batch_whose_attempt_passes_its_deadline_then_it_is_not_sent_again`, `batch::given_no_server_until_later_...`, and `exchange/tests.rs` (backoff from 100 ms to 5 s, and the retry-deadline boundary).
- Success on a later attempt when the client made the event's ID and the answer is `event_already_exists` (append row): `retry::given_an_append_whose_id_the_client_made_stored_by_an_earlier_attempt_...` and `given_an_empty_id_stored_by_an_earlier_attempt_...`. This departs from section 4 ("returns that sequence together with `ErrEventAlreadyExists`"), which the MAPPING row records and sends to the founder.
- Refusal before sending of what a store refuses (`PreparedEvent::prepare`): `append::given_an_event_a_store_refuses_...`. Go's stores refuse these. Go's `eventclient` sends the request.
- `EncodeError` for an erasure time with a year below 0: `append::given_an_erasure_time_rfc_3339_cannot_write_...`. MAPPING cites Go's `json.Marshal`.
- A batch response with a different number of sequences from the request's events: `batch::given_another_number_of_sequences_than_events_...` (§5/batch row).
- An event of a sequence other than the one requested: `read::given_an_event_of_another_sequence_...` (§9 row).
- A status below 400 that the route does not answer with: `errors::given_a_status_below_400_...`, `read::given_a_wait_answered_200_...` and `health::given_a_status_below_400_other_than_200_...` (ResponseError row).
- Health at 503 with an error body, at another error status, or with a state that does not match the status (health row): `health::given_a_503_with_an_error_body_...`, `health::given_another_error_status_...`, `health::given_a_400_with_an_error_body_...` and `health::given_a_state_that_disagrees_with_the_status_...`
- Settings, base URL rules, `max_response_bytes`, the wait attempt's extra time, and `Debug` hiding the `Authorization` value (`settings.rs`, `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`).

## Notes, not fidelity failures

These concern behaviour the slice adds (Rust-only), not Go or protocol behaviour, so they do not affect the verdict.

1. Round-1 notes 1, 3 and 4 are resolved by `a79809e` (see "Changes since `4099a5f`").
2. Round-1 note 2 remains: no test reaches `Failure::Build` ("no request for ..."), and `may_retry` returns `false` for it. The coordinator states that it cannot be reached through a base URL that `Client::new` has validated. With no test, nothing checks that claim.
