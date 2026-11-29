//! The crate against Go, case by case. `golden/sse.json` is written by
//! `scripts/gen-golden` from what Go's package `sse` exports.
//! `golden/sse_internal.json` records what its unexported functions return
//! and is written by hand with `golden/gen/sse_gen_test.go.txt`.

use std::time::Duration;

use gotoes::QueryOptions;
use serde::Deserialize;
use time::OffsetDateTime;

use crate::{
    CloseReason, DEFAULT_MAX_CONNECTION_DURATION, DEFAULT_WRITE_TIMEOUT, ObservationType,
    RequestRefusal, StreamSettings, event_frame, heartbeat_frame, resume_after, stream_options,
};

const EXPORTED: &str = include_str!("../../../golden/sse.json");
const INTERNAL: &str = include_str!("../../../golden/sse_internal.json");

/// The order of the options in a mask and in a recorded set of options.
const OPTIONS: [&str; 10] = [
    "since_sequence",
    "from_interval",
    "from_time",
    "from_now",
    "from_latest_schema_type",
    "stream",
    "latest_n",
    "to_sequence",
    "from_primary",
    "at_least_sequence",
];

/// Options as the Go generators write them, in the order of `OPTIONS`: the
/// interval in nanoseconds, the time in seconds after the Unix epoch.
type Recorded = (
    Option<i64>,
    Option<u64>,
    Option<i64>,
    bool,
    Option<String>,
    bool,
    Option<u32>,
    Option<i64>,
    bool,
    Option<i64>,
);

fn from_recorded(recorded: Recorded) -> QueryOptions {
    let at = |seconds| OffsetDateTime::from_unix_timestamp(seconds).expect("a time Go wrote");
    QueryOptions {
        since_sequence: recorded.0,
        from_interval: recorded.1.map(Duration::from_nanos),
        from_time: recorded.2.map(at),
        from_now: recorded.3,
        from_latest_schema_type: recorded.4,
        stream: recorded.5,
        latest_n: recorded.6,
        to_sequence: recorded.7,
        from_primary: recorded.8,
        at_least_sequence: recorded.9,
    }
}

/// The options whose bits are set in `mask`, with the generators'
/// "typical" values.
fn options_for(mask: u32) -> QueryOptions {
    let set = |bit: u32| mask & (1 << bit) != 0;
    let recorded: Recorded = (
        set(0).then_some(3),
        set(1).then_some(60_000_000_000),
        set(2).then_some(3600),
        set(3),
        set(4).then(|| "quote_received".to_owned()),
        set(5),
        set(6).then_some(2),
        set(7).then_some(9),
        set(8),
        set(9).then_some(7),
    );
    from_recorded(recorded)
}

fn bytes(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2), "an odd number of hex digits");
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("two hex digits"))
        .collect()
}

#[derive(Deserialize)]
struct FrameCase {
    sequence: i64,
    schema_type: String,
    data_hex: String,
    frame_hex: String,
}

#[derive(Deserialize)]
struct StreamCase {
    mask: u32,
    last_event_id: Option<String>,
    options: Option<Recorded>,
    #[serde(default)]
    status: u16,
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct ResumeCase {
    mask: u32,
    sequence: i64,
    options: Recorded,
}

#[derive(Deserialize)]
struct Internal {
    options: Vec<String>,
    heartbeat_hex: String,
    frames: Vec<FrameCase>,
    stream: Vec<StreamCase>,
    resume: Vec<ResumeCase>,
}

fn internal() -> Internal {
    let table: Internal = serde_json::from_str(INTERNAL).expect("golden/sse_internal.json decodes");
    assert_eq!(table.options, OPTIONS, "the order of the options in a mask");
    assert_eq!(table.frames.len(), 7 + 11 * 18 + 1, "frames");
    assert_eq!(table.stream.len(), 2 * 1024 + 21 * 41, "stream cases");
    assert_eq!(table.resume.len(), 1024 + 4 * 5, "resume cases");
    table
}

#[derive(Deserialize)]
struct Named {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Exported {
    close_reasons: Vec<Named>,
    observation_types: Vec<Named>,
    default_max_connection_duration_ns: u64,
    default_write_timeout_ns: u64,
    options: Vec<String>,
    errors: Vec<String>,
    /// Heartbeat, maximum connection duration and write timeout in
    /// nanoseconds, the mask of the query options, and an index into
    /// `errors`.
    config: Vec<(u64, u64, u64, u32, usize)>,
}

fn exported() -> Exported {
    let table: Exported = serde_json::from_str(EXPORTED).expect("golden/sse.json decodes");
    assert_eq!(table.options, OPTIONS, "the order of the options in a mask");
    assert_eq!(table.config.len(), 3 * 1024 + 12 + 96, "config cases");
    assert_eq!(table.errors.len(), 5, "accepted and four refusals");
    table
}

#[test]
fn given_the_heartbeat_frame_then_it_is_gos() {
    assert_eq!(heartbeat_frame(), bytes(&internal().heartbeat_hex));
}

#[test]
fn given_each_event_then_its_frame_is_gos() {
    for case in internal().frames {
        let frame = event_frame(case.sequence, &case.schema_type, &bytes(&case.data_hex));
        assert_eq!(
            frame,
            bytes(&case.frame_hex),
            "sequence {}, schema type {:?}, data {}",
            case.sequence,
            case.schema_type,
            case.data_hex
        );
    }
}

#[test]
fn given_each_configuration_and_last_event_id_then_the_stream_options_are_gos() {
    let mut refused = 0;
    for case in internal().stream {
        let want = match case.options {
            Some(recorded) => Ok(from_recorded(recorded)),
            None => Err(RequestRefusal {
                status: case.status,
                message: case.message,
            }),
        };
        refused += usize::from(want.is_err());
        let configured = options_for(case.mask);
        let got = stream_options(&configured, case.last_event_id.as_deref());
        assert_eq!(got, want, "{configured:?} with {:?}", case.last_event_id);
    }
    assert_eq!(
        refused,
        21 * 29,
        "the IDs Go refuses, for each of 21 configurations"
    );
}

#[test]
fn given_each_configuration_and_sequence_then_the_resumed_options_are_gos() {
    for case in internal().resume {
        let configured = options_for(case.mask);
        let got = resume_after(configured.clone(), case.sequence);
        assert_eq!(
            got,
            from_recorded(case.options),
            "{configured:?} after {}",
            case.sequence
        );
    }
}

fn close_reason(go_name: &str) -> CloseReason {
    match go_name {
        "CloseReasonRequestCancelled" => CloseReason::RequestCancelled,
        "CloseReasonMaxDuration" => CloseReason::MaxDuration,
        "CloseReasonWriteTimeout" => CloseReason::WriteTimeout,
        "CloseReasonWriteError" => CloseReason::WriteError,
        "CloseReasonStreamEnded" => CloseReason::StreamEnded,
        "CloseReasonStreamError" => CloseReason::StreamError,
        "CloseReasonMarshalError" => CloseReason::MarshalError,
        other => panic!("Go has a close reason Rust does not: {other}"),
    }
}

fn observation_type(go_name: &str) -> ObservationType {
    match go_name {
        "ObservationConnectionOpened" => ObservationType::ConnectionOpened,
        "ObservationConnectionClosed" => ObservationType::ConnectionClosed,
        "ObservationEventSent" => ObservationType::EventSent,
        "ObservationHeartbeatSent" => ObservationType::HeartbeatSent,
        other => panic!("Go has an observation type Rust does not: {other}"),
    }
}

#[test]
fn given_each_close_reason_then_its_text_is_gos() {
    let mut seen = Vec::new();
    for named in exported().close_reasons {
        let reason = close_reason(&named.name);
        assert_eq!(reason.as_str(), named.value, "{}", named.name);
        assert_eq!(reason.to_string(), named.value, "{}", named.name);
        assert!(!seen.contains(&reason), "{} is listed twice", named.name);
        seen.push(reason);
    }
    assert_eq!(seen.len(), 7, "every close reason");
}

#[test]
fn given_each_observation_type_then_its_text_is_gos() {
    let mut seen = Vec::new();
    for named in exported().observation_types {
        let kind = observation_type(&named.name);
        assert_eq!(kind.as_str(), named.value, "{}", named.name);
        assert_eq!(kind.to_string(), named.value, "{}", named.name);
        assert!(!seen.contains(&kind), "{} is listed twice", named.name);
        seen.push(kind);
    }
    assert_eq!(seen.len(), 4, "every observation type");
}

#[test]
fn given_the_default_limits_then_they_are_gos() {
    let table = exported();
    assert_eq!(
        DEFAULT_MAX_CONNECTION_DURATION,
        Duration::from_nanos(table.default_max_connection_duration_ns)
    );
    assert_eq!(
        DEFAULT_WRITE_TIMEOUT,
        Duration::from_nanos(table.default_write_timeout_ns)
    );
}

// Go's NewHandler takes the defaults and then validates; so does this.
#[test]
fn given_each_configuration_when_validated_then_the_result_is_gos() {
    let table = exported();
    for &(heartbeat, maximum, write, mask, error) in &table.config {
        let settings = StreamSettings {
            heartbeat: Duration::from_nanos(heartbeat),
            max_connection_duration: Duration::from_nanos(maximum),
            write_timeout: Duration::from_nanos(write),
            query_options: options_for(mask),
        };
        let refusal = settings
            .clone()
            .with_defaults()
            .validate()
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert_eq!(refusal, table.errors[error], "{settings:?}");
        let unchanged = settings.validate().err().map(|error| error.to_string());
        assert_eq!(
            unchanged.unwrap_or_default(),
            table.errors[error],
            "{settings:?}"
        );
    }
}
