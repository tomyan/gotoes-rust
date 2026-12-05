//! Tests for the gap marker row and the no-wait fill message against what
//! Go's `newGapMarkerRow` and `noWaitFillMessage` build, held in
//! `golden/postgres_records.json`.
//!
//! Go's tests of the fill (`gap_fill_hold_test.go`) need a database. The one
//! assertion that does not is in
//! `TestGapFill_GivenANoWaitFill_ThenItIsOneMessageHoldingSetLocalAndTheInsertWithNoBindParameters`:
//! the message holds the `SET LOCAL`, the insert, and the sequence as a
//! literal.

use time::macros::datetime;

use super::{AGGREGATE_TYPE, NO_WAIT_LOCK_TIMEOUT, new_gap_marker_row, no_wait_fill_message};
use crate::TableName;
use crate::fixture_tests::seq;
use crate::golden_tests::{MarkerCase, golden};
use crate::system::EncodeError;
use crate::table_name::tests::table_name;

const ULID: &str = "01JDX3ZK5T9Q8R7S6V5W4X3Y2Z";

/// The golden cases at a sequence of 1 or more. The 38 of 110 below 1
/// have no form since a marker's sequence is a `Seq` (founder decision 36).
fn golden_markers() -> Vec<MarkerCase> {
    let cases: Vec<_> = golden()
        .gap_markers
        .into_iter()
        .filter(|case| case.seq >= 1)
        .collect();
    assert_eq!(cases.len(), 72, "the cases at a sequence of 1 or more");
    cases
}

fn check_row(case: &MarkerCase) {
    let row = new_gap_marker_row(seq(case.seq), &case.processor, case.now.time(), &case.ulid);
    let Some(error) = &case.error else {
        let row = row.expect("Go builds this row");
        assert_eq!(row.id, case.id);
        assert_eq!(row.aggregate_id, case.aggregate_id);
        assert_eq!(row.created, case.now.time());
        assert!(row.created.offset().is_utc(), "created is in UTC");
        assert_eq!(row.data, case.data);
        return;
    };
    assert_eq!(&row.expect_err("Go refuses this time").to_string(), error);
}

#[test]
fn every_golden_row_has_the_fields_go_builds() {
    for case in golden_markers() {
        check_row(&case);
    }
}

/// The table a case's message is built for, and Go's message for that
/// table. Go's generator gives two table names that Go's store refuses when
/// it is built (`"Quote Events"` and `delivery.quote_events`), and the
/// check refuses them here, so no `TableName` holds them; such a case is
/// built for `quote_events` in their place, with the name put in Go's text
/// in their place, so its sequence, time and id are still checked.
fn table_and_message(table: &str, message: &str) -> (TableName, String) {
    if let Ok(accepted) = TableName::try_from(table) {
        return (accepted, message.to_owned());
    }
    assert!(
        ["\"Quote Events\"", "delivery.quote_events"].contains(&table),
        "{table}"
    );
    let from = format!("INSERT INTO {table} (");
    // A case Go refuses has no message.
    let expected = usize::from(!message.is_empty());
    assert_eq!(message.matches(&from).count(), expected, "{message}");
    (
        table_name("quote_events"),
        message.replace(&from, "INSERT INTO quote_events ("),
    )
}

#[test]
fn every_golden_message_is_the_text_go_builds() {
    let mut compared = 0;
    for case in golden_markers() {
        if case.processor != "reader" {
            continue;
        }
        let (table, expected) = table_and_message(&case.table, &case.message);
        let message = no_wait_fill_message(&table, seq(case.seq), case.now.time(), &case.ulid);
        match &case.error {
            None => assert_eq!(message.as_ref(), Ok(&expected), "sequence {}", case.seq),
            Some(error) => assert_eq!(&message.expect_err("Go refuses").to_string(), error),
        }
        compared += 1;
    }
    assert_eq!(
        compared, 45,
        "cases at 1 or more whose processor is the one the message is built with"
    );
}

#[test]
fn the_golden_table_holds_rows_and_messages_built_by_gos_own_functions() {
    let cases = golden().gap_markers;
    let of_kind = |kind: &str| cases.iter().filter(|case| case.kind == kind).count();
    assert_eq!(of_kind("direct row"), 19);
    assert_eq!(of_kind("direct message"), 19);
    assert_eq!(of_kind("composed"), 72);
}

#[test]
fn the_row_for_a_sequence_is_made_of_the_sequence_the_ulid_and_the_time() {
    let now = datetime!(2026-11-29 10:15:30.5 +01:00);
    let row = new_gap_marker_row(seq(7), "reader", now, ULID).expect("encodes");

    assert_eq!(row.id, "gap-7-01JDX3ZK5T9Q8R7S6V5W4X3Y2Z");
    assert_eq!(row.aggregate_id, "gap-7");
    assert_eq!(row.created, datetime!(2026-11-29 09:15:30.5 UTC));
    assert_eq!(
        row.data,
        r#"{"missing_sequence":7,"detected_by":"reader","detected_at":"2026-11-29T09:15:30.5Z"}"#
    );
}

#[test]
fn the_message_is_set_local_then_the_insert_with_every_value_a_literal() {
    let now = datetime!(2026-11-29 10:15:30 UTC);
    let message =
        no_wait_fill_message(&table_name("quote_events"), seq(7), now, ULID).expect("encodes");

    assert_eq!(
        message,
        concat!(
            "SET LOCAL lock_timeout = '1ms';\n",
            "\t\tINSERT INTO quote_events (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n",
            "\t\tOVERRIDING SYSTEM VALUE\n",
            "\t\tVALUES (7, 'gap-7-01JDX3ZK5T9Q8R7S6V5W4X3Y2Z', 'system', '2026-11-29T10:15:30Z', 'gap_marker_v1', 'system', 'gap-7', 'system', ",
            r#"'{"missing_sequence":7,"detected_by":"reader","detected_at":"2026-11-29T10:15:30Z"}')"#,
            "\n\t\tON CONFLICT (seq) DO NOTHING",
        )
    );
    assert!(!message.contains('$'), "no bind parameter");
}

#[test]
fn a_value_holding_a_quote_or_a_backslash_is_quoted_in_the_message() {
    let now = datetime!(2026-11-29 10:15:30 UTC);

    let quoted =
        no_wait_fill_message(&table_name("quote_events"), seq(7), now, "it's").expect("encodes");
    assert!(
        quoted.contains("VALUES (7, 'gap-7-it''s', 'system',"),
        "{quoted}"
    );

    let escaped = no_wait_fill_message(&table_name("quote_events"), seq(7), now, r"back\slash")
        .expect("encodes");
    assert!(
        escaped.contains(r"VALUES (7,  E'gap-7-back\\slash', 'system',"),
        "{escaped}"
    );
}

#[test]
fn the_fixed_values_of_a_marker_row_are_gos() {
    assert_eq!(NO_WAIT_LOCK_TIMEOUT, "1ms");
    assert_eq!(
        NO_WAIT_LOCK_TIMEOUT,
        golden().constants["no_wait_lock_timeout"]
    );
    assert_eq!(AGGREGATE_TYPE, "system");
}

#[test]
fn a_time_go_cannot_encode_is_refused_naming_the_sequence() {
    let now = datetime!(-0001-12-31 23:59:59 UTC);
    let error = new_gap_marker_row(seq(7), "reader", now, ULID).expect_err("year -1");
    assert!(
        matches!(error, EncodeError::GapMarker { seq: at, .. } if at == seq(7)),
        "{error:?}"
    );
    let error =
        no_wait_fill_message(&table_name("quote_events"), seq(8), now, ULID).expect_err("year -1");
    assert!(
        matches!(error, EncodeError::GapMarker { seq: at, .. } if at == seq(8)),
        "{error:?}"
    );
}
