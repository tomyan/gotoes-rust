//! The option `limit` (founder decision 87): its JSON form, read strictly
//! as `PROTOCOL.md` section 2 reads a request, and its conversion to
//! `gotoes::QueryOptions::limit`, with every start, `latest_n`,
//! `to_sequence` and a live query. Go has no such option, so no Go test is
//! ported here.

use std::num::NonZeroU32;

use gotoes::{Delivery, QueryOptions, Start};
use time::macros::datetime;

use super::{QueryOptionsError, QueryRequest, QueryRequestOptions};
use crate::support_tests::seq;

fn decode(text: &str) -> Result<QueryRequest, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

fn with_limit(limit: i64) -> QueryRequestOptions {
    QueryRequestOptions {
        limit: Some(limit),
        ..QueryRequestOptions::default()
    }
}

#[test]
fn given_a_limit_of_any_integer_then_it_is_read() {
    for value in [i64::MIN, -1, 0, 1, 7, i64::from(u32::MAX) + 1, i64::MAX] {
        let text = format!(r#"{{"options": {{"limit": {value}}}}}"#);
        assert_eq!(decode(&text).unwrap().options.limit, Some(value), "{text}");
    }
}

#[test]
fn given_a_limit_that_is_not_an_integer_then_the_refusal_names_it() {
    for written in [
        "7.0",
        "1e0",
        "-0",
        "\"7\"",
        "true",
        "[7]",
        "9223372036854775808",
    ] {
        let text = format!(r#"{{"options": {{"limit": {written}}}}}"#);
        let message = decode(&text).expect_err(&text);
        assert!(message.contains("`options.limit`"), "{text}: {message}");
    }
}

#[test]
fn given_a_limit_written_twice_then_it_is_refused() {
    let message = decode(r#"{"options": {"limit": 1, "limit": 2}}"#).unwrap_err();
    assert!(message.contains("options.limit"), "{message}");
}

#[test]
fn given_a_null_limit_then_it_is_absent() {
    let request = decode(r#"{"options": {"limit": null}}"#).unwrap();
    assert_eq!(request.options.limit, None);
}

#[test]
fn given_a_limit_when_encoded_then_it_is_written_and_read_back() {
    let options = QueryRequestOptions {
        since_sequence: Some(4),
        limit: Some(3),
        ..QueryRequestOptions::default()
    };
    let text = serde_json::to_string(&options).unwrap();
    assert_eq!(text, r#"{"since_sequence":4,"limit":3}"#);
    let request = QueryRequest {
        options,
        ..QueryRequest::default()
    };
    let again = decode(&serde_json::to_string(&request).unwrap()).unwrap();
    assert_eq!(again, request);
    let none = serde_json::to_string(&QueryRequestOptions::default()).unwrap();
    assert_eq!(none, "{}");
}

#[test]
fn given_a_limit_from_1_to_u32_max_then_it_is_the_options_limit() {
    for value in [1, 2, 1000, u32::MAX] {
        let options = QueryOptions::try_from(with_limit(i64::from(value))).unwrap();
        assert_eq!(options, QueryOptions::default().with_limit(count(value)));
        let live = with_limit(i64::from(value)).into_live().unwrap();
        assert_eq!(live.limit, Some(count(value)));
        assert_eq!(live.delivery, Delivery::Live);
    }
    assert_eq!(
        QueryOptions::try_from(QueryRequestOptions::default())
            .unwrap()
            .limit,
        None
    );
}

#[test]
fn given_a_limit_below_1_then_it_is_refused_with_its_value() {
    for value in [0, -1, i64::MIN] {
        assert_eq!(
            QueryOptions::try_from(with_limit(value)),
            Err(QueryOptionsError::LimitBelowOne(value))
        );
        assert_eq!(
            with_limit(value).into_live(),
            Err(QueryOptionsError::LimitBelowOne(value))
        );
    }
    assert_eq!(
        QueryOptionsError::LimitBelowOne(0).to_string(),
        "the query option limit must be 1 or above; it is 0"
    );
}

#[test]
fn given_a_limit_above_u32_max_then_it_is_refused_with_its_value() {
    for value in [i64::from(u32::MAX) + 1, i64::MAX] {
        assert_eq!(
            QueryOptions::try_from(with_limit(value)),
            Err(QueryOptionsError::LimitTooLarge(value))
        );
        assert_eq!(
            with_limit(value).into_live(),
            Err(QueryOptionsError::LimitTooLarge(value))
        );
    }
    assert_eq!(
        QueryOptionsError::LimitTooLarge(4_294_967_296).to_string(),
        "the query option limit must be at most 4294967295; it is 4294967296"
    );
}

/// Options with the fields `set` sets.
fn wire(set: impl FnOnce(&mut QueryRequestOptions)) -> QueryRequestOptions {
    let mut options = QueryRequestOptions::default();
    set(&mut options);
    options
}

/// Each start selector, and `latest_n`, with the start it is.
fn starts() -> Vec<(QueryRequestOptions, Start)> {
    let time = datetime!(2026-12-05 09:00 UTC);
    let minute = std::time::Duration::from_mins(1);
    let schema = "quote_received_v1";
    vec![
        (QueryRequestOptions::default(), Start::Beginning),
        (
            wire(|o| o.since_sequence = Some(3)),
            Start::AfterSeq(seq(3)),
        ),
        (wire(|o| o.from_time = Some(time)), Start::Time(time)),
        (
            wire(|o| o.from_interval = Some(minute)),
            Start::Interval(minute),
        ),
        (wire(|o| o.from_now = true), Start::Now),
        (
            wire(|o| o.from_latest_schema_type = Some(schema.to_owned())),
            Start::LatestOfSchemaType(schema.to_owned()),
        ),
        (wire(|o| o.latest_n = Some(5)), Start::LatestN(count(5))),
    ]
}

#[test]
fn given_a_limit_with_each_start_and_a_to_sequence_then_all_are_kept() {
    for (wire, start) in starts() {
        let wire = QueryRequestOptions {
            limit: Some(2),
            to_sequence: Some(9),
            ..wire
        };
        let expected = QueryOptions::default()
            .with_start(start)
            .with_to_seq(seq(9))
            .with_limit(count(2));
        assert_eq!(QueryOptions::try_from(wire.clone()), Ok(expected.clone()));
        let live = expected.with_delivery(Delivery::Live);
        assert_eq!(wire.into_live(), Ok(live));
    }
}

#[test]
fn given_a_limit_out_of_range_and_an_earlier_refusal_then_the_earlier_is_given() {
    let conflict = QueryRequestOptions {
        since_sequence: Some(1),
        from_now: true,
        limit: Some(0),
        ..QueryRequestOptions::default()
    };
    assert_eq!(
        QueryOptions::try_from(conflict),
        Err(QueryOptionsError::StartSelectorConflict)
    );
    let to_sequence = QueryRequestOptions {
        to_sequence: Some(0),
        limit: Some(0),
        ..QueryRequestOptions::default()
    };
    assert_eq!(
        QueryOptions::try_from(to_sequence),
        Err(QueryOptionsError::ToSequenceBelowOne(0))
    );
    let latest = QueryRequestOptions {
        latest_n: Some(i64::MAX),
        limit: Some(i64::MAX),
        ..QueryRequestOptions::default()
    };
    assert_eq!(
        QueryOptions::try_from(latest),
        Err(QueryOptionsError::LatestNTooLarge(i64::MAX))
    );
}
