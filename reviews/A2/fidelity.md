Commit: 826cc1b33b1c68309e2836b57e24a5a3af261099
Verdict: pass

Slice A2: event model with the JSON form Go encodes (`Event`, `EventMetadata`, `Origin`, `ErasureConfig`).
Base commit: b9690d5651bb93369c0a19cb133e331034eb542d. Go reference: `/home/user/gotoes`, `internal/event`, tree of main at 9bdd029.
Rust tests: `crates/gotoes/src/event/tests.rs` (9 tests, all pass at the reviewed commit).

Nothing is missing or weakened. Six Go tests or subtests are outside this slice (four in later slices, one left out, one with no Rust form), each by a row in `MAPPING.md`.

## Go tests and their status

| Go file | Go test or case | Status | Rust test, or reason |
|---|---|---|---|
| `event_test.go` | `TestEvent_TypeSafety` | later slice (A2c) | Every assertion that is not a Go field read goes through `AssertEventType` (success with `TestOrder`, failure with `string`). `MAPPING.md` row `AssertEventType`: "with payload typing, slice A2c", not yet mapped. To be checked when A2c is reviewed. |
| `event_test.go` | `TestStreamState_BufferOperations` / `TakeEvent` | not applicable | `MAPPING.md` row `StreamState.BufferedEvents, TakeEvent, TakeEvents, PeekEvents`: left out; names this test as having no Rust form. |
| `event_test.go` | `TestStreamState_BufferOperations` / `TakeEvents` | not applicable | Same row. |
| `event_test.go` | `TestStreamState_BufferOperations` / `PeekEvents` | not applicable | Same row. |
| `event_test.go` | `TestEvent_JSONMarshaling` | ported | `given_a_typed_event_when_encoded_and_decoded_then_metadata_and_payload_are_kept`. Same shape of input: seq 1, id `evt-123`, created 2024-01-01T12:00:00Z, typed payload of two strings and a float 45000.0. The domain strings are the delivery-quote ones (`quote_received`, `quote`, `delivery`, `north`) in place of Go's trading ones, as the repository's `CLAUDE.md` requires. Asserts more than Go: the whole metadata and the whole payload are compared, where Go compares `Metadata.ID`, `Data.Symbol` and `Data.Price`. |
| `erasure_test.go` | `TestEventMetadata_WithErasureConfig` / "should serialize erasure config when present" | ported | `given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept`. Go's expiry is `time.Now().Add(time.Hour).UTC()`; Rust uses a fixed UTC time with a fractional second. Go checks erasure present, expiry present, expiry equal; Rust compares `decoded.erasure` with `Some(ErasureConfig { expires_at: Some(expires_at) })`, which covers all three. |
| `erasure_test.go` | `TestEventMetadata_WithErasureConfig` / "should omit erasure field when nil" | ported | `given_no_erasure_when_encoded_then_the_erasure_field_is_absent`. Same check: encode, read as a JSON object, the key `erasure` is absent. |
| `clone_test.go` | `TestCloneSharesNoPointer` | not applicable | `MAPPING.md` row `EventMetadata.Clone`: `#[derive(Clone)]`, a Rust clone of these types shares nothing; names this test as having no Rust form. See observation 1. |
| `event_seq_ref_test.go` | `TestEventSeqRef_JSONMarshaling` | later slice (A6) | `MAPPING.md` row `EventSeqRef`: "with batch append, slice A6", not yet mapped. |
| `event_seq_ref_test.go` | `TestEventSeqRef_InStruct` | later slice (A6) | Same row. |
| `event_seq_ref_test.go` | `TestEventSeqRef_ZeroValue` | later slice (A6) | Same row. |

## Rust tests with no Go test

Checked against the Go source and the reference file. I regenerated `golden/events.json` by running `golden/gen/main.go` in a scratch copy of the Go checkout; the output is byte for byte the committed file.

| Rust test | Supported by |
|---|---|
| `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` | Go source: the 12 cases are what `json.Marshal(event.Event[json.RawMessage])` writes. The count is pinned to 12, the number the generator writes. |
| `given_go_json_when_decoded_then_each_metadata_field_has_its_value` | Go source: the values are those in the generator's `base` and the "origin with actor and agent" case. |
| `given_an_empty_agent_when_encoded_then_the_agent_field_is_absent` | Go source: `Agent string json:"agent,omitempty"`. |
| `given_a_time_that_is_not_rfc_3339_when_decoded_then_it_is_refused` | Go: `time.Time.UnmarshalJSON` refuses a string that is not RFC 3339. Asserts only that decoding fails; no Go test fixes the error, so nothing is weakened. |
| `given_raw_data_when_decoded_then_the_stored_bytes_are_kept` | Go source, with a raw payload (`json.RawMessage` keeps `2.50`). `MAPPING.md` row `gotoes.Event`: the default payload is the stored JSON, not decoded. |
| `given_json_with_a_missing_metadata_field_when_decoded_then_the_error_names_the_field` | **Not supported by Go.** Go's decoder leaves an absent field at its zero value and returns no error. This is a recorded divergence: `MAPPING.md` row "decoding JSON with a field absent" (status: proposed, awaiting the founder's approval). Reported as the instructions require; it does not affect the verdict. |

## Observations (not part of the verdict)

1. `TestCloneSharesNoPointer` also asserts that the clone equals the original (`reflect.DeepEqual`). No Rust test asserts `metadata.clone() == metadata`. The `MAPPING.md` row declares the whole test as having no Rust form, and the clone is derived, so this is recorded as not applicable; a one-line equality test would close it if the founder wants the row narrowed.
2. The divergence on absent fields is tested for `owner` only. The `MAPPING.md` row also says `erasure` and `origin.agent` may be absent; both are exercised by the reference cases ("minimal" has neither), so that half of the row is covered.
3. `golden/SOURCE` records Go commit 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The local Go checkout's HEAD is efa22193a5ac; I relied on the statement that its tree equals main at 9bdd029, and the regenerated reference file matching supports it for `internal/event`.
