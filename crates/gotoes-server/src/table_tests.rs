//! The crate against Go, case by case. `golden/sse.json` is written by
//! `scripts/gen-golden` from what Go's package `sse` exports.
//! `golden/sse_internal.json` records what its unexported functions return
//! and is written by hand with `golden/gen/sse_gen_test.go.txt`.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Delivery, HistoricalRead, QueryOptions, Seq, Start};
use serde::Deserialize;
use time::OffsetDateTime;

use crate::{
    CloseReason, DEFAULT_MAX_CONNECTION_DURATION, DEFAULT_WRITE_TIMEOUT, ObservationType,
    RequestRefusal, StreamSettings, event_frame, heartbeat_frame, resume_after, stream_options,
};

/// Counts of the cases each table test runs and skips, from the tables.
const REFUSED: usize = 576;
const WITHOUT_FORM: usize = 2040;
const HISTORICAL_KEPT: usize = 120;
const RESUME_WITHOUT_FORM: usize = 959;
const CONFIG_WITHOUT_FORM: usize = 2916;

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

/// The options of `gotoes` a store treats as Go's stores treat `recorded`,
/// or `None` when they have no form there: more than one start selector,
/// `FromPrimary` or `AtLeastSequence` with `Stream`, an `AtLeastSequence`
/// below 1, or a `ToSequence` below 1. A `SinceSequence` or `LatestN`
/// below 1 is no selector in Go's stores, so it is `Start::Beginning`.
/// This stands in for slice B1's conversion from the wire form (`gotoes`'s
/// `query_options/go_form_tests.rs` states the same rules).
fn from_recorded(recorded: Recorded) -> Option<QueryOptions> {
    let at = |seconds| OffsetDateTime::from_unix_timestamp(seconds).expect("a time Go wrote");
    let after = |since| Seq::try_from(since).map_or(Start::Beginning, Start::AfterSeq);
    let mut starts: Vec<Start> = [
        recorded.0.map(after),
        recorded
            .1
            .map(|nanoseconds| Start::Interval(Duration::from_nanos(nanoseconds))),
        recorded.2.map(|seconds| Start::Time(at(seconds))),
        recorded.3.then_some(Start::Now),
        recorded.4.map(Start::LatestOfSchemaType),
    ]
    .into_iter()
    .flatten()
    .collect();
    let latest = recorded
        .6
        .map(|n| NonZeroU32::new(n).map_or(Start::Beginning, Start::LatestN));
    let start = match (starts.pop(), latest) {
        (Some(_), _) if !starts.is_empty() => return None,
        (Some(_), Some(_)) => return None,
        (Some(start), None) | (None, Some(start)) => start,
        (None, None) => Start::Beginning,
    };
    let delivery = if recorded.5 {
        if recorded.8 || recorded.9.is_some() {
            return None;
        }
        Delivery::Live
    } else {
        let mut read = HistoricalRead::default().with_from_primary(recorded.8);
        if let Some(at_least) = recorded.9 {
            read = read.with_at_least(Seq::try_from(at_least).ok()?);
        }
        Delivery::Historical(read)
    };
    let mut options = QueryOptions::default()
        .with_start(start)
        .with_delivery(delivery);
    options.to_seq = recorded.7.map(Seq::try_from).transpose().ok()?;
    Some(options)
}

/// The options whose bits are set in `mask`, with the generators'
/// "typical" values, in Go's form.
fn recorded_for(mask: u32) -> Recorded {
    let set = |bit: u32| mask & (1 << bit) != 0;
    (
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
    )
}

/// The options `recorded_for(mask)` stands for, or `None` when they have
/// no form in `gotoes`.
fn options_for(mask: u32) -> Option<QueryOptions> {
    from_recorded(recorded_for(mask))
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
    assert_eq!(table.stream.len(), 2 * 1024 + 21 * 44, "stream cases");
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

/// Go's options for a connection with `FromPrimary` and `AtLeastSequence`
/// taken out: what `stream_options` gives where Go keeps them beside
/// `Stream` (`MAPPING.md`, `sse.streamOptions`).
fn without_historical_options(mut recorded: Recorded) -> Recorded {
    recorded.8 = false;
    recorded.9 = None;
    recorded
}

#[test]
fn given_each_configuration_and_last_event_id_then_the_stream_options_are_gos() {
    let (mut refused, mut without_form, mut historical_kept) = (0, 0, 0);
    for case in internal().stream {
        let Some(configured) = options_for(case.mask) else {
            without_form += 1;
            continue;
        };
        let want = match case.options {
            Some(recorded) => {
                let differs = recorded.8 || recorded.9.is_some();
                historical_kept += usize::from(differs);
                let recorded = if differs {
                    without_historical_options(recorded)
                } else {
                    recorded
                };
                Ok(from_recorded(recorded).expect("Go's options for a connection have a form"))
            }
            None => Err(RequestRefusal {
                status: case.status,
                message: case.message,
            }),
        };
        refused += usize::from(want.is_err());
        let got = stream_options(&configured, case.last_event_id.as_deref());
        assert_eq!(got, want, "{configured:?} with {:?}", case.last_event_id);
    }
    assert_eq!(
        (refused, without_form, historical_kept),
        (REFUSED, WITHOUT_FORM, HISTORICAL_KEPT),
        "the IDs Go refuses; the cases whose configuration has no form; those where Go keeps FromPrimary or AtLeastSequence"
    );
}

#[test]
fn given_each_configuration_and_sequence_then_the_resumed_options_are_gos() {
    let mut without_form = 0;
    for case in internal().resume {
        let Some(configured) = options_for(case.mask) else {
            without_form += 1;
            continue;
        };
        let got = resume_after(configured.clone(), case.sequence);
        let want = from_recorded(case.options).expect("Go's resumed options have a form");
        assert_eq!(got, want, "{configured:?} after {}", case.sequence);
    }
    assert_eq!(
        without_form, RESUME_WITHOUT_FORM,
        "the cases whose configuration has no form"
    );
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

/// Checks that Go refused a configuration whose query options have no
/// form: for its heartbeat when that is zero, and for its query options
/// otherwise.
fn assert_go_refused(heartbeat: u64, mask: u32, refusal: &str) {
    let expected = if heartbeat == 0 {
        "SSE heartbeat"
    } else {
        "SSE QueryOptions: "
    };
    assert!(refusal.starts_with(expected), "mask {mask}: {refusal:?}");
}

// Go's NewHandler takes the defaults and then validates; so does this. A
// configuration whose query options have no form in `gotoes` cannot be
// built; Go refuses each of them, for its heartbeat when that is zero and
// for its query options otherwise.
#[test]
fn given_each_configuration_when_validated_then_the_result_is_gos() {
    let table = exported();
    let mut without_form = 0;
    for &(heartbeat, maximum, write, mask, error) in &table.config {
        let Some(query_options) = options_for(mask) else {
            assert_go_refused(heartbeat, mask, &table.errors[error]);
            without_form += 1;
            continue;
        };
        let settings = StreamSettings {
            heartbeat: Duration::from_nanos(heartbeat),
            max_connection_duration: Duration::from_nanos(maximum),
            write_timeout: Duration::from_nanos(write),
            query_options,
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
    assert_eq!(
        without_form, CONFIG_WITHOUT_FORM,
        "the configurations with no form"
    );
}
