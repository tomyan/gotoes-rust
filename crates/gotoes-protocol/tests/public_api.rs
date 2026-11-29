//! Uses the crate as a server and a client do: only through its public
//! items. Every other test is inside the crate and would still pass if an
//! item here stopped being public.

use std::time::Duration;

use gotoes::{Filter, QueryOptions, QueryOptionsError};
use gotoes_protocol::{
    HEARTBEAT_INTERVALS_UNTIL_CLOSED, HEARTBEAT_MS_HEADER, LineErrorBody, QueryDecodeError,
    QueryEncodeError, QueryLine, RECONNECT_WAIT_FACTOR, RECONNECT_WAIT_INITIAL, RECONNECT_WAIT_MAX,
    decode_query, decode_query_parameter, encode_query, encode_query_parameter,
};
use serde_json::{Map, Value};
use time::OffsetDateTime;

fn quote_filter() -> Filter {
    Filter {
        namespace: "delivery".to_owned(),
        schema_types: vec!["quote_received_v1".to_owned()],
        ..Filter::default()
    }
}

#[test]
fn given_only_public_items_then_a_historical_query_crosses_the_wire() {
    let options = QueryOptions {
        since_sequence: Some(100),
        to_sequence: Some(500),
        ..QueryOptions::default()
    };
    let body: String = encode_query(&[quote_filter()], &options).expect("encodes");
    let decoded: (Vec<Filter>, QueryOptions) =
        decode_query(body.as_bytes(), false).expect("decodes");
    assert_eq!(decoded, (vec![quote_filter()], options));
}

#[test]
fn given_only_public_items_then_a_live_query_crosses_the_wire_in_the_parameter() {
    let options = QueryOptions {
        from_now: true,
        stream: true,
        ..QueryOptions::default()
    };
    let text = encode_query(&[quote_filter()], &options).expect("encodes");
    let parameter: String = encode_query_parameter(&text);
    assert!(parameter.starts_with("%7B%22filters%22"), "{parameter}");
    let received: String = decode_query_parameter(&parameter).expect("the parameter decodes");
    let decoded = decode_query(received.as_bytes(), true).expect("decodes");
    assert_eq!(decoded, (vec![quote_filter()], options));
}

#[test]
fn given_only_public_items_then_a_shape_refusal_has_its_kind_and_message() {
    let shape: QueryDecodeError = decode_query(br#"{"colour":"red"}"#, false).expect_err("refused");
    let QueryDecodeError::InvalidRequest(message) = &shape else {
        panic!("an undefined field is an invalid request; got {shape:?}");
    };
    assert!(message.contains("`colour`"), "{message}");
    assert_eq!(shape.kind(), "invalid_request");
    assert_eq!(&shape.to_string(), message);
    let parameter = decode_query_parameter("%7").expect_err("refused");
    assert!(matches!(parameter, QueryDecodeError::InvalidRequest(_)));
}

#[test]
fn given_only_public_items_then_an_options_refusal_has_its_kind_and_the_stores_message() {
    let live = decode_query(br#"{"options":{"from_primary":true}}"#, true).expect_err("refused");
    let refusal = QueryOptionsError::FromPrimaryOnLiveQuery;
    assert_eq!(live, QueryDecodeError::InvalidQueryOptions(refusal.clone()));
    assert_eq!(live.kind(), "invalid_query_options");
    assert_eq!(live.to_string(), refusal.to_string());
    let as_error: Box<dyn std::error::Error> = Box::new(live.clone());
    assert_eq!(as_error.to_string(), live.to_string());
}

#[test]
fn given_only_public_items_then_each_encode_refusal_carries_its_value() {
    let none = QueryOptions::default;
    let cases: [(QueryOptions, QueryEncodeError); 3] = [
        (
            QueryOptions {
                latest_n: Some(101),
                ..none()
            },
            QueryEncodeError::LatestNOutOfRange(101),
        ),
        (
            QueryOptions {
                from_interval: Some(Duration::from_nanos(5)),
                ..none()
            },
            QueryEncodeError::FromIntervalNotWholeMilliseconds(Duration::from_nanos(5)),
        ),
        (
            QueryOptions {
                from_time: Some(
                    time::PrimitiveDateTime::MAX
                        .assume_offset(time::UtcOffset::from_hms(-2, 0, 0).expect("an offset")),
                ),
                ..none()
            },
            QueryEncodeError::FromTimeOutsideUtcYears(
                time::PrimitiveDateTime::MAX
                    .assume_offset(time::UtcOffset::from_hms(-2, 0, 0).expect("an offset")),
            ),
        ),
    ];
    for (options, refusal) in cases {
        let error = encode_query(&[], &options).expect_err("the wire has no value for it");
        assert_eq!(error, refusal);
        assert_eq!(error.clone(), refusal);
        let as_error: Box<dyn std::error::Error> = Box::new(error);
        assert!(!as_error.to_string().is_empty());
    }
}

const EVENT_TEXT: &str = r#"{"metadata":{"seq":7,"id":"quote-event-1","owner":"team:demo","created":"2026-11-29T10:15:30Z","schema_type":"quote_received_v1","aggregate_type":"quote","aggregate_id":"quote-1","namespace":"delivery","origin":{"actor":"user:42"}},"data":{"price":2.50}}"#;

fn store_closed() -> LineErrorBody {
    let mut fields: Map<String, Value> = Map::new();
    fields.insert("sequence".to_owned(), Value::from(12));
    LineErrorBody {
        kind: "store_closed".to_owned(),
        message: "the store is closed".to_owned(),
        fields,
    }
}

/// Writes `line`, requires `text`, and reads it back.
fn written_and_read(line: &QueryLine, text: &str) -> Result<QueryLine, serde_json::Error> {
    let written: String = line.to_line()?;
    assert_eq!(written, text);
    assert_eq!(serde_json::to_string(line)?, text);
    assert_eq!(format!("{:?}", line.clone()), format!("{line:?}"));
    serde_json::from_str(text)
}

#[test]
fn given_only_public_items_then_an_event_line_is_written_and_read() {
    let event: gotoes::Event = serde_json::from_str(EVENT_TEXT).expect("an event decodes");
    let text = format!(r#"{{"event":{EVENT_TEXT}}}"#);
    let line = written_and_read(&QueryLine::Event(event.clone()), &text).expect("written and read");
    let QueryLine::Event(received) = line else {
        panic!("an event line is read as an event");
    };
    assert_eq!(received.metadata, event.metadata);
    let created = OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("a time");
    assert_eq!(received.metadata.created, created);
    assert_eq!(received.data.get(), r#"{"price":2.50}"#);
}

#[test]
fn given_only_public_items_then_a_done_line_is_written_and_read() {
    let read = written_and_read(&QueryLine::Done, r#"{"done":true}"#).expect("written and read");
    assert!(matches!(read, QueryLine::Done), "{read:?}");
}

#[test]
fn given_only_public_items_then_an_error_line_is_written_and_read() {
    let text = r#"{"error":{"kind":"store_closed","message":"the store is closed","sequence":12}}"#;
    let line = written_and_read(&QueryLine::Error(store_closed()), text).expect("written and read");
    let QueryLine::Error(received) = line else {
        panic!("an error line is read as an error");
    };
    assert_eq!(received, store_closed());
    assert_eq!(received.clone(), received);
    assert_eq!(format!("{received:?}"), format!("{:?}", store_closed()));
    assert_eq!(received.kind, "store_closed");
    assert_eq!(received.message, "the store is closed");
    assert_eq!(received.fields.get("sequence"), Some(&Value::from(12)));
}

#[test]
fn given_only_public_items_then_the_stream_numbers_are_the_documents() {
    let header: &str = HEARTBEAT_MS_HEADER;
    assert_eq!(header, "GoToES-Heartbeat-Ms");
    let intervals: u32 = HEARTBEAT_INTERVALS_UNTIL_CLOSED;
    assert_eq!(intervals, 3);
    let (initial, factor, longest): (Duration, u32, Duration) = (
        RECONNECT_WAIT_INITIAL,
        RECONNECT_WAIT_FACTOR,
        RECONNECT_WAIT_MAX,
    );
    assert_eq!(initial * factor, Duration::from_millis(200));
    assert_eq!(longest, Duration::from_secs(5));
}
