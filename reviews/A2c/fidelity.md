Commit: 10c72f76cda28ae2efaccdc48e3cb8765b3ee2a2
Verdict: fail

# Slice A2c: test fidelity review

Base `ba372f0`, Go reference `d9c89c7`. `timeout 300 cargo nextest run -p gotoes`: 321 tests run, 321 passed, 0 skipped.

Rust paths below are relative to `crates/gotoes/`. "MAPPING row X" means the row of `MAPPING.md`, Area A, section "Payload typing (slice A2c)", whose Go column is X.

## Go tests and their status

### internal/registry/registry_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| TestTypeRegistry_Register | ported | `src/registry/tests.rs` `given_two_registered_types_when_asked_then_each_is_known_and_another_is_not` |
| TestTypeRegistry_CreateInstance, unknown schema type | ported | `src/registry/tests.rs` `given_an_empty_registry_when_asked_then_nothing_is_known` |
| TestTypeRegistry_CreateInstance, the instance and its type | not applicable | MAPPING row `TypeRegistry.CreateInstance` (none) |
| TestTypeRegistry_UnmarshalEvent | ported | `src/registry/tests.rs` `given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` (whole payload compared) |
| TestGetConfiguredRegistry | ported | `src/registry/tests.rs` `given_two_registries_when_one_registers_a_type_then_the_other_does_not_know_it` |
| TestTypeRegistry_WithSchemas | ported | `src/registry/tests.rs` `given_a_stored_event_when_decoded_and_matched_then_its_type_is_the_one_registered`; see finding 4 |

### internal/registry/registry_error_test.go

| Go test / case | Status | Rust test / reason |
|---|---|---|
| TestRegister_Errors / duplicate schema type with different Go type | ported | `src/registry/tests.rs` `given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused` (full text, not only substrings) |
| TestRegister_Errors / same Go type with different schema | not applicable | MAPPING rows `Payload` and `TypeRegistry.Register`: one type has one schema name, so the refusal cannot be written |
| TestRegister_Errors / re-registering same mapping is allowed | ported | `src/registry/tests.rs` `given_a_registered_type_when_registered_again_then_it_is_accepted` |
| TestRegister_Errors / pointer types are handled correctly | not applicable | MAPPING row `TypeRegistry.Register`: "there is no pointer form here" |
| TestGetSchemaTypeFromValue_EdgeCases / nil value | not applicable | MAPPING row `store.PrepareBatchEvent`: a Rust payload cannot be nil |
| TestGetSchemaTypeFromValue_EdgeCases / pointer to registered type | not applicable | MAPPING row `TypeRegistry.Register` (no pointer form) |
| TestGetSchemaTypeFromValue_EdgeCases / value of registered type | ported | `src/registry/tests.rs` `given_a_payload_type_then_its_schema_type_is_its_constant` |
| TestGetSchemaTypeFromValue_EdgeCases / unregistered type | not applicable | MAPPING row `Payload`: a type without the trait does not compile |
| TestValidateRegistration | ported | `src/registry/tests.rs` `given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused` |

### internal/registry/seq_ref_test.go

All ported against `PreparedEvent::prepare`, as the MAPPING row `registry.ResolveSeqRefs` states. The number of sequences Go passes is the Rust `position` in each case.

| Go test | Status | Rust test (`src/prepare/resolve_tests.rs`) |
|---|---|---|
| TestResolveSeqRefs_SimpleStruct | ported | `given_a_reference_in_a_struct_when_prepared_then_it_is_written_as_its_marker` |
| TestResolveSeqRefs_MultipleRefs | ported | `given_two_references_when_prepared_then_each_is_written_as_its_own_marker` |
| TestResolveSeqRefs_NestedStruct | ported | `given_a_reference_in_a_nested_struct_when_prepared_then_it_is_written_as_its_marker` |
| TestResolveSeqRefs_InvalidBatchIndex | ported | `given_a_reference_past_the_batch_when_prepared_then_it_is_refused` |
| TestResolveSeqRefs_NegativeBatchIndex | ported | `given_a_negative_reference_when_prepared_then_it_is_refused` |
| TestResolveSeqRefs_NoRefs | ported | `given_a_payload_without_references_when_prepared_then_nothing_is_drawn_and_it_is_written_as_it_is` |
| TestResolveSeqRefs_PointerFields | ported | `given_a_boxed_reference_when_prepared_then_it_is_written_as_its_marker` |
| TestResolveSeqRefsWith_GivenThreeReferences_..._InWalkOrder | ported | `given_three_references_when_prepared_then_each_gets_its_own_marker_in_the_order_written` |
| TestResolveSeqRefsWith_GivenAResolverThatRefuses_..._WithItsError | ported | `given_a_marker_source_that_refuses_when_prepared_then_the_walk_stops_at_its_first_error` (one draw, then the error) |

### internal/store/prepare_batch_event_test.go

| Go test | Status | Rust test (`src/prepare/reference_tests.rs`) |
|---|---|---|
| TestPrepareBatchEvent_GivenNestedAndSliceReferences_... | ported | `given_nested_and_list_references_when_prepared_then_each_has_its_own_marker_located_in_the_data`; see finding 6 |
| TestPrepareBatchEvent_GivenAReferenceToTheEventsOwnPositionOrLater_... | ported | `given_a_reference_to_the_events_own_position_or_later_when_prepared_then_refuses_before_drawing_a_marker` (positions 2 and 3; Go has 2) |
| TestPrepareBatchEvent_GivenAPayloadCarryingAMarkersDigits_... | ported | `given_a_payload_carrying_a_markers_digits_when_prepared_then_refuses_as_repeated` |
| TestPrepareBatchEvent_GivenAMarkerSourceThatFails_... | ported | `given_a_marker_source_that_fails_when_prepared_then_refuses_naming_the_event` |

### internal/event/event_seq_ref_test.go

| Go test | Status | Rust test (`src/payload/tests.rs`) |
|---|---|---|
| TestEventSeqRef_JSONMarshaling | ported | `given_a_reference_when_encoded_and_decoded_then_it_is_its_batch_index_as_an_object` |
| TestEventSeqRef_InStruct | ported | `given_a_reference_in_a_struct_when_encoded_and_decoded_then_it_is_a_nested_object` (exact text where Go uses `JSONEq`) |
| TestEventSeqRef_ZeroValue | ported | `given_the_default_reference_when_encoded_then_it_names_position_zero` |

### assert_test.go (TestAssertEventType)

| Case | Status | Rust test / reason |
|---|---|---|
| successful type assertion | ported | `src/registry/tests.rs` `given_a_stored_event_when_decoded_and_matched_then_its_type_is_the_one_registered` |
| failed type assertion - wrong type | ported | `src/registry/tests.rs` `given_an_event_of_another_type_when_matched_then_it_is_not_the_type_asked_for`. The zero value returned has no Rust form (MAPPING row `gotoes.AssertEventType[T]`) |
| nil data | not applicable | MAPPING row `gotoes.AssertEventType[T]` |
| pointer type assertion | not applicable | MAPPING row `gotoes.AssertEventType[T]` |
| interface{} data | not applicable | MAPPING row `gotoes.AssertEventType[T]` |
| slice types | weakened | `src/registry/tests.rs` `given_a_payload_holding_a_list_and_a_map_when_decoded_then_both_are_held`; finding 1 |
| map types | weakened | same test; finding 2 |

### internal/event/event_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| TestEvent_TypeSafety, the successful AssertEventType | ported (no comment names it) | `src/registry/tests.rs` `given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` checks the same behaviour; finding 3 |
| TestEvent_TypeSafety, the failed AssertEventType | ported | `src/registry/tests.rs` `given_an_event_of_another_type_when_matched_then_it_is_not_the_type_asked_for` |
| TestStreamState_BufferOperations, TestEvent_JSONMarshaling | out of scope | Not part of this slice (MAPPING section "Event model": `StreamState.BufferedEvents` left out; the event JSON is slice A2) |

### Validation refusals of PrepareEvent tested through the stores

| Go test | Status | Rust test / reason |
|---|---|---|
| TestPostgresAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenWritesNothing (postgresstore/append_get_by_seq_test.go:38), the refusal | ported | `src/prepare/tests.rs` `given_no_aggregate_id_when_prepared_then_it_is_refused_naming_the_position` (position 1, Go's full text) |
| the same, "writes nothing" | deferred | MAPPING Area E row of `append_get_by_seq_test.go`: with slice E2c |
| TestAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenLeavesEventsAndSequenceUnchanged (memorystore/batch_test.go:53), the refusal | ported | same Rust test |
| the same, events and sequence unchanged | out of scope | the memory store's append, not this slice |
| "must be registered in type registry" (postgresstore/store_extended_test.go:55, memorystore/store_extended_test.go:361) | not applicable | MAPPING row `Payload`: a type without the trait does not compile |

## Findings

1. **Weakened: TestAssertEventType "slice types".** Go checks `len(batch.Orders) == 2`, `Orders[0].Symbol == "BTCUSD"` and `Orders[1].Symbol == "ETHUSD"`. The Rust test checks the length and `orders[1].symbol` only. Nothing checks the first element. To fix it, compare the whole decoded `BatchOrder` with `assert_eq!`; the type derives `PartialEq`.

2. **Weakened: TestAssertEventType "map types".** Go's payload has two maps (`Bids` and `Asks`). It checks that each has two entries and that `Bids[45000.0] == 1.5`. The Rust payload has one map, `book`. Its length is never checked, only `book.get("45000") == Some(&1.5)`. A decoder that dropped the second entry would still pass. The same whole-value `assert_eq!` (or two maps with their lengths checked) would fix it.

3. **Not blocking: TestEvent_TypeSafety's successful assertion has no Rust test that names it.** `given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` checks the same behaviour: it decodes to the registered type, compares symbol and price as part of the whole payload, and checks that the schema type is kept. The Rust comment names only TestTypeRegistry_UnmarshalEvent. `CLAUDE.md` asks that a ported test name the Go test it came from. Add "and TestEvent_TypeSafety" to that comment.

4. **Not blocking: TestTypeRegistry_WithSchemas.** Go checks Symbol, Quantity and Price. The Rust test that names it checks symbol and quantity but not price. No behaviour is lost: `given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` decodes the same input and compares the whole payload, price included.

5. **A Rust test asserts behaviour Go does not have, and `MAPPING.md` does not record it.** `src/payload/tests.rs` `given_json_of_another_shape_when_decoded_then_it_is_refused` asserts that `{"Batch_Index":1}` is refused. Go's `EventSeqRef` has no `UnmarshalJSON`, and `encoding/json` matches field names without regard to case, so Go decodes that input as position 1. The MAPPING row `gotoes.EventSeqRef` records the other differences in that test: `{}` and `null` are refused where Go reads 0, and a repeated field is refused. It does not record case-sensitive field names. Two other "No Go test" cases do match Go: `[1]` and `1` are refused in Go too. The comment's claim that Go "refuses an array" is right. Record the case-sensitivity difference in the MAPPING row, or report it to the founder.

6. **Minor, not blocking.** Go's `markerNested` has the JSON key `"ref"`. The Rust `Inner` writes `"reference"`, so the Rust test's expected data differs from Go's in that key. The marker values, their order and their spans are unchanged, and the Rust test compares exact text where Go uses `JSONEq`.

7. The other Rust tests marked "No Go test" match Go's source or a recorded MAPPING difference:
   - the order of draws before a refusal;
   - map order;
   - payloads that encode differently each time;
   - a reference the encoding leaves out (MAPPING row `store.PrepareBatchEvent`);
   - the ULID time range and the expiry range (MAPPING row of the errors);
   - quoting with `%q`;
   - `PrepareCause` equality;
   - a marker error as the source.

The verdict is fail because of findings 1 and 2. Both are fixed by assertions in a single existing test.
