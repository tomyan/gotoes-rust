//! Go's tests of `ResolveSeqRefs` and `ResolveSeqRefsWith`
//! (`internal/registry/seq_ref_test.go`), run through preparation, the one
//! place references are resolved: each reference written gets a marker,
//! in the order written, and the refusals stop the walk.

use std::cell::Cell;

use serde::Serialize;

use super::reference_tests::{MARKER_A, MARKER_B, MarkerNested, prepare_with, without_spans};
use crate::{EventSeqRef, Payload, PrepareCause};

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct TransitionCompleted {
    TransitionID: String,
    DomainEventSeq: EventSeqRef,
}

impl Payload for TransitionCompleted {
    const SCHEMA_TYPE: &'static str = "transition_completed_v1";
}

// Go: TestResolveSeqRefs_SimpleStruct (internal/registry/seq_ref_test.go).
#[test]
fn given_a_reference_in_a_struct_when_prepared_then_it_is_written_as_its_marker() {
    let payload = TransitionCompleted {
        TransitionID: "validate:abc".to_owned(),
        DomainEventSeq: EventSeqRef::new(1),
    };
    let prepared = prepare_with(3, payload, &[MARKER_A], &Cell::new(0)).expect("prepare");
    assert_eq!(
        prepared.data,
        r#"{"TransitionID":"validate:abc","DomainEventSeq":{"batch_index":1234567890123456}}"#
    );
    assert_eq!(without_spans(&prepared.markers), [(MARKER_A, 1)]);
}

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct ComplexEvent {
    FirstRef: EventSeqRef,
    SecondRef: EventSeqRef,
    Name: String,
}

impl Payload for ComplexEvent {
    const SCHEMA_TYPE: &'static str = "complex_event_v1";
}

// Go: TestResolveSeqRefs_MultipleRefs.
#[test]
fn given_two_references_when_prepared_then_each_is_written_as_its_own_marker() {
    let payload = ComplexEvent {
        FirstRef: EventSeqRef::new(0),
        SecondRef: EventSeqRef::new(2),
        Name: "test".to_owned(),
    };
    let prepared = prepare_with(3, payload, &[MARKER_A, MARKER_B], &Cell::new(0)).expect("prepare");
    assert_eq!(
        prepared.data,
        r#"{"FirstRef":{"batch_index":1234567890123456},"SecondRef":{"batch_index":6543210987654321},"Name":"test"}"#
    );
    assert_eq!(
        without_spans(&prepared.markers),
        [(MARKER_A, 0), (MARKER_B, 2)]
    );
}

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct Outer {
    Data: InnerRef,
}

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct InnerRef {
    Ref: EventSeqRef,
}

impl Payload for Outer {
    const SCHEMA_TYPE: &'static str = "outer_v1";
}

// Go: TestResolveSeqRefs_NestedStruct.
#[test]
fn given_a_reference_in_a_nested_struct_when_prepared_then_it_is_written_as_its_marker() {
    let payload = Outer {
        Data: InnerRef {
            Ref: EventSeqRef::new(1),
        },
    };
    let prepared = prepare_with(2, payload, &[MARKER_B], &Cell::new(0)).expect("prepare");
    assert_eq!(
        prepared.data,
        r#"{"Data":{"Ref":{"batch_index":6543210987654321}}}"#
    );
    assert_eq!(without_spans(&prepared.markers), [(MARKER_B, 1)]);
}

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct PointerEvent {
    Ref: Box<EventSeqRef>,
}

impl Payload for PointerEvent {
    const SCHEMA_TYPE: &'static str = "pointer_event_v1";
}

// Go: TestResolveSeqRefs_PointerFields.
#[test]
fn given_a_boxed_reference_when_prepared_then_it_is_written_as_its_marker() {
    let payload = PointerEvent {
        Ref: Box::new(EventSeqRef::new(0)),
    };
    let prepared = prepare_with(1, payload, &[MARKER_A], &Cell::new(0)).expect("prepare");
    assert_eq!(prepared.data, r#"{"Ref":{"batch_index":1234567890123456}}"#);
}

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct SimpleEvent {
    Name: String,
    Age: u32,
}

impl Payload for SimpleEvent {
    const SCHEMA_TYPE: &'static str = "simple_event_v1";
}

// Go: TestResolveSeqRefs_NoRefs.
#[test]
fn given_a_payload_without_references_when_prepared_then_nothing_is_drawn_and_it_is_written_as_it_is()
 {
    let draws = Cell::new(0);
    let prepared = prepare_with(
        2,
        SimpleEvent {
            Name: "test".to_owned(),
            Age: 42,
        },
        &[MARKER_A],
        &draws,
    )
    .expect("prepare");
    assert_eq!(prepared.data, r#"{"Name":"test","Age":42}"#);
    assert!(prepared.markers.is_empty());
    assert_eq!(draws.get(), 0);
}

// Go: TestResolveSeqRefs_InvalidBatchIndex.
#[test]
fn given_a_reference_past_the_batch_when_prepared_then_it_is_refused() {
    let payload = InnerRef {
        Ref: EventSeqRef::new(5),
    };
    let error =
        prepare_with(2, Outer { Data: payload }, &[MARKER_A], &Cell::new(0)).expect_err("refused");
    assert_eq!(
        error.to_string(),
        "prepare event 2: failed to resolve sequence references: batch index 5 out of bounds (have 2 sequences)"
    );
}

// Go: TestResolveSeqRefs_NegativeBatchIndex. A negative number reaches a
// payload only by decoding, as in Go.
#[test]
fn given_a_negative_reference_when_prepared_then_it_is_refused() {
    let reference: EventSeqRef = serde_json::from_str(r#"{"batch_index":-1}"#).expect("decode");
    let draws = Cell::new(0);
    let error = prepare_with(
        2,
        Outer {
            Data: InnerRef { Ref: reference },
        },
        &[MARKER_A],
        &draws,
    )
    .expect_err("refused");
    assert_eq!(
        error.to_string(),
        "prepare event 2: failed to resolve sequence references: batch index -1 out of bounds (have 2 sequences)"
    );
    assert_eq!(
        error.cause(),
        &PrepareCause::BatchIndexOutOfBounds {
            batch_index: -1,
            sequences: 2
        }
    );
    assert_eq!(draws.get(), 0);
}

#[derive(Debug, Serialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's test's, which the JSON keeps"
)]
struct WalkOrder {
    First: EventSeqRef,
    Inner: InnerRef,
    Refs: Vec<EventSeqRef>,
    Number: u32,
}

impl Payload for WalkOrder {
    const SCHEMA_TYPE: &'static str = "walk_order_v1";
}

// Go: TestResolveSeqRefsWith_GivenThreeReferences_WhenResolved_ThenEachOccurrenceGetsItsOwnReplacementInWalkOrder.
#[test]
fn given_three_references_when_prepared_then_each_gets_its_own_marker_in_the_order_written() {
    let payload = WalkOrder {
        First: EventSeqRef::new(2),
        Inner: InnerRef {
            Ref: EventSeqRef::new(1),
        },
        Refs: vec![EventSeqRef::new(0)],
        Number: 0,
    };
    let values = [101 + MARKER_A, 102 + MARKER_A, 103 + MARKER_A];
    let prepared = prepare_with(3, payload, &values, &Cell::new(0)).expect("prepare");
    assert_eq!(
        without_spans(&prepared.markers),
        [(values[0], 2), (values[1], 1), (values[2], 0)]
    );
}

// Go: TestResolveSeqRefsWith_GivenAResolverThatRefuses_WhenResolved_ThenTheWalkStopsWithItsError.
#[test]
fn given_a_marker_source_that_refuses_when_prepared_then_the_walk_stops_at_its_first_error() {
    let payload = MarkerNested {
        refs: vec![EventSeqRef::new(0), EventSeqRef::new(1)],
        ..MarkerNested::default()
    };
    let draws = Cell::new(0);
    let error = prepare_with(2, payload, &[], &draws).expect_err("refused");
    assert_eq!(
        error.to_string(),
        "prepare event 2: failed to resolve sequence references: the sequence reference marker source returned a marker already in use 8 times in a row"
    );
    assert_eq!(draws.get(), 1);
}
