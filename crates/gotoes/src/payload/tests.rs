use serde::{Deserialize, Serialize};

use super::EventSeqRef;

// Go: TestEventSeqRef_JSONMarshaling (internal/event/event_seq_ref_test.go).
#[test]
fn given_a_reference_when_encoded_and_decoded_then_it_is_its_batch_index_as_an_object() {
    // Given
    let reference = EventSeqRef::new(1);

    // When
    let encoded = serde_json::to_string(&reference).expect("encode");
    let decoded: EventSeqRef = serde_json::from_str(&encoded).expect("decode");

    // Then
    assert_eq!(encoded, r#"{"batch_index":1}"#);
    assert_eq!(decoded.get(), 1);
    assert_eq!(decoded, reference);
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[expect(
    non_snake_case,
    reason = "the field names are Go's, which the JSON keeps"
)]
struct TransitionCompleted {
    TransitionID: String,
    DomainEventSeq: EventSeqRef,
}

// Go: TestEventSeqRef_InStruct (internal/event/event_seq_ref_test.go).
#[test]
fn given_a_reference_in_a_struct_when_encoded_and_decoded_then_it_is_a_nested_object() {
    // Given
    let completed = TransitionCompleted {
        TransitionID: "validate:abc".to_owned(),
        DomainEventSeq: EventSeqRef::new(2),
    };

    // When
    let encoded = serde_json::to_string(&completed).expect("encode");
    let decoded: TransitionCompleted = serde_json::from_str(&encoded).expect("decode");

    // Then
    assert_eq!(
        encoded,
        r#"{"TransitionID":"validate:abc","DomainEventSeq":{"batch_index":2}}"#
    );
    assert_eq!(decoded.TransitionID, "validate:abc");
    assert_eq!(decoded.DomainEventSeq.get(), 2);
}

// Go: TestEventSeqRef_ZeroValue (internal/event/event_seq_ref_test.go).
#[test]
fn given_the_default_reference_when_encoded_then_it_names_position_zero() {
    assert_eq!(
        serde_json::to_string(&EventSeqRef::default()).expect("encode"),
        r#"{"batch_index":0}"#
    );
    assert_eq!(EventSeqRef::default(), EventSeqRef::new(0));
}

// No Go test: Go's field is an int64 and cannot hold a position past it.
#[test]
fn given_a_position_past_the_largest_sixty_four_bit_integer_when_made_then_it_holds_that_integer() {
    assert_eq!(EventSeqRef::new(usize::MAX).get(), i64::MAX);
    assert_eq!(EventSeqRef::new(7).get(), 7);
}

// No Go test: a reference read back holds the sequence the store wrote,
// and a negative number decodes, as in Go, to be refused when appended.
#[test]
fn given_stored_numbers_when_decoded_then_each_is_held_as_written() {
    for (text, number) in [
        (r#"{"batch_index":9007199254740991}"#, 9_007_199_254_740_991),
        (r#"{"batch_index":-1}"#, -1),
        (r#"{"batch_index":3,"other":true}"#, 3),
    ] {
        let decoded: EventSeqRef = serde_json::from_str(text).expect(text);
        assert_eq!(decoded.get(), number, "{text}");
    }
}

// No Go test: the event model's decoding rules (MAPPING.md, slice A2),
// where Go's decoder leaves an absent or null field at zero, takes the
// last of a repeated field, and refuses an array.
#[test]
fn given_json_of_another_shape_when_decoded_then_it_is_refused() {
    for text in [
        "[1]",
        "{}",
        r#"{"batch_index":null}"#,
        r#"{"batch_index":1,"batch_index":2}"#,
        r#"{"batch_index":1.5}"#,
        r#"{"Batch_Index":1}"#,
        "1",
    ] {
        assert!(
            serde_json::from_str::<EventSeqRef>(text).is_err(),
            "{text} was accepted"
        );
    }
}

// No Go test: Go has no sequence type; a stored reference holds a sequence
// from 1, and a lower number is none.
#[test]
fn given_numbers_held_when_read_as_a_sequence_then_only_those_from_one_are() {
    assert_eq!(EventSeqRef::new(0).seq(), None);
    assert_eq!(EventSeqRef::default().seq(), None);
    let negative: EventSeqRef = serde_json::from_str(r#"{"batch_index":-4}"#).expect("decode");
    assert_eq!(negative.seq(), None);
    assert_eq!(EventSeqRef::new(1).seq().map(crate::Seq::get), Some(1));
    assert_eq!(EventSeqRef::new(9).seq().map(crate::Seq::get), Some(9));
}
