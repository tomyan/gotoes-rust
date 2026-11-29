//! The query object: what `encode_query` writes, what `decode_query` reads,
//! and that reading is the inverse of writing for every valid pair.

use std::time::Duration;

use gotoes::{Filter, QueryOptions, QueryOptionsError};
use time::OffsetDateTime;

use super::{QueryDecodeError, decode_query, encode_query};

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// 2026-11-29T10:15:30.5Z.
pub(super) fn half_past() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(1_795_947_330_500_000_000).expect("a time held")
}

pub(super) fn full_filter() -> Filter {
    Filter {
        owners: strings(&["team:demo", "team:ops"]),
        namespace: "delivery".to_owned(),
        schema_types: strings(&["quote_received_v1", "quote_accepted_v1"]),
        aggregate_type: Some("quote".to_owned()),
        aggregate_ids: strings(&["quote-1", "quote-2", "quote-3"]),
    }
}

/// 2026-11-29T10:15:30.123456789Z: every fraction digit differs.
pub(super) fn to_the_nanosecond() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(1_795_947_330_123_456_789).expect("a time held")
}

/// The filter that matches everything, with one change.
fn filter_with(change: impl FnOnce(&mut Filter)) -> Filter {
    let mut filter = Filter::default();
    change(&mut filter);
    filter
}

/// No options, with one change.
fn options_with(change: impl FnOnce(&mut QueryOptions)) -> QueryOptions {
    let mut options = QueryOptions::default();
    change(&mut options);
    options
}

/// Filters that differ in one field each.
fn single_filters() -> Vec<Filter> {
    vec![
        Filter::default(),
        full_filter(),
        filter_with(|filter| filter.owners = strings(&["*"])),
        filter_with(|filter| filter.owners = strings(&[""])),
        filter_with(|filter| filter.namespace = "delivery".to_owned()),
        filter_with(|filter| filter.schema_types = strings(&["quote_received_v1"])),
        filter_with(|filter| filter.aggregate_type = Some("quote".to_owned())),
        filter_with(|filter| filter.aggregate_type = Some(String::new())),
        filter_with(|filter| filter.aggregate_ids = strings(&["quote-1", "quote-1"])),
        filter_with(|filter| filter.owners = strings(&["引用 \"é\"\n", "a/b?c&d=e+f%20"])),
    ]
}

/// Lists of filters: none, each single filter alone, and several.
fn filter_lists() -> Vec<Vec<Filter>> {
    let mut lists = vec![Vec::new()];
    lists.extend(single_filters().into_iter().map(|filter| vec![filter]));
    lists.push(vec![Filter::default(), full_filter(), Filter::default()]);
    lists.push(vec![
        filter_with(|filter| filter.namespace = "delivery".to_owned()),
        filter_with(|filter| filter.namespace = "billing".to_owned()),
    ]);
    lists.push(single_filters());
    lists.push(vec![Filter::default(); 70]);
    lists
}

/// Options with no start, each start selector alone with several values,
/// and `latest_n` alone.
fn starts() -> Vec<QueryOptions> {
    let schema_type = |name: &str| Some(name.to_owned());
    vec![
        QueryOptions::default(),
        options_with(|options| options.since_sequence = Some(100)),
        options_with(|options| options.since_sequence = Some(0)),
        options_with(|options| options.since_sequence = Some(i64::MAX)),
        options_with(|options| options.since_sequence = Some(i64::MIN)),
        options_with(|options| options.from_time = Some(half_past())),
        options_with(|options| options.from_time = Some(to_the_nanosecond())),
        options_with(|options| options.from_time = Some(OffsetDateTime::UNIX_EPOCH)),
        options_with(|options| options.from_interval = Some(Duration::from_millis(1500))),
        options_with(|options| options.from_interval = Some(Duration::ZERO)),
        options_with(|options| options.from_interval = Some(Duration::from_millis(u64::MAX))),
        options_with(|options| options.from_now = true),
        options_with(|options| options.from_latest_schema_type = schema_type("quote_received_v1")),
        options_with(|options| options.from_latest_schema_type = schema_type("")),
        options_with(|options| options.latest_n = Some(1)),
        options_with(|options| options.latest_n = Some(42)),
        options_with(|options| options.latest_n = Some(100)),
    ]
}

/// Options that `validate` accepts for a historical query and for a live
/// one: each of [`starts`], without and with `to_sequence`.
fn options_for_either_route() -> Vec<QueryOptions> {
    let mut all = starts();
    for start in starts() {
        for to in [500, 0, -1, i64::MAX] {
            all.push(QueryOptions {
                to_sequence: Some(to),
                ..start.clone()
            });
        }
    }
    all
}

/// The same with the two options a historical query alone may carry.
fn options_for_historical_only() -> Vec<QueryOptions> {
    options_for_either_route()
        .into_iter()
        .flat_map(|options| {
            [
                QueryOptions {
                    from_primary: true,
                    ..options.clone()
                },
                QueryOptions {
                    at_least_sequence: Some(7),
                    ..options.clone()
                },
                QueryOptions {
                    at_least_sequence: Some(0),
                    ..options.clone()
                },
                QueryOptions {
                    from_primary: true,
                    at_least_sequence: Some(i64::MAX),
                    ..options
                },
            ]
        })
        .collect()
}

fn assert_round_trip(filters: &[Filter], options: &QueryOptions) {
    assert_eq!(
        options.validate(),
        Ok(()),
        "the test's options are valid: {options:?}"
    );
    let text = encode_query(filters, options).expect("valid options encode");
    let decoded = decode_query(text.as_bytes(), options.stream);
    assert_eq!(decoded, Ok((filters.to_vec(), options.clone())), "{text}");
}

#[test]
fn given_valid_filters_and_options_when_encoded_and_decoded_then_they_are_the_same() {
    let filter_lists = filter_lists();
    for options in options_for_either_route() {
        for stream in [false, true] {
            let options = QueryOptions {
                stream,
                ..options.clone()
            };
            for filters in &filter_lists {
                assert_round_trip(filters, &options);
            }
        }
    }
    for options in options_for_historical_only() {
        assert_round_trip(&filter_lists[2], &options);
    }
}

#[test]
fn given_the_route_when_decoded_then_stream_is_what_the_route_says() {
    let text = br#"{"options":{"since_sequence":3}}"#;
    let (_, historical) = decode_query(text, false).expect("decodes");
    let (_, live) = decode_query(text, true).expect("decodes");
    assert!(!historical.stream);
    assert!(live.stream);
    assert_eq!(
        live,
        QueryOptions {
            stream: true,
            ..historical
        }
    );
}

/// `PROTOCOL.md`, section 7: "`from_primary` and `at_least_sequence` are
/// refused, as the store refuses them on a live query."
#[test]
fn given_a_live_query_with_a_historical_only_option_when_decoded_then_the_stores_refusal_is_carried()
 {
    let cases = [
        (
            r#"{"options":{"from_primary":true}}"#,
            QueryOptionsError::FromPrimaryOnLiveQuery,
            "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
        ),
        (
            r#"{"options":{"at_least_sequence":7}}"#,
            QueryOptionsError::AtLeastSequenceOnLiveQuery,
            "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
        ),
        (
            r#"{"options":{"at_least_sequence":0}}"#,
            QueryOptionsError::AtLeastSequenceOnLiveQuery,
            "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
        ),
    ];
    for (text, refusal, message) in cases {
        let error = decode_query(text.as_bytes(), true).expect_err("refused on a live query");
        assert_eq!(
            error,
            QueryDecodeError::InvalidQueryOptions(refusal),
            "{text}"
        );
        assert_eq!(error.kind(), "invalid_query_options");
        assert_eq!(error.to_string(), message);
        assert!(
            decode_query(text.as_bytes(), false).is_ok(),
            "historical: {text}"
        );
    }
    let unset = br#"{"options":{"from_primary":false,"at_least_sequence":null}}"#;
    assert!(
        decode_query(unset, true).is_ok(),
        "false and null are not set"
    );
}

#[test]
fn given_options_the_store_refuses_on_either_route_when_decoded_then_the_message_is_the_stores() {
    let conflict = "start selectors cannot be combined";
    let cases = [
        (
            r#"{"options":{"since_sequence":1,"from_now":true}}"#,
            conflict,
        ),
        (r#"{"options":{"from_now":true,"latest_n":5}}"#, conflict),
        (
            r#"{"options":{"from_interval_ms":0,"from_latest_schema_type":""}}"#,
            conflict,
        ),
        (
            r#"{"options":{"from_time":"2026-11-29T10:15:30Z","since_sequence":0}}"#,
            conflict,
        ),
    ];
    for (text, message) in cases {
        for stream in [false, true] {
            let error = decode_query(text.as_bytes(), stream).expect_err("refused");
            assert_eq!(error.kind(), "invalid_query_options", "{text}");
            assert_eq!(error.to_string(), message, "{text}");
        }
    }
    let negative = br#"{"options":{"at_least_sequence":-3}}"#;
    let error = decode_query(negative, false).expect_err("refused");
    assert_eq!(
        error,
        QueryDecodeError::InvalidQueryOptions(QueryOptionsError::NegativeAtLeastSequence(-3))
    );
    assert_eq!(
        error.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -3"
    );
}

#[test]
fn given_a_shape_refusal_then_its_kind_is_invalid_request_and_its_text_is_the_message() {
    let error = QueryDecodeError::InvalidRequest("the body is not JSON".to_owned());
    assert_eq!(error.kind(), "invalid_request");
    assert_eq!(error.to_string(), "the body is not JSON");
    let source: &dyn std::error::Error = &error;
    assert!(source.source().is_none());
}
