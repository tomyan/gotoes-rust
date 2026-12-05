//! Tests for the checkpoint row against what Go's `checkpointID`,
//! `recordWatermark` and `loadPersistedWatermark` write and read, held in
//! `golden/postgres_records.json`.
//!
//! Go's tests of these (`reserved_key_test.go`, `watermark_guard_test.go`,
//! `watermark_persistence_test.go`) need a database; the rows they insert
//! are cases of the golden table, named after the Go test file.

use std::error::Error as _;

use time::macros::datetime;

use super::{
    AGGREGATE_ID, AGGREGATE_TYPE, ID_PREFIX, checkpoint_data, checkpoint_id,
    watermark_of_checkpoint,
};
use crate::TableName;
use crate::fixture_tests::seq;
use crate::golden_tests::{CheckpointCase, LoadCase, REFUSED_THOUGH_GO_ACCEPTS, golden};
use crate::system::{EncodeError, NAMESPACE, OWNER};
use crate::table_name::tests::table_name;

const FIVE: &str = "contiguous-00000000000000000005";

/// The golden checkpoints of a watermark of 1 or more. The 14 of 38 below
/// 1 have no form since a watermark is a `Seq` (founder decision 36).
fn golden_checkpoints() -> Vec<CheckpointCase> {
    let cases: Vec<_> = golden()
        .checkpoints
        .into_iter()
        .filter(|case| case.watermark >= 1)
        .collect();
    assert_eq!(
        cases.len(),
        24,
        "the checkpoints of a watermark of 1 or more"
    );
    cases
}

#[test]
fn every_golden_watermark_has_the_id_go_gives_it() {
    for case in golden_checkpoints() {
        assert_eq!(checkpoint_id(seq(case.watermark)), case.id);
    }
}

#[test]
fn every_golden_checkpoint_has_the_payload_go_writes() {
    for case in golden_checkpoints() {
        let data = checkpoint_data(seq(case.watermark), case.now.time());
        match &case.error {
            None => assert_eq!(
                data.as_ref(),
                Ok(&case.data),
                "watermark {}",
                case.watermark
            ),
            Some(error) => assert_eq!(&data.expect_err("Go refuses").to_string(), error),
        }
    }
}

#[test]
fn an_id_is_the_prefix_and_twenty_digits() {
    assert_eq!(checkpoint_id(seq(1)), "contiguous-00000000000000000001");
    assert_eq!(checkpoint_id(seq(5)), FIVE);
    assert_eq!(checkpoint_id(seq(12345)), "contiguous-00000000000000012345");
    assert_eq!(
        checkpoint_id(seq(i64::MAX)),
        "contiguous-09223372036854775807"
    );
    for watermark in [1, 9, 10, 99, 100, 999_999_999_999_999_999, i64::MAX] {
        let id = checkpoint_id(seq(watermark));
        let digits = id.strip_prefix("contiguous-").expect("the prefix");
        assert_eq!(digits.len(), 20, "{id}");
        assert!(digits.bytes().all(|byte| byte.is_ascii_digit()), "{id}");
    }
}

/// Founder decision 36: Go reads a stored checkpoint of 0 with its own id
/// as the watermark 0, which is no watermark here.
#[test]
fn a_stored_checkpoint_of_zero_with_its_own_id_is_no_watermark() {
    let read = watermark_of_checkpoint(
        "contiguous-00000000000000000000",
        3,
        &table_name("quote_events"),
        r#"{"checkpoint_seq":0}"#,
    );
    assert_eq!(read.expect("Go reads it"), None);
}

/// Founder decision 36: Go reads a stored checkpoint below 0 with its own
/// id, whose sign is one of the twenty characters, as that watermark. Here
/// it is refused naming the row.
#[test]
fn a_stored_checkpoint_below_zero_with_its_own_id_is_refused_naming_the_row() {
    for (id, claimed) in [
        ("contiguous--0000000000000000005", -5),
        ("contiguous--0000000000000000001", -1),
        ("contiguous--9223372036854775808", i64::MIN),
    ] {
        let data = format!(r#"{{"checkpoint_seq":{claimed}}}"#);
        let error = watermark_of_checkpoint(id, 3, &table_name("quote_events"), &data)
            .expect_err("below 0");
        assert_eq!(
            error.to_string(),
            format!(
                "watermark checkpoint \"{id}\" at sequence 3 in quote_events claims sequence {claimed}, which is below 0"
            )
        );
        assert!(error.source().is_none());
    }
}

/// A stored checkpoint below 0 whose id is not its own is the mismatch Go
/// reports, with Go's text.
#[test]
fn a_stored_checkpoint_below_zero_with_another_id_is_the_mismatch_go_reports() {
    let error = watermark_of_checkpoint(
        "contiguous-00000000000000000005",
        3,
        &table_name("quote_events"),
        r#"{"checkpoint_seq":-5}"#,
    )
    .expect_err("not the id of -5");
    assert_eq!(
        error.to_string(),
        "watermark checkpoint \"contiguous-00000000000000000005\" at sequence 3 in quote_events claims sequence -5"
    );
}

/// Go: `TestWatermark_GivenCheckpointsWithDifferentDigitCounts_WhenANewStoreReads_ThenItStartsFromTheHighest`
/// reads the highest id from a database. What makes that the highest
/// watermark is that ids order as their watermarks do.
#[test]
fn ids_order_as_their_watermarks_do() {
    let watermarks = [
        1,
        9,
        10,
        99,
        100,
        999,
        1000,
        99_999,
        100_000,
        i64::MAX - 1,
        i64::MAX,
    ];
    for pair in watermarks.windows(2) {
        assert!(
            checkpoint_id(seq(pair[0])) < checkpoint_id(seq(pair[1])),
            "{pair:?}"
        );
    }
}

#[test]
fn the_fixed_values_of_a_checkpoint_row_are_gos() {
    assert_eq!(ID_PREFIX, "contiguous-");
    assert_eq!(ID_PREFIX, golden().constants["checkpoint_id_prefix"]);
    assert_eq!((AGGREGATE_TYPE, AGGREGATE_ID), ("watermark", "contiguous"));
    assert_eq!((OWNER, NAMESPACE), ("system", "system"));
}

/// The columns of the checkpoint insert in Go's `recordWatermark` and the
/// value written for each, read from the Go source by the generator.
#[test]
fn the_fixed_values_are_the_ones_gos_insert_writes() {
    let insert = golden().checkpoint_insert;
    let written = |column: &str| insert[column].clone();
    assert_eq!(written("owner"), format!("'{OWNER}'"));
    assert_eq!(written("namespace"), format!("'{NAMESPACE}'"));
    assert_eq!(written("aggregate_type"), format!("'{AGGREGATE_TYPE}'"));
    assert_eq!(written("aggregate_id"), format!("'{AGGREGATE_ID}'"));
    assert_eq!(insert.len(), 9, "eight columns and the conflict key");
}

#[test]
fn the_payload_is_the_watermark_the_time_in_utc_and_an_empty_node_id() {
    let data = checkpoint_data(seq(2000), datetime!(2026-11-29 10:15:30.5 +01:00));
    assert_eq!(
        data.expect("encodes"),
        r#"{"checkpoint_seq":2000,"checkpoint_time":"2026-11-29T09:15:30.5Z","node_id":""}"#
    );
}

#[test]
fn a_time_go_cannot_encode_is_refused_naming_the_watermark() {
    let error =
        checkpoint_data(seq(2000), datetime!(-0001-12-31 23:59:59 UTC)).expect_err("year -1");
    assert!(
        matches!(error, EncodeError::Checkpoint { watermark, .. } if watermark == seq(2000)),
        "{error:?}"
    );
}

/// The table a case is read from, and the case with its texts as Go would
/// write them for that table. Go's generator gives two table names that
/// Go's store refuses when it is built (`"Quote Events"` and
/// `delivery.quote_events`), and the check refuses them here, so no
/// `TableName` holds them; such a case is read from `quote_events` in their
/// place, with the name put in Go's texts in their place, so its id and
/// payload are still checked.
fn table_for(case: &LoadCase) -> (TableName, LoadCase) {
    if let Ok(table) = TableName::try_from(case.table.as_str()) {
        return (table, case.clone());
    }
    assert!(
        ["\"Quote Events\"", "delivery.quote_events"].contains(&case.table.as_str()),
        "{}",
        case.table
    );
    let in_place =
        |text: &String| text.replace(&format!(" in {} ", case.table), " in quote_events ");
    let mut substituted = case.clone();
    substituted.table = "quote_events".to_owned();
    substituted.error = case.error.as_ref().map(in_place);
    substituted.error_before_cause = case.error_before_cause.as_ref().map(in_place);
    (table_name("quote_events"), substituted)
}

/// Checks one case, and says whether its table name was put in another's
/// place ([`table_for`]).
fn check_load(case: &LoadCase) -> bool {
    let (table, substituted) = table_for(case);
    let in_place = substituted.table != case.table;
    let case = &substituted;
    let read = watermark_of_checkpoint(&case.id, case.seq, &table, &case.data);
    let Some(go_error) = &case.error else {
        let go = case.watermark.expect("Go read a watermark");
        if go < 0 {
            let error = read.expect_err(&case.name);
            assert!(
                error.to_string().ends_with(", which is below 0"),
                "{}: {error}",
                case.name
            );
            return in_place;
        }
        let expected = (go > 0).then(|| seq(go));
        assert_eq!(read.ok(), Some(expected), "{}", case.name);
        return in_place;
    };
    let error = read.expect_err(&case.name);
    let Some(before_cause) = &case.error_before_cause else {
        assert_eq!(&error.to_string(), go_error, "{}", case.name);
        assert!(error.source().is_none(), "{}", case.name);
        return in_place;
    };
    let source = error
        .source()
        .expect("a row that does not decode has a cause");
    assert_eq!(
        error.to_string(),
        format!("{before_cause}{source}"),
        "{}",
        case.name
    );
    in_place
}

#[test]
fn every_golden_stored_checkpoint_is_read_as_go_reads_it() {
    let (mut read, mut none, mut below_zero) = (0, 0, 0);
    let (mut mismatched, mut undecodable, mut refused_table) = (0, 0, 0);
    for case in golden().checkpoint_loads {
        if REFUSED_THOUGH_GO_ACCEPTS.contains(&case.name.as_str()) {
            continue;
        }
        if check_load(&case) {
            refused_table += 1;
        }
        match (&case.error, &case.error_before_cause) {
            (None, _) if case.watermark < Some(0) => below_zero += 1,
            (None, _) if case.watermark == Some(0) => none += 1,
            (None, _) => read += 1,
            (Some(_), None) => mismatched += 1,
            (Some(_), Some(_)) => undecodable += 1,
        }
    }
    assert_eq!(
        (
            read,
            none,
            below_zero,
            mismatched,
            undecodable,
            refused_table
        ),
        (41, 9, 2, 21, 65, 68)
    );
}

#[test]
fn the_four_times_go_accepts_outside_rfc_3339_are_refused_as_not_decoding() {
    let mut refused = 0;
    for case in golden().checkpoint_loads {
        if !REFUSED_THOUGH_GO_ACCEPTS.contains(&case.name.as_str()) {
            continue;
        }
        assert_eq!(case.watermark, Some(5), "Go reads {}", case.name);
        let (table, case) = table_for(&case);
        let error =
            watermark_of_checkpoint(&case.id, case.seq, &table, &case.data).expect_err(&case.name);
        let start = format!(
            "watermark checkpoint \"{}\" at sequence {} in {} does not decode: ",
            case.id, case.seq, case.table
        );
        assert!(error.to_string().starts_with(&start), "{error}");
        refused += 1;
    }
    assert_eq!(refused, 4);
}

/// Go: `TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_WhenRead_ThenTheReadFailsNamingTheRow`.
#[test]
fn a_payload_that_does_not_decode_fails_the_read_naming_the_row() {
    let data = r#"{"checkpoint_seq":"not a number"}"#;
    let error = watermark_of_checkpoint("contiguous-bad", 3, &table_name("quote_events"), data)
        .expect_err("a string is not a sequence");

    let text = error.to_string();
    let start =
        "watermark checkpoint \"contiguous-bad\" at sequence 3 in quote_events does not decode: ";
    assert!(text.starts_with(start), "{text}");
    assert!(text.len() > start.len(), "the cause follows");
    assert!(error.source().is_some());
}

/// Go: `TestWatermark_GivenACheckpointWhoseIdAndPayloadDisagree_WhenRead_ThenTheReadFailsNamingTheRow`.
#[test]
fn an_id_and_a_payload_that_disagree_fail_the_read_naming_the_row() {
    let error = watermark_of_checkpoint(
        FIVE,
        3,
        &table_name("quote_events"),
        r#"{"checkpoint_seq":99999}"#,
    )
    .expect_err("the id is of 5");

    assert_eq!(
        error.to_string(),
        "watermark checkpoint \"contiguous-00000000000000000005\" at sequence 3 in quote_events claims sequence 99999"
    );
    assert!(error.source().is_none());
}

#[test]
fn only_the_exact_id_of_the_claimed_sequence_agrees() {
    let data = r#"{"checkpoint_seq":5}"#;
    let read = |id: &str| watermark_of_checkpoint(id, 3, &table_name("quote_events"), data).ok();
    assert_eq!(read(FIVE), Some(Some(seq(5))));
    for id in [
        "contiguous-0000000000000000005",
        "contiguous-000000000000000000005",
        "contiguous-5",
        "contiguous-+0000000000000000005",
        "contiguous-00000000000000000005 ",
        " contiguous-00000000000000000005",
        "Contiguous-00000000000000000005",
        "00000000000000000005",
        "contiguous-00000000000000000006",
        "",
    ] {
        assert_eq!(read(id), None, "{id:?}");
    }
}

#[test]
fn the_id_in_an_error_is_quoted_as_go_quotes_it() {
    let error = watermark_of_checkpoint("a\"b\\c\n\u{a0}", 3, &table_name("quote_events"), "{}")
        .expect_err("not the id of 0");
    assert_eq!(
        error.to_string(),
        r#"watermark checkpoint "a\"b\\c\n\u00a0" at sequence 3 in quote_events claims sequence 0"#
    );
}
