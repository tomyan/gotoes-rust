//! The JSON form of the query request (`PROTOCOL.md` section 6, as slice W2
//! copied it: `golden/protocol_query_examples.json` on the branch
//! `ccr-db1906cb-kak5qg`), read strictly as section 2 reads a request. Go
//! has no wire form of a query, so no Go test is ported here.

use time::macros::datetime;

use super::{QueryFilter, QueryRequest, QueryRequestOptions};

fn decode(text: &str) -> Result<QueryRequest, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

fn refusal(text: &str) -> String {
    decode(text).expect_err(text)
}

#[test]
fn given_the_example_of_section_6_then_it_decodes_field_for_field() {
    let request = decode(
        r#"{"filters": [{"owners": ["team:demo"], "namespace": "orders",
            "schema_types": ["order_placed_v1"], "aggregate_type": "order",
            "aggregate_ids": ["o-1", "o-2"]}],
            "options": {"since_sequence": 100, "to_sequence": 500}}"#,
    )
    .unwrap();
    assert_eq!(
        request,
        QueryRequest {
            filters: vec![QueryFilter {
                owners: vec!["team:demo".to_owned()],
                namespace: Some("orders".to_owned()),
                schema_types: vec!["order_placed_v1".to_owned()],
                aggregate_type: Some("order".to_owned()),
                aggregate_ids: vec!["o-1".to_owned(), "o-2".to_owned()],
            }],
            options: QueryRequestOptions {
                since_sequence: Some(100),
                to_sequence: Some(500),
                ..QueryRequestOptions::default()
            },
        }
    );
}

#[test]
fn given_every_option_then_each_is_read() {
    let request = decode(
        r#"{"options": {"since_sequence": -4, "from_time": "2026-12-05T09:00:00+02:00",
            "from_interval_ms": 1500, "from_now": true,
            "from_latest_schema_type": "quote_received_v1", "latest_n": 3,
            "to_sequence": 9, "from_primary": true, "at_least_sequence": 0, "limit": 5}}"#,
    )
    .unwrap();
    assert_eq!(
        request.options,
        QueryRequestOptions {
            since_sequence: Some(-4),
            from_time: Some(datetime!(2026-12-05 09:00 +02:00)),
            from_interval: Some(std::time::Duration::from_millis(1500)),
            from_now: true,
            from_latest_schema_type: Some("quote_received_v1".to_owned()),
            latest_n: Some(3),
            to_sequence: Some(9),
            from_primary: true,
            at_least_sequence: Some(0),
            limit: Some(5),
        }
    );
    assert!(request.filters.is_empty());
}

#[test]
fn given_absent_or_null_fields_then_they_are_absent() {
    for text in [
        "{}",
        r#"{"filters": null, "options": null}"#,
        r#"{"filters": [], "options": {}}"#,
    ] {
        assert_eq!(decode(text).unwrap(), QueryRequest::default(), "{text}");
    }
    let nulls = decode(
        r#"{"filters": [{"owners": null, "namespace": null, "schema_types": null,
            "aggregate_type": null, "aggregate_ids": null}],
            "options": {"since_sequence": null, "from_time": null, "from_interval_ms": null,
            "from_now": null, "from_latest_schema_type": null, "latest_n": null,
            "to_sequence": null, "from_primary": null, "at_least_sequence": null,
            "limit": null}}"#,
    )
    .unwrap();
    assert_eq!(nulls.filters, [QueryFilter::default()]);
    assert_eq!(nulls.options, QueryRequestOptions::default());
}

#[test]
fn given_a_field_the_section_does_not_define_then_it_is_refused_by_name() {
    let cases = [
        (r#"{"stream": true}"#, "unknown field `stream`"),
        (
            r#"{"options": {"stream": true}}"#,
            "unknown field `options.stream`",
        ),
        (
            r#"{"options": {"from_interval": 5}}"#,
            "unknown field `options.from_interval`",
        ),
        (
            r#"{"filters": [{"owner": "x"}]}"#,
            "unknown field `filters[0].owner`",
        ),
        (
            r#"{"filters": [{}, {"namespaces": []}]}"#,
            "unknown field `filters[1].namespaces`",
        ),
    ];
    for (text, expected) in cases {
        assert!(
            refusal(text).contains(expected),
            "{text}: {}",
            refusal(text)
        );
    }
}

#[test]
fn given_a_field_written_twice_then_it_is_refused() {
    for text in [
        r#"{"options": {}, "options": {}}"#,
        r#"{"options": {"latest_n": 1, "latest_n": 2}}"#,
        r#"{"filters": [{"namespace": "a", "namespace": "b"}]}"#,
    ] {
        let message = refusal(text);
        assert!(
            message.contains("twice") || message.contains("duplicate"),
            "{text}: {message}"
        );
    }
}

/// A body with a value of the wrong type or range, and the path its
/// refusal names.
const WRONG_VALUES: [(&str, &str); 19] = [
    (r#"{"filters": {}}"#, "filters"),
    (r#"{"filters": [7]}"#, "filters[0]"),
    (
        r#"{"filters": [{"owners": "team:demo"}]}"#,
        "filters[0].owners",
    ),
    (
        r#"{"filters": [{"owners": ["a", null]}]}"#,
        "filters[0].owners",
    ),
    (
        r#"{"filters": [{"aggregate_ids": [1]}]}"#,
        "filters[0].aggregate_ids",
    ),
    (
        r#"{"filters": [{"schema_types": [true]}]}"#,
        "filters[0].schema_types",
    ),
    (r#"{"filters": [{"namespace": 1}]}"#, "filters[0].namespace"),
    (
        r#"{"filters": [{"aggregate_type": []}]}"#,
        "filters[0].aggregate_type",
    ),
    (r#"{"options": []}"#, "options"),
    (
        r#"{"options": {"since_sequence": "7"}}"#,
        "options.since_sequence",
    ),
    (r#"{"options": {"from_now": 1}}"#, "options.from_now"),
    (
        r#"{"options": {"from_primary": "true"}}"#,
        "options.from_primary",
    ),
    (
        r#"{"options": {"from_latest_schema_type": 5}}"#,
        "options.from_latest_schema_type",
    ),
    (r#"{"options": {"from_time": 5}}"#, "options.from_time"),
    (
        r#"{"options": {"from_time": "yesterday"}}"#,
        "options.from_time",
    ),
    (
        r#"{"options": {"from_interval_ms": -1}}"#,
        "options.from_interval_ms",
    ),
    (
        r#"{"options": {"latest_n": 9223372036854775808}}"#,
        "options.latest_n",
    ),
    (
        r#"{"options": {"to_sequence": 9223372036854775808}}"#,
        "options.to_sequence",
    ),
    (
        r#"{"options": {"at_least_sequence": 1.5}}"#,
        "options.at_least_sequence",
    ),
];

#[test]
fn given_a_value_of_the_wrong_type_then_the_refusal_names_its_path() {
    let cases = WRONG_VALUES;
    for (text, path) in cases {
        let message = refusal(text);
        assert!(message.contains(&format!("`{path}`")), "{text}: {message}");
    }
}

#[test]
fn given_an_integer_written_with_a_fraction_an_exponent_or_a_minus_zero_then_it_is_refused() {
    for field in [
        "since_sequence",
        "to_sequence",
        "at_least_sequence",
        "from_interval_ms",
        "latest_n",
    ] {
        for written in ["7.0", "1e0", "-0"] {
            let text = format!(r#"{{"options": {{"{field}": {written}}}}}"#);
            let message = refusal(&text);
            assert!(
                message.contains(&format!("`options.{field}`")),
                "{text}: {message}"
            );
        }
    }
}

#[test]
fn given_a_body_that_is_not_one_object_then_it_is_refused() {
    for text in ["", "[]", "null", "7", r#"{"options": {}} {}"#] {
        assert!(decode(text).is_err(), "{text}");
    }
}

#[test]
fn given_a_request_when_encoded_then_empty_fields_are_left_out_and_it_decodes_back() {
    assert_eq!(
        serde_json::to_string(&QueryRequest::default()).unwrap(),
        r#"{"options":{}}"#
    );
    let request = QueryRequest {
        filters: vec![QueryFilter {
            owners: vec!["carrier:acme".to_owned()],
            aggregate_type: Some("delivery".to_owned()),
            ..QueryFilter::default()
        }],
        options: QueryRequestOptions {
            from_time: Some(datetime!(2026-12-05 09:00 +02:00)),
            from_now: false,
            from_primary: true,
            from_interval: Some(std::time::Duration::from_millis(2500)),
            ..QueryRequestOptions::default()
        },
    };
    let text = serde_json::to_string(&request).unwrap();
    assert_eq!(
        text,
        r#"{"filters":[{"owners":["carrier:acme"],"aggregate_type":"delivery"}],"options":{"from_time":"2026-12-05T07:00:00Z","from_interval_ms":2500,"from_primary":true}}"#
    );
    let back = decode(&text).unwrap();
    assert_eq!(back.filters, request.filters);
    assert_eq!(
        back.options.from_time,
        Some(datetime!(2026-12-05 07:00 UTC))
    );
    assert_eq!(
        back.options.from_interval,
        Some(std::time::Duration::from_millis(2500)),
    );
}

#[test]
fn given_an_interval_that_is_not_whole_milliseconds_when_encoded_then_it_is_refused() {
    for interval in [
        std::time::Duration::from_micros(2_500_700),
        std::time::Duration::from_nanos(1),
        std::time::Duration::MAX,
    ] {
        let refused = QueryRequestOptions {
            from_interval: Some(interval),
            ..QueryRequestOptions::default()
        };
        let message = serde_json::to_string(&refused).unwrap_err().to_string();
        assert!(
            message.starts_with("from_interval must be a whole number of milliseconds"),
            "{message}"
        );
    }
    let most = QueryRequestOptions {
        from_interval: Some(std::time::Duration::from_millis(u64::MAX)),
        ..QueryRequestOptions::default()
    };
    assert_eq!(
        serde_json::to_string(&most).unwrap(),
        r#"{"from_interval_ms":18446744073709551615}"#
    );
}

#[test]
fn given_an_interval_of_whole_milliseconds_when_encoded_and_decoded_then_it_is_the_same() {
    let request = QueryRequest {
        options: QueryRequestOptions {
            from_interval: Some(std::time::Duration::from_millis(1500)),
            ..QueryRequestOptions::default()
        },
        ..QueryRequest::default()
    };
    let again = decode(&serde_json::to_string(&request).unwrap()).unwrap();
    assert_eq!(again, request);
}

// `PROTOCOL.md` section 6, v1: `latest_n` is any integer, "0 or below is
// unset, as the stores treat it".
#[test]
fn given_a_latest_n_of_any_integer_then_it_is_read() {
    for value in [-1, 0, i64::MIN, 4_294_967_296, i64::MAX] {
        let text = format!(r#"{{"options": {{"latest_n": {value}}}}}"#);
        assert_eq!(
            decode(&text).unwrap().options.latest_n,
            Some(value),
            "{text}"
        );
    }
}
