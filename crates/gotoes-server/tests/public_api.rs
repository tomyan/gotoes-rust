//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::hash::Hash;
use std::num::NonZeroUsize;
use std::time::Duration;

use bytes::Bytes;
use gotoes::{Delivery, HistoricalRead, ParseSeqError, QueryOptions, Seq, Start, StoreError};
use gotoes_server::{
    CloseReason, Error, HEARTBEAT_FRAME, NonZeroDuration, Observation, ObservationKind,
    RequestLimits, StreamRequestError, StreamSettings, ZeroDurationError, event_frame,
    stream_options,
};
use http::{HeaderValue, StatusCode};

/// The heartbeat is a constant an application can use in its own.
const HEARTBEAT: &[u8] = HEARTBEAT_FRAME;

#[test]
fn given_only_public_items_then_frames_are_built() -> Result<(), gotoes::SeqOutOfRange> {
    let data: &[u8] = br#"{"carrier":"north","price":12.5}"#;
    let seq: Seq = Seq::try_from(7)?;
    let schema_type: &str = "quote_received_v1";
    let frame: Bytes = event_frame(seq, schema_type, data);
    assert_eq!(
        frame,
        &b"id: 7\nevent: quote_received_v1\ndata: {\"carrier\":\"north\",\"price\":12.5}\n\n"[..]
    );
    assert_eq!(Bytes::from_static(HEARTBEAT), &b": heartbeat\n\n"[..]);
    Ok(())
}

#[test]
fn given_only_public_items_then_stream_options_are_resolved_and_resumed()
-> Result<(), Box<dyn std::error::Error>> {
    let configured = QueryOptions::default()
        .with_start(Start::Now)
        .with_to_seq(Seq::try_from(9)?);
    let header: HeaderValue = HeaderValue::from_static("7");
    let resumed: Result<QueryOptions, StreamRequestError> =
        stream_options(&configured, Some(&header));
    let want = QueryOptions::default()
        .with_start(Start::AfterSeq(Seq::try_from(7)?))
        .with_delivery(Delivery::Live)
        .with_to_seq(Seq::try_from(9)?);
    assert_eq!(resumed, Ok(want));
    let first = stream_options(&configured, None).map(|options| (options.start, options.delivery));
    assert_eq!(first, Ok((Start::Now, Delivery::Live)));
    Ok(())
}

/// The status of each refusal, reached by naming every variant an
/// application can match today.
fn describe(refusal: &StreamRequestError) -> &'static str {
    match refusal {
        StreamRequestError::InvalidLastEventId(_) => "not a sequence",
        StreamRequestError::LastEventIdNotText => "not text",
        StreamRequestError::FromPrimaryOnLiveQuery => "from the primary",
        StreamRequestError::AtLeastSequenceOnLiveQuery => "at least a sequence",
        _ => "another refusal",
    }
}

#[test]
fn given_each_refusal_then_it_can_be_matched_and_is_a_standard_and_store_error() {
    let negative = HeaderValue::from_static("-1");
    let not_text = HeaderValue::from_bytes(b"\xff").expect("obs-text is a header value");
    let historical = |read: HistoricalRead| {
        stream_options(
            &QueryOptions::default().with_delivery(Delivery::Historical(read)),
            None,
        )
    };
    let refusals = [
        stream_options(&QueryOptions::default(), Some(&negative)),
        stream_options(&QueryOptions::default(), Some(&not_text)),
        historical(HistoricalRead::default().with_from_primary(true)),
        historical(
            HistoricalRead::default().with_at_least(Seq::try_from(1).expect("1 is a sequence")),
        ),
    ];
    let words = [
        "not a sequence",
        "not text",
        "from the primary",
        "at least a sequence",
    ];
    let statuses = [400, 400, 500, 500];
    for ((result, word), status) in refusals.into_iter().zip(words).zip(statuses) {
        let refusal = result.expect_err("each request is refused");
        assert_eq!(describe(&refusal), word);
        let code: StatusCode = refusal.status();
        assert_eq!(code.as_u16(), status, "{word}");
        assert_eq!(refusal.kind(), gotoes::StoreErrorKind::Other);
        let error: Error = Error::from(refusal.clone());
        assert_eq!(error, Error::StreamRequest(refusal));
    }
    let reason: ParseSeqError = "-1".parse::<Seq>().expect_err("below 1");
    let refusal = StreamRequestError::InvalidLastEventId(reason);
    let as_standard: &dyn std::error::Error = &refusal;
    assert_eq!(as_standard.to_string(), "invalid Last-Event-ID");
    assert!(as_standard.source().is_some());
}

#[test]
fn given_only_public_items_then_an_observation_is_built_field_by_field()
-> Result<(), gotoes::SeqOutOfRange> {
    let kind: ObservationKind = ObservationKind::EventSent;
    let sequence: Option<Seq> = Some(Seq::try_from(i64::MAX)?);
    let close_reason: Option<CloseReason> = None;
    let observation = Observation {
        kind,
        sequence,
        close_reason,
    };
    let copy = observation;
    assert_eq!(copy, observation);
    let Observation {
        kind,
        sequence,
        close_reason,
    } = observation;
    assert_eq!(kind.as_str(), "event_sent");
    assert_eq!(sequence.map(Seq::get), Some(i64::MAX));
    assert_eq!(close_reason, None);
    Ok(())
}

/// `as_str` is a `const fn`: an application can name a metric at compile time.
const REASON_IN_A_CONSTANT: &str = CloseReason::StreamEnded.as_str();
const KIND_IN_A_CONSTANT: &str = ObservationKind::EventSent.as_str();

#[test]
fn given_the_names_then_they_are_go_s_values_in_constants() {
    assert_eq!(
        (REASON_IN_A_CONSTANT, KIND_IN_A_CONSTANT),
        ("stream_ended", "event_sent")
    );
    assert_eq!(CloseReason::MaxDuration.to_string(), "maximum_duration");
    assert_eq!(ObservationKind::HeartbeatSent.to_string(), "heartbeat_sent");
}

#[test]
fn given_only_public_items_then_settings_are_defaulted_and_changed() -> Result<(), Error> {
    let heartbeat: NonZeroDuration = NonZeroDuration::try_from(Duration::from_secs(1))?;
    let settings: StreamSettings = StreamSettings::default()
        .with_heartbeat(heartbeat)
        .with_max_connection_duration(NonZeroDuration::try_from(Duration::from_mins(1))?)
        .with_write_timeout(NonZeroDuration::try_from(Duration::from_secs(2))?)
        .with_query_options(QueryOptions::default().with_start(Start::Now));
    let StreamSettings {
        heartbeat,
        max_connection_duration,
        write_timeout,
        query_options,
        ..
    } = settings.clone();
    assert_eq!(heartbeat.get(), Duration::from_secs(1));
    assert_eq!(
        Duration::from(max_connection_duration),
        Duration::from_mins(1)
    );
    assert_eq!(write_timeout.get(), Duration::from_secs(2));
    assert_eq!(query_options.start, Start::Now);
    Ok(())
}

#[test]
fn given_only_public_items_then_a_setting_is_assigned_and_zero_is_refused() -> Result<(), Error> {
    let heartbeat = NonZeroDuration::try_from(Duration::from_secs(1))?;
    let mut assigned = StreamSettings::default();
    assigned.write_timeout = heartbeat;
    assert_eq!(assigned.write_timeout.get(), Duration::from_secs(1));
    assert_eq!(
        StreamSettings::DEFAULT_MAX_CONNECTION_DURATION.get(),
        Duration::from_mins(5)
    );
    let zero: Result<NonZeroDuration, ZeroDurationError> = Duration::ZERO.try_into();
    let error = Error::from(zero.expect_err("zero is refused"));
    assert!(matches!(error, Error::ZeroDuration(_)));
    assert_eq!(NonZeroDuration::new(Duration::ZERO), None);
    Ok(())
}

#[test]
fn given_only_public_items_then_request_limits_are_defaulted_and_changed() {
    let one = NonZeroUsize::MIN;
    let limits: RequestLimits = RequestLimits::default()
        .with_max_body_bytes(one)
        .with_max_batch_events(one)
        .with_max_wait_timeout(StreamSettings::DEFAULT_HEARTBEAT);
    let RequestLimits {
        max_body_bytes,
        max_batch_events,
        max_wait_timeout,
        ..
    } = limits;
    assert_eq!((max_body_bytes, max_batch_events), (one, one));
    assert_eq!(max_wait_timeout.get(), Duration::from_secs(15));
    assert_eq!(
        RequestLimits::DEFAULT_MAX_BODY_BYTES.get(),
        16 * 1024 * 1024
    );
    assert_eq!(RequestLimits::DEFAULT_MAX_BATCH_EVENTS.get(), 1_000);
    assert_eq!(
        RequestLimits::DEFAULT_MAX_WAIT_TIMEOUT.get(),
        Duration::from_mins(1)
    );
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync + 'static>() {}

fn assert_name_type<T: Copy + Hash + std::fmt::Display>() {}

fn assert_error_type<T: std::error::Error + Send + Sync + 'static>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<CloseReason>();
    assert_value_type::<ObservationKind>();
    assert_value_type::<Observation>();
    assert_value_type::<StreamRequestError>();
    assert_value_type::<StreamSettings>();
    assert_value_type::<RequestLimits>();
    assert_value_type::<NonZeroDuration>();
    assert_value_type::<ZeroDurationError>();
    assert_value_type::<Error>();
    assert_name_type::<CloseReason>();
    assert_name_type::<ObservationKind>();
    assert_error_type::<StreamRequestError>();
    assert_error_type::<ZeroDurationError>();
    assert_error_type::<Error>();
    let _: fn(&Error) -> gotoes::StoreErrorKind = StoreError::kind;
}
