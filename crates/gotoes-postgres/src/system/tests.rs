//! Tests for the payload types against the JSON Go encodes them to, held in
//! `golden/postgres_records.json`, and the tests of Go's
//! `internal/system/checkpoint_test.go`.

use time::macros::datetime;

use super::{EncodeError, GapFilledCheckpoint, GapMarker, NAMESPACE, OWNER};
use crate::fixture_tests::seq;
use crate::go_time::YearOutOfRange;
use crate::golden_tests::golden;

/// Go: `TestGapFilledCheckpoint`, "creates checkpoint event".
#[test]
fn a_checkpoint_holds_its_sequence_time_and_node() {
    let checkpoint = GapFilledCheckpoint {
        checkpoint_seq: 12345,
        checkpoint_time: datetime!(2026-11-29 10:15:30 UTC),
        node_id: "node-1".to_owned(),
    };

    assert_eq!(checkpoint.checkpoint_seq, 12345);
    assert_eq!(checkpoint.node_id, "node-1");
    assert_eq!(
        checkpoint.checkpoint_time,
        datetime!(2026-11-29 10:15:30 UTC)
    );
}

/// Go: `TestGapFilledCheckpoint`, "registers with type registry". Rust has
/// no registry yet; the schema type each payload is registered under is a
/// constant of its type.
#[test]
fn each_payload_type_names_its_schema_type() {
    let constants = golden().constants;
    assert_eq!(GapFilledCheckpoint::SCHEMA_TYPE, "gap_filled_checkpoint_v1");
    assert_eq!(
        GapFilledCheckpoint::SCHEMA_TYPE,
        constants["checkpoint_schema_type"]
    );
    assert_eq!(GapMarker::SCHEMA_TYPE, "gap_marker_v1");
    assert_eq!(GapMarker::SCHEMA_TYPE, constants["gap_marker_schema_type"]);
}

#[test]
fn the_stores_own_rows_have_owner_and_namespace_system() {
    assert_eq!(OWNER, "system");
    assert_eq!(NAMESPACE, "system");
}

#[test]
fn every_golden_gap_marker_encodes_as_go_encodes_it() {
    // The 38 of 110 at a sequence below 1 have no form since a marker's
    // sequence is a `Seq` (founder decision 36).
    let mut encoded = 0;
    for case in golden()
        .gap_markers
        .into_iter()
        .filter(|case| case.seq >= 1)
    {
        encoded += 1;
        let marker = GapMarker {
            missing_sequence: seq(case.seq),
            detected_by: case.processor,
            detected_at: case.now.time(),
        };
        match case.error {
            None => assert_eq!(marker.to_json(), Ok(case.data), "sequence {}", case.seq),
            Some(_) => assert_eq!(
                marker.to_json(),
                Err(YearOutOfRange),
                "sequence {}",
                case.seq
            ),
        }
    }
    assert_eq!(encoded, 72);
}

#[test]
fn every_golden_checkpoint_encodes_as_go_encodes_it() {
    for case in golden().checkpoints {
        let checkpoint = GapFilledCheckpoint {
            checkpoint_seq: case.watermark,
            checkpoint_time: case.now.time(),
            node_id: String::new(),
        };
        match case.error {
            None => assert_eq!(
                checkpoint.to_json(),
                Ok(case.data),
                "watermark {}",
                case.watermark
            ),
            Some(_) => assert_eq!(checkpoint.to_json(), Err(YearOutOfRange)),
        }
    }
}

#[test]
fn a_gap_marker_has_three_fields_in_gos_order() {
    let marker = GapMarker {
        missing_sequence: seq(7),
        detected_by: "north <reader>".to_owned(),
        detected_at: datetime!(2026-11-29 10:15:30.5 +01:00),
    };
    assert_eq!(
        marker.to_json().expect("encodes"),
        r#"{"missing_sequence":7,"detected_by":"north \u003creader\u003e","detected_at":"2026-11-29T09:15:30.5Z"}"#
    );
}

#[test]
fn a_checkpoint_has_three_fields_in_gos_order_and_writes_its_node_id() {
    let checkpoint = GapFilledCheckpoint {
        checkpoint_seq: -7,
        checkpoint_time: datetime!(2026-11-29 10:15:30 UTC),
        node_id: "node \"1\"".to_owned(),
    };
    assert_eq!(
        checkpoint.to_json().expect("encodes"),
        r#"{"checkpoint_seq":-7,"checkpoint_time":"2026-11-29T10:15:30Z","node_id":"node \"1\""}"#
    );
}

#[test]
fn an_encode_error_has_gos_text_for_each_payload() {
    let marker = EncodeError::GapMarker {
        seq: seq(12345),
        cause: YearOutOfRange,
    };
    assert_eq!(
        marker.to_string(),
        "encode gap marker for sequence 12345: json: error calling MarshalJSON for type time.Time: Time.MarshalJSON: year outside of range [0,9999]"
    );
    let checkpoint = EncodeError::Checkpoint {
        watermark: seq(2000),
        cause: YearOutOfRange,
    };
    assert_eq!(
        checkpoint.to_string(),
        "encode watermark checkpoint 2000: json: error calling MarshalJSON for type time.Time: Time.MarshalJSON: year outside of range [0,9999]"
    );
}
