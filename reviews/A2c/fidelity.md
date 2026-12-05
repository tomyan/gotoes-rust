Commit: 920e7c65fcf82794e15a0f1ecf9c504d3d3b60e8
Verdict: pass

# Slice A2c: test fidelity review, round 4

Round 4 reviews `920e7c6`, which merges origin/main at `4dc0204` (slice I2) into `231ec81` with no conflicts. `git diff 231ec81 920e7c6 -- . ':!reviews'` changes nothing under `crates/gotoes/`. The merge changes `gotoes-protocol`, `Cargo.lock`, `PLAN.md`, `TIDY.md` and three hunks of `MAPPING.md`: the `Seq` row of slice I1 and the protocol area. None of these touches the section "Payload typing (slice A2c)" or any row this report cites. `timeout 300 cargo nextest run -p gotoes`: 333 tests run, 333 passed, 0 skipped. The rounds 1 to 3 review below still holds unchanged.


Base `ba372f0`, Go reference `d9c89c7`. Round 1 reviewed `10c72f7` and failed it. Round 2 reviewed `fb3c261` and passed it. This round reviews the changes since `fb3c261` (`git diff fb3c261 231ec81 -- . ':!reviews'`); the section "Round 3 changes" at the end covers them. The table below is round 2's and still holds at `231ec81`: no ported test or MAPPING row of this slice changed. `timeout 300 cargo nextest run -p gotoes`: 333 tests run, 333 passed, 0 skipped.

Rust paths below are relative to `crates/gotoes/`. "MAPPING row X" means the row of `MAPPING.md`, Area A, section "Payload typing (slice A2c)", whose Go column is X.

## Go tests and their status

### internal/registry/registry_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| TestTypeRegistry_Register | ported | `src/registry/tests.rs` `given_two_registered_types_when_asked_then_each_is_known_and_another_is_not` |
| TestTypeRegistry_CreateInstance, unknown schema type | ported | `src/registry/tests.rs` `given_an_empty_registry_when_asked_then_nothing_is_known` |
| TestTypeRegistry_CreateInstance, the instance and its type | not applicable | MAPPING row `TypeRegistry.CreateInstance` (none) |
| TestTypeRegistry_UnmarshalEvent | ported | `src/registry/tests.rs` `given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` (compares the whole payload) |
| TestGetConfiguredRegistry | ported | `src/registry/tests.rs` `given_two_registries_when_one_registers_a_type_then_the_other_does_not_know_it` |
| TestTypeRegistry_WithSchemas | ported | `src/registry/tests.rs` `given_a_stored_event_when_decoded_and_matched_then_its_type_is_the_one_registered`. This test does not check the price, but the UnmarshalEvent port decodes the same input and compares the whole payload, price included (note 2) |

### internal/registry/registry_error_test.go

| Go test / case | Status | Rust test / reason |
|---|---|---|
| TestRegister_Errors / duplicate schema type with different Go type | ported | `src/registry/tests.rs` `given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused` (checks the full text) |
| TestRegister_Errors / same Go type with different schema | not applicable | MAPPING rows `Payload` and `TypeRegistry.Register` |
| TestRegister_Errors / re-registering same mapping is allowed | ported | `src/registry/tests.rs` `given_a_registered_type_when_registered_again_then_it_is_accepted` |
| TestRegister_Errors / pointer types are handled correctly | not applicable | MAPPING row `TypeRegistry.Register` (no pointer form) |
| TestGetSchemaTypeFromValue_EdgeCases / nil value | not applicable | MAPPING row `store.PrepareBatchEvent` (a Rust payload cannot be nil) |
| TestGetSchemaTypeFromValue_EdgeCases / pointer to registered type | not applicable | MAPPING row `TypeRegistry.Register` (no pointer form) |
| TestGetSchemaTypeFromValue_EdgeCases / value of registered type | ported | `src/registry/tests.rs` `given_a_payload_type_then_its_schema_type_is_its_constant` |
| TestGetSchemaTypeFromValue_EdgeCases / unregistered type | not applicable | MAPPING row `Payload` (does not compile) |
| TestValidateRegistration | ported | `src/registry/tests.rs` `given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused` |

### internal/registry/seq_ref_test.go

These are ported against `PreparedEvent::prepare`, as the MAPPING row `registry.ResolveSeqRefs` says. In each case the Rust `position` equals the number of sequences Go passes.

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
| TestResolveSeqRefsWith_GivenAResolverThatRefuses_..._WithItsError | ported | `given_a_marker_source_that_refuses_when_prepared_then_the_walk_stops_at_its_first_error` |

### internal/store/prepare_batch_event_test.go

| Go test | Status | Rust test (`src/prepare/reference_tests.rs`) |
|---|---|---|
| TestPrepareBatchEvent_GivenNestedAndSliceReferences_... | ported | `given_nested_and_list_references_when_prepared_then_each_has_its_own_marker_located_in_the_data`. The nested field is now written as Go's `"ref"` |
| TestPrepareBatchEvent_GivenAReferenceToTheEventsOwnPositionOrLater_... | ported | `given_a_reference_to_the_events_own_position_or_later_when_prepared_then_refuses_before_drawing_a_marker` |
| TestPrepareBatchEvent_GivenAPayloadCarryingAMarkersDigits_... | ported | `given_a_payload_carrying_a_markers_digits_when_prepared_then_refuses_as_repeated` |
| TestPrepareBatchEvent_GivenAMarkerSourceThatFails_... | ported | `given_a_marker_source_that_fails_when_prepared_then_refuses_naming_the_event` |

### internal/event/event_seq_ref_test.go

| Go test | Status | Rust test (`src/payload/tests.rs`) |
|---|---|---|
| TestEventSeqRef_JSONMarshaling | ported | `given_a_reference_when_encoded_and_decoded_then_it_is_its_batch_index_as_an_object` |
| TestEventSeqRef_InStruct | ported | `given_a_reference_in_a_struct_when_encoded_and_decoded_then_it_is_a_nested_object` |
| TestEventSeqRef_ZeroValue | ported | `given_the_default_reference_when_encoded_then_it_names_position_zero` |

### assert_test.go (TestAssertEventType)

| Case | Status | Rust test / reason |
|---|---|---|
| successful type assertion | ported | `src/registry/tests.rs` `given_a_stored_event_when_decoded_and_matched_then_its_type_is_the_one_registered` |
| failed type assertion - wrong type | ported | `src/registry/tests.rs` `given_an_event_of_another_type_when_matched_then_it_is_not_the_type_asked_for`. The zero value Go returns has no Rust form (MAPPING row `gotoes.AssertEventType[T]`) |
| nil data | not applicable | MAPPING row `gotoes.AssertEventType[T]` |
| pointer type assertion | not applicable | MAPPING row `gotoes.AssertEventType[T]` |
| interface{} data | not applicable | MAPPING row `gotoes.AssertEventType[T]` |
| slice types | ported | `src/registry/tests.rs` `given_a_payload_holding_a_list_and_a_map_when_decoded_then_both_are_held`: compares the whole `BatchOrder`, so both orders and their symbols are checked |
| map types | ported | same test: it uses Go's two maps (`bids`, `asks`), compares both whole, and checks that each has two entries |

### internal/event/event_test.go

| Go test | Status | Rust test / reason |
|---|---|---|
| TestEvent_TypeSafety, the successful AssertEventType | ported | `src/registry/tests.rs` `given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type` (its comment now names it) |
| TestEvent_TypeSafety, the failed AssertEventType | ported | `src/registry/tests.rs` `given_an_event_of_another_type_when_matched_then_it_is_not_the_type_asked_for` |
| TestStreamState_BufferOperations, TestEvent_JSONMarshaling | out of scope | Not this slice's (MAPPING: `StreamState.BufferedEvents` is left out; the event JSON is slice A2) |

### Validation refusals of PrepareEvent tested through the stores

| Go test | Status | Rust test / reason |
|---|---|---|
| TestPostgresAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenWritesNothing, the refusal | ported | `src/prepare/tests.rs` `given_no_aggregate_id_when_prepared_then_it_is_refused_naming_the_position` |
| the same, "writes nothing" | deferred | MAPPING Area E row of `append_get_by_seq_test.go` (slice E2c) |
| TestAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenLeavesEventsAndSequenceUnchanged (memorystore), the refusal | ported | same Rust test |
| the same, store state unchanged | out of scope | the memory store's append |
| "must be registered in type registry" (postgresstore/store_extended_test.go:55, memorystore/store_extended_test.go:361) | not applicable | MAPPING row `Payload` (does not compile) |

## Round 1 findings

1. Slice types, weakened: **resolved**. The test compares the whole decoded `BatchOrder`.
2. Map types, weakened: **resolved**. The test has two maps, compares both whole, and checks both lengths.
3. TestEvent_TypeSafety not named: **resolved**. Both the success test and the failure test name it.
4. TestTypeRegistry_WithSchemas does not check the price: unchanged and not blocking (note 2).
5. `{"Batch_Index":1}` refused where Go accepts it: **resolved**. The MAPPING row `gotoes.EventSeqRef` now records that Go matches the field name whatever its case, and refers to the event model's row on case.
6. The nested key `"reference"`: **resolved**. It is written as `"ref"`, matching Go's expected JSON.

## Notes on the new tests (none blocking)

1. The ULID tests (`src/prepare/id/tests.rs`) match oklog/ulid v2.1.0, the version in Go's `go.mod`, which I read in the module cache.
   - `Make` uses `DefaultEntropy`, which is `Monotonic(math/rand, 0)`. That sets `inc = math.MaxUint32` and takes the `rng` path, `1 + Int63n(MaxUint32)`, so steps run from 1 to 2^32 - 1. The Rust step is `x % (2^32 - 1) + 1`, the same range, and the test's step table follows from it.
   - The tests also match Go on a new millisecond, a clock that goes back, and continuing only in the same millisecond. Both read new random bytes whenever `ms` differs.
   - The range check is uniform in Go and very slightly favours low values in Rust. MAPPING records this, so it is not a test fidelity issue.
   - Drawing again on overflow, where Go panics, is recorded in MAPPING.
   - The test removed from `src/prepare/tests.rs` (a new random part in a new millisecond) is now covered by `given_no_last_or_another_millisecond_then_the_random_part_is_the_bytes_drawn`.
2. TestTypeRegistry_WithSchemas: see the table above. No behaviour is lost.
3. `given_a_payload_that_fails_to_encode_after_a_reference_when_prepared_then_it_is_refused_as_an_encoding_error` follows Go's source. `copyAndResolvePayload` (`internal/store/append.go:90`) encodes before it walks, so no marker is drawn and the refusal is the encoding error.
4. Quoting `\x01` with Go's `%q` (`strconv.Quote` writes `\x01`) follows Go's source.
5. The remaining new tests check Rust-only properties and claim no Go behaviour:
   - nested preparation inside a payload's `Serialize` restores the mode;
   - the registry's `Debug` output is in order;
   - `EventSeqRef::seq` returns `None` below 1.
   Each says "No Go test".

Nothing is missing or weakened.

## Round 3 changes (fb3c261 to 231ec81)

1. **New test, supported by Go's source.** `src/prepare/tests.rs` `given_no_aggregate_type_and_no_id_at_a_time_without_a_ulid_when_prepared_then_the_aggregate_type_is_refused`. Go's `PrepareEvent` (`internal/store/append.go:43-54`) checks the aggregate type, then the aggregate ID, then the payload, and only after that calls `ulid.Make()`. The test prepares at a time before 1970, where no ULID can be made, and checks that the cause is the missing key value, so the ULID is made after the checks, as in Go. Its name mentions only the aggregate type, but it also covers the aggregate ID. That is a naming point and not a fidelity issue.
2. **TIDY.md item 8 (adversary survivors).** R1 says nothing checks that ids made in one millisecond increase across calls of `prepare`. None of the Go test files this review covers tests that behaviour, so no Go test is lost or weakened. `src/prepare/id/tests.rs` tests the stepping itself against oklog/ulid v2.1.0 (round 2, note 1). R2 is closed by the test in item 1.
3. **Merge of origin/main at 458d056 (slice I5b).** It changes `gotoes-postgres`, TIDY.md entries that are not A2c's, and MAPPING.md rows outside the section "Payload typing (slice A2c)". None of the MAPPING.md changes touches a row this report cites. Two new TIDY entries say slice I5b left the append's `PreparedEvent` and its sequences to A2c and later slices; neither affects A2c's tests. No file under `crates/gotoes/` changed except `src/prepare/tests.rs` (item 1).

Nothing is missing or weakened.
