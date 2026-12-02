//! Reading the statement's result rows. No Go test reads `readAppendResult`
//! without a database; its branches that a database never reaches (a
//! position outside the batch, fewer inserted rows than events) are only
//! reachable here.

use gotoes::IdempotencyConflictReason;
use tokio_postgres::types::{FromSql, Type};

use super::quote_event;
use crate::append::error::{AppendError, Duplicate};
use crate::append::prepared::{PreparedEvent, prepare_batch};
use crate::append::result::{JsonbText, ResultRow, read_append_result};

fn inserted(position: i32, seq: i64) -> ResultRow {
    ResultRow {
        kind: "inserted".to_owned(),
        position,
        seq,
        schema_type: None,
        data: None,
    }
}

fn existing(position: i32, seq: i64, schema_type: &str, data: &str) -> ResultRow {
    ResultRow {
        kind: "existing".to_owned(),
        position,
        seq,
        schema_type: Some(schema_type.to_owned()),
        data: Some(data.as_bytes().to_vec()),
    }
}

fn three_events() -> Vec<PreparedEvent> {
    (0..3)
        .map(|i| quote_event(&format!("quote-{i}"), &format!(r#"{{"n":{i}}}"#), &[]))
        .collect()
}

fn read(rows: &[ResultRow], events: &[PreparedEvent]) -> Result<Vec<i64>, AppendError> {
    let batch = prepare_batch(events).expect("prepare");
    read_append_result(rows, &batch)
}

#[test]
fn given_inserted_rows_in_any_order_then_the_sequences_are_in_batch_order() {
    let rows = [inserted(2, 30), inserted(0, 10), inserted(1, 20)];
    assert_eq!(
        read(&rows, &three_events()).expect("read"),
        vec![10, 20, 30]
    );
}

#[test]
fn given_an_existing_row_then_it_is_classified_against_its_own_position() {
    let events = three_events();
    let cases = [
        (
            existing(1, 7, "quote_requested_v1", r#"{"n": 1}"#),
            Duplicate::EventAlreadyExists { sequence: 7 },
        ),
        (
            existing(2, 8, "quote_requested_v1", r#"{"n": 1}"#),
            Duplicate::IdempotencyConflict {
                sequence: 8,
                reason: IdempotencyConflictReason::PayloadDiffers,
            },
        ),
        (
            existing(0, 9, "quote_other_v1", r#"{"n": 0}"#),
            Duplicate::IdempotencyConflict {
                sequence: 9,
                reason: IdempotencyConflictReason::SchemaTypeDiffers,
            },
        ),
    ];
    for (row, duplicate) in cases {
        let rows = [inserted(0, 1), row];
        match read(&rows, &events) {
            Err(AppendError::Duplicate(found)) => assert_eq!(found, duplicate),
            other => panic!("want {duplicate:?}, got {other:?}"),
        }
    }
}

// An existing row with no schema type or data compares as Go's
// sql.NullString and nil RawBytes do: as empty.
#[test]
fn given_an_existing_row_with_nulls_then_it_compares_as_empty() {
    let mut row = existing(0, 4, "", "");
    row.schema_type = None;
    row.data = None;
    let mut event = quote_event("quote-0", "{}", &[]);
    event.schema_type = String::new();
    let error = read(&[row], &[event]).expect_err("a duplicate");
    assert_eq!(
        error.to_string(),
        "idempotency key conflicts with event at sequence 4: payload differs"
    );
}

#[test]
fn given_a_row_naming_a_position_outside_the_batch_then_it_is_refused() {
    for position in [-1, 3, i32::MAX, i32::MIN] {
        let error = read(&[inserted(position, 1)], &three_events()).expect_err("refused");
        assert_eq!(
            error.to_string(),
            format!("append result names batch position {position} of 3")
        );
        assert!(
            matches!(error, AppendError::PositionOutOfRange { position: p, batch_len: 3 } if p == position)
        );
    }
}

#[test]
fn given_fewer_inserted_rows_than_events_then_it_is_refused() {
    for rows in [vec![], vec![inserted(0, 1), inserted(2, 3)]] {
        let error = read(&rows, &three_events()).expect_err("refused");
        assert_eq!(
            error.to_string(),
            format!("append statement inserted {} of 3 events", rows.len())
        );
    }
}

// Go counts every row that is not "existing" as inserted, so a position
// named twice counts twice and four rows for three events are refused.
#[test]
fn given_more_inserted_rows_than_events_then_it_is_refused() {
    let rows = [
        inserted(0, 1),
        inserted(0, 2),
        inserted(1, 3),
        inserted(2, 4),
    ];
    let error = read(&rows, &three_events()).expect_err("refused");
    assert_eq!(error.to_string(), "append statement inserted 4 of 3 events");
}

#[test]
fn given_jsonb_in_the_binary_format_then_its_text_is_read() {
    assert!(JsonbText::accepts(&Type::JSONB));
    assert!(!JsonbText::accepts(&Type::JSON));
    assert!(!JsonbText::accepts(&Type::TEXT));
    let text = JsonbText::from_sql(&Type::JSONB, b"\x01{\"n\": 1}").expect("version 1");
    assert_eq!(text, JsonbText(b"{\"n\": 1}".to_vec()));
    for raw in [&b""[..], b"\x02{}", b"{}"] {
        let error = JsonbText::from_sql(&Type::JSONB, raw).expect_err("refused");
        assert_eq!(error.to_string(), "unsupported jsonb encoding version");
    }
}
