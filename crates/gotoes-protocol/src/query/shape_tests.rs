//! The shape of a query as a whole: text that is not one JSON object,
//! queries with nothing set, the edges of each field's values, and the
//! messages of the refusals this crate words itself.

use gotoes::{Filter, QueryOptions};

use super::refusal_tests::refused;
use super::{QueryDecodeError, decode, decode_query};

#[test]
fn given_text_that_is_not_one_json_object_then_it_is_refused() {
    let not_an_object: [&[u8]; 22] = [
        b"",
        b" ",
        b"null",
        b"true",
        b"1",
        b"\"a\"",
        b"[]",
        b"[[],{}]",
        b"[null,null]",
        b"[[{}],{\"from_now\":true}]",
        b"{",
        b"{\"filters\":[]",
        b"{} {}",
        b"{}{}",
        b"{}x",
        b"{},",
        b"{\"filters\":[],}",
        b"{'filters':[]}",
        b"{filters:[]}",
        b"\xEF\xBB\xBF{}",
        b"{\"options\":{\"from_latest_schema_type\":\"\xFF\"}}",
        b"{\"options\":{\"from_latest_schema_type\":\"\\ud800\"}}",
    ];
    for text in not_an_object {
        for stream in [false, true] {
            let decoded = decode_query(text, stream);
            assert!(
                matches!(decoded, Err(QueryDecodeError::InvalidRequest(_))),
                "{:?}: {decoded:?}",
                String::from_utf8_lossy(text)
            );
        }
    }
}

#[test]
fn given_no_fields_or_white_space_around_them_then_the_query_decodes_to_nothing_set() {
    let nothing = Ok((Vec::new(), QueryOptions::default()));
    for text in [
        "{}",
        " {\n} ",
        r#"{"filters":[]}"#,
        r#"{"options":{}}"#,
        r#"{"options":{},"filters":[]}"#,
    ] {
        assert_eq!(decode_query(text.as_bytes(), false), nothing, "{text}");
    }
    let one_empty_filter = Ok((vec![Filter::default()], QueryOptions::default()));
    for text in [
        r#"{"filters":[{}]}"#,
        r#"{"filters":[{"owners":[],"namespace":"","aggregate_ids":[],"schema_types":[]}]}"#,
    ] {
        assert_eq!(
            decode_query(text.as_bytes(), false),
            one_empty_filter,
            "{text}"
        );
    }
}

#[test]
fn given_flags_that_are_false_then_they_are_not_set() {
    let text = br#"{"options":{"from_now":false,"from_primary":false}}"#;
    for stream in [false, true] {
        let expected = QueryOptions {
            stream,
            ..QueryOptions::default()
        };
        assert_eq!(decode_query(text, stream), Ok((Vec::new(), expected)));
    }
}

#[test]
fn given_values_at_the_edges_of_each_field_then_they_decode() {
    let text = br#"{"options":{"since_sequence":-9223372036854775808,"to_sequence":9223372036854775807,"latest_n":1,"at_least_sequence":0}}"#;
    let (_, options) = decode::unvalidated(text).expect("decodes");
    assert_eq!(options.since_sequence, Some(i64::MIN));
    assert_eq!(options.to_sequence, Some(i64::MAX));
    assert_eq!(options.latest_n, Some(1));
    assert_eq!(options.at_least_sequence, Some(0));
}

#[test]
fn given_the_longest_interval_and_the_earliest_time_then_they_decode() {
    let text = br#"{"options":{"latest_n":100,"from_interval_ms":18446744073709551615,"from_time":"0000-01-01T00:00:00Z"}}"#;
    let (_, options) = decode::unvalidated(text).expect("decodes");
    assert_eq!(options.latest_n, Some(100));
    assert_eq!(
        options.from_interval,
        Some(std::time::Duration::from_millis(u64::MAX))
    );
    assert_eq!(
        options.from_time,
        Some(
            time::OffsetDateTime::from_unix_timestamp(-62_167_219_200)
                .expect("the first second of year 0")
        )
    );
    let (_, options) =
        decode::unvalidated(br#"{"options":{"from_interval_ms":0}}"#).expect("decodes");
    assert_eq!(options.from_interval, Some(std::time::Duration::ZERO));
}

#[test]
fn given_a_refused_latest_n_or_from_time_then_the_message_names_the_field_and_the_value() {
    assert_eq!(
        refused(r#"{"options":{"latest_n":0}}"#),
        "options.latest_n must be from 1 to 100; it is 0"
    );
    assert_eq!(
        refused(r#"{"options":{"latest_n":101}}"#),
        "options.latest_n must be from 1 to 100; it is 101"
    );
    assert_eq!(
        refused(r#"{"options":{"from_time":"2026-11-29T11:15:30+01:00"}}"#),
        "options.from_time must be an RFC 3339 time in UTC ending Z; it is \"2026-11-29T11:15:30+01:00\""
    );
}

#[test]
fn given_a_shape_refusal_and_options_the_store_would_refuse_then_the_shape_is_reported() {
    let text = r#"{"options":{"since_sequence":1,"from_now":true,"latest_n":0}}"#;
    assert_eq!(
        refused(text),
        "options.latest_n must be from 1 to 100; it is 0"
    );
}
