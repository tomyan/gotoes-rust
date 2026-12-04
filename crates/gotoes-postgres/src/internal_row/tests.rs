//! Tests for the internal-row predicate against Go's `isInternalRow`, held
//! in `golden/postgres_records.json`, and the rows of the fixture in Go's
//! `query_match_test.go`.

use gotoes::{EventMetadata, Origin, Seq};
use time::macros::datetime;

use super::is_internal_row;
use crate::golden_tests::golden;

fn row(owner: &str, namespace: &str, aggregate_type: &str, schema_type: &str) -> EventMetadata {
    EventMetadata {
        seq: Seq::try_from(7).expect("7 is a sequence"),
        id: "row-7".to_owned(),
        owner: owner.to_owned(),
        created: datetime!(2026-11-29 10:15:30 UTC),
        schema_type: schema_type.to_owned(),
        aggregate_type: aggregate_type.to_owned(),
        aggregate_id: "quote-1".to_owned(),
        namespace: namespace.to_owned(),
        erasure: None,
        origin: Origin::default(),
    }
}

#[test]
fn every_golden_row_is_internal_exactly_when_go_says_so() {
    let mut internal = 0;
    for case in golden().internal_rows {
        let mut metadata = row(
            &case.owner,
            &case.namespace,
            &case.aggregate_type,
            &case.schema_type,
        );
        metadata.aggregate_id.clone_from(&case.aggregate_id);
        assert_eq!(is_internal_row(&metadata), case.internal, "{metadata:?}");
        internal += usize::from(case.internal);
    }
    assert_eq!(internal, 123);
}

/// Go: `matchFixture` in `query_match_test.go`, whose test
/// `TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes`
/// names the shapes; the agreement test that uses the rows needs a database.
#[test]
fn the_rows_of_gos_fixture_are_sorted_as_its_comment_says() {
    let marker = "gap_marker_v1";
    let checkpoint = "gap_filled_checkpoint_v1";
    // Rows 2 and 3: the two internal shapes. Row 12: a gap marker in
    // another namespace.
    assert!(is_internal_row(&row("system", "system", "system", marker)));
    assert!(is_internal_row(&row(
        "system",
        "system",
        "watermark",
        checkpoint
    )));
    assert!(is_internal_row(&row(
        "system", "delivery", "system", marker
    )));
    // Row 4: owner system but not internal. Row 5: the checkpoint schema
    // type under another owner. Row 1: an ordinary row.
    assert!(!is_internal_row(&row(
        "system",
        "system",
        "other",
        "quote_received_v1"
    )));
    assert!(!is_internal_row(&row(
        "default",
        "delivery",
        "watermark",
        checkpoint
    )));
    assert!(!is_internal_row(&row(
        "default",
        "delivery",
        "quote",
        "quote_received_v1"
    )));
}

#[test]
fn a_gap_marker_is_internal_only_under_owner_system() {
    assert!(is_internal_row(&row(
        "system",
        "delivery",
        "quote",
        "gap_marker_v1"
    )));
    assert!(!is_internal_row(&row(
        "default",
        "system",
        "system",
        "gap_marker_v1"
    )));
    assert!(!is_internal_row(&row(
        "System",
        "system",
        "system",
        "gap_marker_v1"
    )));
    assert!(!is_internal_row(&row(
        "",
        "system",
        "system",
        "gap_marker_v1"
    )));
}

#[test]
fn a_checkpoint_is_internal_only_under_the_stores_key() {
    let checkpoint = "gap_filled_checkpoint_v1";
    assert!(is_internal_row(&row(
        "system",
        "system",
        "watermark",
        checkpoint
    )));
    assert!(!is_internal_row(&row(
        "default",
        "system",
        "watermark",
        checkpoint
    )));
    assert!(!is_internal_row(&row(
        "system",
        "delivery",
        "watermark",
        checkpoint
    )));
    assert!(!is_internal_row(&row(
        "system",
        "system",
        "checkpoint",
        checkpoint
    )));
    assert!(!is_internal_row(&row(
        "system",
        "system",
        "watermark",
        "quote_received_v1"
    )));
}

#[test]
fn the_aggregate_id_and_the_other_fields_do_not_decide() {
    let mut metadata = row("system", "system", "watermark", "gap_filled_checkpoint_v1");
    metadata.aggregate_id = "not-contiguous".to_owned();
    metadata.id = "anything".to_owned();
    assert!(is_internal_row(&metadata));
}
