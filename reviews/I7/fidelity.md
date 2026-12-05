Commit: 0273e81ae0397df4fa4bb0b561546f6c3454a9e0
Verdict: pass

# Fidelity review, slice I7, round 2

Changes since round 1 (`git diff 1164bd3 0273e81 -- . ':!reviews'`): `fe954e9` (`test:`) and `0273e81` (`docs:`).
Ran `cargo test -p gotoes -p gotoes-protocol` (`CARGO_BUILD_JOBS=4`, with a timeout) at `0273e81`: every test passed.

| Change | Status |
|---|---|
| `gotoes-protocol/src/append/tests.rs`, `given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_it_in_utc`: adds an assertion that the decoded `expires_at` keeps the sent offset `+01:30`. | Strengthens the test and asserts nothing was removed. `OffsetDateTime`'s `==` ignores the offset, so the existing equality did not check it. Go source supports it: `time.Time`'s `UnmarshalJSON` keeps the offset sent, and the `MAPPING.md` §4 request row says that encoding alone converts to UTC (W3). |
| same file, `given_an_erasure_time_past_year_9999_in_utc_then_encoding_fails`: adds that `"9999-12-31T23:59:59-01:00"` decodes to the same erasure, before the existing encoding refusal. | Strengthens the test and asserts nothing was removed. Supported by the §4 request row: decoding accepts any RFC 3339 offset, and encoding writes UTC. |
| `MAPPING.md` §5 request row: now states that `7.0`, `1e0` and `-0` are refused in `marker` and `batch_index` (decision 33), and that refusing `-0` is a recorded difference from Go. | Resolves round 1's note on the `-0` difference. The `batch/tests.rs` test for these values is now backed by its row. |
| `MAPPING.md` `EventParams` row: `Some(ErasureConfig { expires_at: None })` reworded as `Some(ErasureConfig::default())`, "which has no time". | Wording only. The behaviour is the same, and Go's `internal/store/append.go:82` still supports it. |

No Rust test was removed or loosened. Round 1's table still holds: no other test file changed. The round 1 note on `TestErasureHelpers` (`WithRetention`, no `MAPPING.md` row) still stands. It is out of this slice's scope and does not fail the review.

Nothing is missing or weakened.

# Round 1 (commit 1164bd36e536a52887311f314c8175f12144b730, verdict pass)

Base `795ec5c`, reviewed `1164bd3`, Go reference `/home/user/gotoes` at `d9c89c7`.
Ran `cargo test -p gotoes -p gotoes-protocol -p gotoes-authorise -p gotoes-server`
(`CARGO_BUILD_JOBS=4`, with a timeout): every test passed.

The slice deletes no ported test. The test changes are of four kinds:
- tests added (decision 33 integers, the tab in `Last-Event-ID`, `ErasureConfig::at`, ek4);
- struct literals replaced with `ErasureConfig::at` or `default()`, with the same values;
- the crate `Error` tests in `gotoes-authorise` and `gotoes-server` rewritten for decision 43;
- the `FilterSource` and `Selector` width test rewritten for `pad` (finding 63).

None of the Go-derived tests listed below changed between base and commit
(`read_filters/tests.rs`, `event/tests.rs`, and the existing tests of `resume/tests.rs` are untouched).

## Go tests covering the touched behaviour

| Go test (case) | Status | Rust test |
|---|---|---|
| authorise `TestClient_GivenGrantAndClientFilters_WhenQuerying_ThenIntersectsEveryORBranch` (6 cases) | ported, unchanged | `gotoes-authorise/src/read_filters/tests.rs`: `given_a_single_branch_grant_and_no_client_filter_then_the_grant_is_the_scope`, `given_a_grant_of_two_branches_and_no_client_filter_then_both_are_the_scope`, `given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold`, `given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain`, `given_a_client_filter_with_owners_then_it_is_refused`, `given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused` |
| authorise `TestClient_GivenInvalidGrant_WhenQuerying_ThenReturnsErrorWithoutCallingRawStore` (6 cases) | ported, unchanged. Rust checks each variant, which is stronger than Go's error-only check. "No raw query" is owed by the client slice. | `given_an_invalid_grant_then_it_is_refused` |
| authorise `TestClient_GivenQueryLimitExceeded_...` "grant branch cap", "client branch cap" | ported, unchanged (full text equality, stronger than Go's `Contains`) | `given_more_branches_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "grant selector cap", "client selector cap" | ported, unchanged | `given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit` |
| same, "intersection branch cap" | ported, unchanged | `given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused` |
| authorise `TestClient_GivenResolverError_...` | out of scope for this slice (resolver; client slice). Untouched. | n/a |
| sse `TestHandler_GivenInvalidReadGrant_...` (6 cases) | ported, unchanged | `given_an_invalid_grant_then_it_is_refused` |
| sse `TestHandler_GivenOverCapGrantOrNarrowing_...` (4 cases) | ported, unchanged | `given_a_grant_over_a_limit_then_it_is_refused`, `given_a_narrowing_over_a_limit_then_it_is_refused` |
| golden `read_filters.json` (Go texts of every refusal) | ported, unchanged; still passes after `FilterSource` and `Selector` switched to `pad`. Embedded words are written through `{}`, so no width leaks. | `read_filters/{table,value,owners,intersection,attack}_tests.rs` |
| sse `TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt` (7 selectors) | ported, unchanged | `gotoes-server/src/resume/tests.rs`: `given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start` |
| sse `TestHandler_GivenInitialRewindAndLastEventID_..._ThenLastEventIDTakesPrecedence` | ported, unchanged | `given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor` |
| sse `TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery` ("not-a-sequence", "-1") | ported, unchanged (variant, 400, text `invalid Last-Event-ID`). "No query" is owed by the handler slice. | `given_an_invalid_last_event_id_then_the_request_is_refused_with_400` |
| internal/event `TestEventMetadata_WithErasureConfig` "should serialize erasure config when present" | ported, unchanged | `gotoes/src/event/tests.rs`: `given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept` |
| same, "should omit erasure field when nil" | ported, unchanged | `given_no_erasure_when_encoded_then_the_erasure_field_is_absent` |
| root `TestErasureHelpers` "WithRetention" | out of scope: it tests `gotoes.WithRetention`, which the slice does not touch. `ErasureConfig::at` takes a time, not a duration. `WithRetention` has no `MAPPING.md` row; this was already so at base. | n/a |
| protocol integer decoding (`marker`, `batch_index`, error-body `position`) | no Go test exists: the Go repository has no protocol server or client that decodes these fields | n/a |
| `ErrorKind::Unknown` plain text | no Go test exists: the type is Rust-only | n/a |

## Tests changed by the slice: checked for weakening

- `gotoes-authorise/src/error/tests.rs`: the old test asserted `Display == "read filters refused"` and the refusal as `source()`. Decision 43 (MAPPING row for `gotoes_authorise::Error`) replaces that. The new test asserts the error's text is the refusal's (Go's text) for all 8 refusals, and that `source()` is `None`. `given_a_read_filter_refusal_then_the_error_holds_it_unchanged` and `public_api.rs` (`read_filter(&error) == Some(&refusal)`) still assert that the refusal is held unchanged. Not weakened.
- `gotoes-authorise/tests/public_api.rs`: same change of rule. Text, absence of `source` and the held refusal are all asserted. Not weakened.
- `gotoes-server/src/error/tests.rs`: text, source and kind are now asserted for 4 variants, where the old test covered 3. The source for `InvalidLastEventId` is checked by downcast to `ParseSeqError`. The width test covers all 5 held errors. Not weakened.
- `read_filters/refusal/tests.rs`: the old test asserted that a width was ignored. The new tests assert padding, alignment, fill, precision and minimum width, as the `FilterSource` and `Selector` rows in `MAPPING.md` now state (finding 63). Go has no width formatting, so no Go test is affected. Not weakened.
- `gotoes/tests/public_api.rs`: `ErasureConfig::default() == ErasureConfig { expires_at: None }` became `ErasureConfig::default().expires_at == None`. This is equivalent: there is one field, and the literal is no longer allowed outside the crate. The crate-internal test `builder_tests.rs` keeps the literal comparison.
- `gotoes-protocol` `append/tests.rs`, `tests/public_api.rs`, `gotoes/tests/public_api_payload.rs`: literals replaced with `at` or `default()`, with the same values and the same assertions.

## Rust tests asserting behaviour that no Go test supports

- `batch/tests.rs` `given_a_marker_or_batch_index_written_7_0_1e0_or_minus_0_then_it_is_refused`.
  - Go's `encoding/json` into `int64` also refuses `7.0` and `1e0`. It accepts `-0` as 0, so the `-0` case differs from Go.
  - Founder decision 33 (`PLAN.md` item 33) supports it and records it as a difference from Go. So does `TIDY.md` "2026-12-04, slice I2" item 4.
  - Note, not a failure: the `MAPPING.md` §5 request row says only "not an integer that fits 64 signed bits". It does not state that `-0` is refused or that this differs from Go, as the §4 response row does for `seq`. The lead may add that sentence to the §5 row.
- `error_body/decode_tests.rs` `given_a_position_written_7_0_1e0_or_minus_0_then_the_body_is_refused`: no Go client exists, so there is nothing to compare. Decision 33 and the §10 row ("written `7.0`, `1e0` or `-0` ... is refused") support it.
- `resume/tests.rs` `given_a_last_event_id_holding_a_tab_then_it_is_refused_as_not_a_sequence_with_a_source`.
  - Go source supports it: `sse/query_options.go:31` uses `strconv.ParseInt`, which refuses a tab, and that is a 400 `invalid Last-Event-ID`. So does the `stream_options` row in `MAPPING.md`.
  - Note: Go's HTTP server trims leading and trailing white space from header values on the wire, so `"\t7"` and `"7\t"` reach Go's `ParseInt` only from an in-process request (`Header.Set`), as in this function-level test. The function-level behaviour matches Go.
- `error_body/tests.rs` (`unknown.to_string() == "rate_limited"`), `builder_tests.rs` (`ErasureConfig::at`), and the `pad` and decision 43 tests cover Rust-only API. Each is supported by its `MAPPING.md` row.

## Result

Nothing is missing or weakened.
