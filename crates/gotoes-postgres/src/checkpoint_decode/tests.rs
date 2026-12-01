//! Tests for decoding a checkpoint's payload against what Go's
//! `json.Unmarshal` into `system.GapFilledCheckpoint` gives, held in
//! `golden/postgres_records.json`.

use time::macros::datetime;

use crate::golden_tests::{REFUSED_THOUGH_GO_ACCEPTS, golden};
use crate::system::GapFilledCheckpoint;

fn decoded(data: &str) -> GapFilledCheckpoint {
    GapFilledCheckpoint::from_json(data).expect("decodes")
}

fn refused(data: &str) -> String {
    GapFilledCheckpoint::from_json(data)
        .expect_err(data)
        .to_string()
}

#[test]
fn every_golden_payload_go_decodes_gives_the_same_three_values() {
    let mut compared = 0;
    for case in golden().checkpoint_loads {
        if REFUSED_THOUGH_GO_ACCEPTS.contains(&case.name.as_str()) {
            continue;
        }
        let (Some(time), Some(node_id)) = (&case.time, &case.node_id) else {
            continue;
        };
        let checkpoint = decoded(&case.data);
        assert_eq!(
            Some(checkpoint.checkpoint_seq),
            case.watermark,
            "{}",
            case.name
        );
        assert_eq!(checkpoint.checkpoint_time, time.time(), "{}", case.name);
        assert_eq!(&checkpoint.node_id, node_id, "{}", case.name);
        compared += 1;
    }
    assert_eq!(compared, 52);
}

#[test]
fn every_golden_payload_go_refuses_is_refused() {
    let mut compared = 0;
    for case in golden().checkpoint_loads {
        if case.error_before_cause.is_some() {
            assert!(
                GapFilledCheckpoint::from_json(&case.data).is_err(),
                "{}",
                case.name
            );
            compared += 1;
        }
    }
    assert_eq!(compared, 65);
}

#[test]
fn an_absent_or_null_field_keeps_gos_zero_value() {
    let zero = GapFilledCheckpoint {
        checkpoint_seq: 0,
        checkpoint_time: datetime!(0001-01-01 00:00:00 UTC),
        node_id: String::new(),
    };
    assert_eq!(decoded("{}"), zero);
    assert_eq!(decoded("null"), zero);
    assert_eq!(
        decoded(r#"{"checkpoint_seq":null,"checkpoint_time":null,"node_id":null}"#),
        zero
    );
}

#[test]
fn each_field_is_read_from_its_own_name() {
    let checkpoint = decoded(
        r#"{"checkpoint_seq":5,"checkpoint_time":"2026-11-29T10:15:30.5+01:00","node_id":"node-1"}"#,
    );
    assert_eq!(checkpoint.checkpoint_seq, 5);
    assert_eq!(
        checkpoint.checkpoint_time,
        datetime!(2026-11-29 09:15:30.5 UTC)
    );
    assert_eq!(checkpoint.node_id, "node-1");
}

#[test]
fn a_dotless_i_or_a_capital_i_with_a_dot_does_not_match_an_i() {
    // Go's folding joins neither letter to an ASCII i, though full case
    // mapping does.
    assert_eq!(decoded("{\"checkpo\u{131}nt_seq\":5}").checkpoint_seq, 0);
    assert_eq!(decoded("{\"checkpo\u{130}nt_seq\":5}").checkpoint_seq, 0);
}

#[test]
fn a_name_matches_whatever_its_case_as_go_folds_it() {
    assert_eq!(decoded(r#"{"CHECKPOINT_SEQ":5}"#).checkpoint_seq, 5);
    assert_eq!(decoded(r#"{"Checkpoint_Seq":5}"#).checkpoint_seq, 5);
    assert_eq!(decoded("{\"checkpoint_\u{17f}eq\":5}").checkpoint_seq, 5);
    assert_eq!(decoded("{\"chec\u{212a}point_seq\":5}").checkpoint_seq, 5);
    assert_eq!(decoded(r#"{"checkpoint\u005fseq":5}"#).checkpoint_seq, 5);
    assert_eq!(decoded(r#"{"NODE_ID":"n"}"#).node_id, "n");
    assert_eq!(
        decoded(r#"{"Checkpoint_Time":"2026-11-29T10:15:30Z"}"#).checkpoint_time,
        datetime!(2026-11-29 10:15:30 UTC)
    );
}

#[test]
fn a_name_that_only_resembles_a_field_is_another_field() {
    for data in [
        r#"{"checkpoint_seq ":5}"#,
        r#"{"CheckpointSeq":5}"#,
        r#"{"checkpoint-seq":5}"#,
        r#"{"checkpoint_seq_":5}"#,
        r#"{"heckpoint_seq":5}"#,
        "{\"checkpoint_se\u{24c6}\":5}",
        r#"{"node_id":5,"x":1}"#.replace("node_id", "node").as_str(),
        r#"{"nested":{"checkpoint_seq":5}}"#,
    ] {
        assert_eq!(decoded(data).checkpoint_seq, 0, "{data}");
    }
}

#[test]
fn a_field_written_twice_takes_the_last_value_that_is_not_null() {
    assert_eq!(
        decoded(r#"{"checkpoint_seq":6,"checkpoint_seq":5}"#).checkpoint_seq,
        5
    );
    assert_eq!(
        decoded(r#"{"checkpoint_seq":5,"checkpoint_seq":null}"#).checkpoint_seq,
        5
    );
    assert_eq!(
        decoded(r#"{"CHECKPOINT_SEQ":6,"checkpoint_seq":5}"#).checkpoint_seq,
        5
    );
    assert_eq!(
        decoded(r#"{"checkpoint_seq":6,"CHECKPOINT_SEQ":5}"#).checkpoint_seq,
        5
    );
    assert_eq!(decoded(r#"{"node_id":"a","node_id":"b"}"#).node_id, "b");
}

#[test]
fn a_sequence_is_an_integer_that_an_int64_holds() {
    assert_eq!(decoded(r#"{"checkpoint_seq":-0}"#).checkpoint_seq, 0);
    assert_eq!(
        decoded(r#"{"checkpoint_seq":9223372036854775807}"#).checkpoint_seq,
        i64::MAX
    );
    assert_eq!(
        decoded(r#"{"checkpoint_seq":-9223372036854775808}"#).checkpoint_seq,
        i64::MIN
    );
    for data in [
        r#"{"checkpoint_seq":9223372036854775808}"#,
        r#"{"checkpoint_seq":-9223372036854775809}"#,
        r#"{"checkpoint_seq":5.0}"#,
        r#"{"checkpoint_seq":5e0}"#,
        r#"{"checkpoint_seq":"5"}"#,
        r#"{"checkpoint_seq":true}"#,
        r#"{"checkpoint_seq":[5]}"#,
        r#"{"checkpoint_seq":{}}"#,
        r#"{"checkpoint_seq":"x","checkpoint_seq":5}"#,
    ] {
        assert!(refused(data).contains("checkpoint_seq"), "{data}");
    }
}

#[test]
fn a_time_is_a_string_holding_an_rfc_3339_time_with_no_escape() {
    for data in [
        r#"{"checkpoint_time":"yesterday"}"#,
        r#"{"checkpoint_time":""}"#,
        r#"{"checkpoint_time":1764411330}"#,
        r#"{"checkpoint_time":{}}"#,
        r#"{"checkpoint_time":true}"#,
        r#"{"checkpoint_time":"2026-11-29T10:15:30\u005a"}"#,
        r#"{"checkpoint_time":" 2026-11-29T10:15:30Z"}"#,
        r#"{"checkpoint_time":"x","checkpoint_time":"2026-11-29T10:15:30Z"}"#,
    ] {
        assert!(refused(data).contains("checkpoint_time"), "{data}");
    }
}

#[test]
fn a_node_id_is_a_string() {
    assert_eq!(
        decoded(r#"{"node_id":"a\"b\\c\u00e9\n"}"#).node_id,
        "a\"b\\c\u{e9}\n"
    );
    assert_eq!(decoded(r#"{"node_id":"\ud800"}"#).node_id, "\u{fffd}");
    for data in [
        r#"{"node_id":7}"#,
        r#"{"node_id":true}"#,
        r#"{"node_id":["n"]}"#,
    ] {
        assert!(refused(data).contains("node_id"), "{data}");
    }
}

#[test]
fn only_an_object_or_null_is_a_checkpoint() {
    for data in [
        r#""not a checkpoint""#,
        "5",
        "true",
        "false",
        "[]",
        r#"[{"checkpoint_seq":5}]"#,
    ] {
        assert!(GapFilledCheckpoint::from_json(data).is_err(), "{data}");
    }
}

#[test]
fn a_value_of_another_type_is_refused_saying_what_a_checkpoint_is() {
    let text = refused(r#""not a checkpoint""#);
    assert!(text.contains("a checkpoint object or null"), "{text}");
}

#[test]
fn text_that_is_not_one_json_value_is_refused_wherever_the_fault_is() {
    for data in [
        "",
        "  ",
        "{",
        r#"{"checkpoint_seq":5} x"#,
        r#"{"checkpoint_seq":5}{"checkpoint_seq":5}"#,
        r#"{"checkpoint_seq":5,}"#,
        r#"{"checkpoint_seq":05}"#,
        r#"{"checkpoint_seq":5,"note":tru}"#,
        r#"{"checkpoint_seq":5,"note":"\x"}"#,
    ] {
        assert!(GapFilledCheckpoint::from_json(data).is_err(), "{data:?}");
    }
}

#[test]
fn fields_the_type_does_not_have_are_passed_over() {
    let data = r#"{"carrier":"north","checkpoint_seq":5,"price":12.5,"quotes":[1,{"a":null}],"\ud800":"\ud800"}"#;
    assert_eq!(decoded(data).checkpoint_seq, 5);
}

#[test]
fn only_the_bare_word_null_stores_nothing() {
    assert_eq!(decoded(r#"{"node_id":"null"}"#).node_id, "null");
    assert_eq!(
        decoded(r#"{"checkpoint_seq":5,"checkpoint_seq": null }"#).checkpoint_seq,
        5
    );
    assert!(GapFilledCheckpoint::from_json(r#"{"checkpoint_seq":"null"}"#).is_err());
    assert!(GapFilledCheckpoint::from_json(r#"{"checkpoint_time":"null"}"#).is_err());
}

/// Go: the limit is `maxNestingDepth` in `encoding/json`; the golden table
/// holds the cases on each side of it.
#[test]
fn a_field_may_nest_one_level_less_than_gos_ten_thousand() {
    let nested = |levels: usize| {
        let (open, close) = ("[".repeat(levels), "]".repeat(levels));
        format!(r#"{{"checkpoint_seq":5,"note":{open}{close}}}"#)
    };
    assert_eq!(decoded(&nested(9_999)).checkpoint_seq, 5);
    assert_eq!(
        refused(&nested(10_000)),
        "exceeded max depth at line 1 column 20028"
    );
    let in_the_sequence = format!(
        r#"{{"checkpoint_seq":{}}}"#,
        "[".repeat(10_000) + &"]".repeat(10_000)
    );
    assert!(refused(&in_the_sequence).starts_with("exceeded max depth"));
}
