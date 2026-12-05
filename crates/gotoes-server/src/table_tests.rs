//! The crate against Go, case by case. `golden/sse.json` is written by
//! `scripts/gen-golden` from what Go's package `sse` exports.
//! `golden/sse_internal.json` records what its unexported functions return
//! and is written by hand with `golden/gen/sse_gen_test.go.txt`.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Delivery, HistoricalRead, QueryOptions, Seq, Start};
use serde::Deserialize;
use time::OffsetDateTime;

use http::HeaderValue;

use crate::{
    CloseReason, HEARTBEAT_FRAME, NonZeroDuration, ObservationKind, StreamRequestError,
    StreamSettings, event_frame, stream_options,
};

/// Counts of the cases each table test runs and skips, from the tables.
const REFUSED: usize = 522;
const WITHOUT_FORM: usize = 2040;
const HISTORICAL_REFUSED: usize = 120;
const NOT_A_HEADER: usize = 54;
const RESUME_WITHOUT_FORM: usize = 959;
const RESUME_BELOW_ONE: usize = 9;
const FRAME_BELOW_ONE: usize = 3;
const CONFIG_WITHOUT_FORM: usize = 2916;
const CONFIG_ZERO_HEARTBEAT: usize = 73;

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
    assert_eq!(HEARTBEAT_FRAME, bytes(&internal().heartbeat_hex));
}

#[test]
fn given_each_event_then_its_frame_is_gos() {
    let mut below_one = 0;
    for case in internal().frames {
        let Ok(seq) = Seq::try_from(case.sequence) else {
            below_one += 1;
            continue;
        };
        let frame = event_frame(seq, &case.schema_type, &bytes(&case.data_hex));
        assert_eq!(
            frame,
            bytes(&case.frame_hex),
            "sequence {}, schema type {:?}, data {}",
            case.sequence,
            case.schema_type,
            case.data_hex
        );
    }
    assert_eq!(
        below_one, FRAME_BELOW_ONE,
        "the frames Go writes for a sequence below 1"
    );
}

/// What `stream_options` gives where Go hands the store `recorded`: the
/// refusal Go's store makes when `Stream` has `FromPrimary` (checked
/// first) or `AtLeastSequence` beside it (decision 26), and otherwise the
/// options.
fn want_for(recorded: Recorded) -> Result<QueryOptions, StreamRequestError> {
    if recorded.8 {
        return Err(StreamRequestError::FromPrimaryOnLiveQuery);
    }
    if recorded.9.is_some() {
        return Err(StreamRequestError::AtLeastSequenceOnLiveQuery);
    }
    Ok(from_recorded(recorded).expect("Go's options for a connection have a form"))
}

/// Compares a result with Go's: options as they are, a refusal by its
/// status and text.
fn same_as_go(
    got: &Result<QueryOptions, StreamRequestError>,
    case: &StreamCase,
) -> Result<(), String> {
    let as_go = |result: &Result<QueryOptions, StreamRequestError>| match result {
        Ok(options) => Ok(options.clone()),
        Err(refusal) => Err((refusal.status().as_u16(), refusal.to_string())),
    };
    let want = match case.options.clone() {
        Some(recorded) => as_go(&want_for(recorded)),
        None => Err((case.status, case.message.clone())),
    };
    if as_go(got) == want {
        Ok(())
    } else {
        Err(format!("{got:?}, Go: {want:?}"))
    }
}

#[test]
fn given_each_configuration_and_last_event_id_then_the_stream_options_are_gos() {
    let (mut refused, mut without_form, mut historical, mut not_a_header) = (0, 0, 0, 0);
    for case in internal().stream {
        let Some(configured) = options_for(case.mask) else {
            without_form += 1;
            continue;
        };
        let header = match case
            .last_event_id
            .as_deref()
            .map(|id| HeaderValue::from_bytes(id.as_bytes()))
        {
            Some(Err(_)) => {
                assert!(
                    case.options.is_none(),
                    "Go accepted {:?}",
                    case.last_event_id
                );
                not_a_header += 1;
                continue;
            }
            Some(Ok(value)) => Some(value),
            None => None,
        };
        let got = stream_options(&configured, header.as_ref());
        refused += usize::from(case.options.is_none());
        historical += usize::from(
            case.options
                .as_ref()
                .is_some_and(|go| go.8 || go.9.is_some()),
        );
        if let Err(problem) = same_as_go(&got, &case) {
            panic!("{configured:?} with {:?}: {problem}", case.last_event_id);
        }
    }
    assert_eq!(
        (refused, without_form, historical, not_a_header),
        (REFUSED, WITHOUT_FORM, HISTORICAL_REFUSED, NOT_A_HEADER),
        "the IDs Go refuses; the configurations with no form; those Go's store refuses; the IDs no header value holds (a line feed or a NUL)"
    );
}

#[test]
fn given_each_configuration_and_sequence_then_the_resumed_options_are_gos() {
    let (mut without_form, mut below_one) = (0, 0);
    for case in internal().resume {
        let Some(configured) = options_for(case.mask) else {
            without_form += 1;
            continue;
        };
        let Ok(seq) = Seq::try_from(case.sequence) else {
            below_one += 1;
            continue;
        };
        let got = configured.clone().with_start(Start::AfterSeq(seq));
        let want = from_recorded(case.options).expect("Go's resumed options have a form");
        assert_eq!(got, want, "{configured:?} after {}", case.sequence);
    }
    assert_eq!(
        (without_form, below_one),
        (RESUME_WITHOUT_FORM, RESUME_BELOW_ONE),
        "the cases whose configuration has no form; those below 1"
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

fn observation_type(go_name: &str) -> ObservationKind {
    match go_name {
        "ObservationConnectionOpened" => ObservationKind::ConnectionOpened,
        "ObservationConnectionClosed" => ObservationKind::ConnectionClosed,
        "ObservationEventSent" => ObservationKind::EventSent,
        "ObservationHeartbeatSent" => ObservationKind::HeartbeatSent,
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
        StreamSettings::DEFAULT_MAX_CONNECTION_DURATION.get(),
        Duration::from_nanos(table.default_max_connection_duration_ns)
    );
    assert_eq!(
        StreamSettings::DEFAULT_WRITE_TIMEOUT.get(),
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

/// A limit read as code that reads settings from outside the program
/// reads it: zero is the default, as in Go.
fn limit_or(nanoseconds: u64, default: NonZeroDuration) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_nanos(nanoseconds)).unwrap_or(default)
}

/// Builds the settings for a configuration Go accepts, with each zero
/// limit read as its default, and checks that only a zero limit changed.
fn assert_limits_read_as_go(
    heartbeat: NonZeroDuration,
    maximum: u64,
    write: u64,
    query_options: QueryOptions,
) {
    let settings = StreamSettings::default()
        .with_heartbeat(heartbeat)
        .with_max_connection_duration(limit_or(
            maximum,
            StreamSettings::DEFAULT_MAX_CONNECTION_DURATION,
        ))
        .with_write_timeout(limit_or(write, StreamSettings::DEFAULT_WRITE_TIMEOUT))
        .with_query_options(query_options);
    assert_eq!(
        settings.max_connection_duration.get().as_nanos() == u128::from(maximum),
        maximum != 0
    );
    assert_eq!(
        settings.write_timeout.get().as_nanos() == u128::from(write),
        write != 0
    );
}

// Go: TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError.
// Its three configurations ("FromNow and LatestN", "FromNow and
// SinceSequence", "FromTime and FromInterval") have no form since slice
// I1; this checks that Go refuses every configuration that has none.
// Go's NewHandler takes the defaults and then validates. Every rule that
// needs no store is ruled out by a type here: a configuration Go accepts
// can be built, with a zero limit read as its default, and Go refuses
// each configuration that cannot be, for its heartbeat when that is zero
// and for its query options otherwise.
#[test]
fn given_each_configuration_then_go_accepts_exactly_those_that_can_be_built() {
    let table = exported();
    let (mut without_form, mut zero_heartbeat) = (0, 0);
    for &(heartbeat, maximum, write, mask, error) in &table.config {
        let refusal = &table.errors[error];
        let Some(query_options) = options_for(mask) else {
            assert_go_refused(heartbeat, mask, refusal);
            without_form += 1;
            continue;
        };
        let Some(heartbeat) = NonZeroDuration::new(Duration::from_nanos(heartbeat)) else {
            assert!(
                refusal.starts_with("SSE heartbeat"),
                "mask {mask}: {refusal:?}"
            );
            zero_heartbeat += 1;
            continue;
        };
        assert_eq!(
            refusal, "",
            "mask {mask}: Go refused a configuration Rust can build"
        );
        assert_limits_read_as_go(heartbeat, maximum, write, query_options);
    }
    assert_eq!(
        (without_form, zero_heartbeat),
        (CONFIG_WITHOUT_FORM, CONFIG_ZERO_HEARTBEAT),
        "the configurations with no form; those with a zero heartbeat"
    );
}
