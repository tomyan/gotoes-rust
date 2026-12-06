//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::hash::Hash;
use std::num::NonZeroUsize;
use std::time::Duration;

use bytes::Bytes;
use gotoes::{Seq, StoreError};
use gotoes_server::{
    CloseReason, Error, HEARTBEAT_FRAME, NonZeroDuration, Observation, ObservationKind,
    RequestLimits, StreamSettings, ZeroDurationError, event_frame,
};
use gotoes_testkit::assert_value_type;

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
        .with_write_timeout(NonZeroDuration::try_from(Duration::from_secs(2))?);
    let StreamSettings {
        heartbeat,
        max_connection_duration,
        write_timeout,
        ..
    } = settings.clone();
    assert_eq!(heartbeat.get(), Duration::from_secs(1));
    assert_eq!(
        Duration::from(max_connection_duration),
        Duration::from_mins(1)
    );
    assert_eq!(write_timeout.get(), Duration::from_secs(2));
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

fn assert_name_type<T: Copy + Hash + std::fmt::Display>() {}

fn assert_error_type<T: std::error::Error + Send + Sync + 'static>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<CloseReason>();
    assert_value_type::<ObservationKind>();
    assert_value_type::<Observation>();
    assert_value_type::<StreamSettings>();
    assert_value_type::<RequestLimits>();
    assert_value_type::<NonZeroDuration>();
    assert_value_type::<ZeroDurationError>();
    assert_value_type::<Error>();
    assert_name_type::<CloseReason>();
    assert_name_type::<ObservationKind>();
    assert_error_type::<ZeroDurationError>();
    assert_error_type::<Error>();
    let _: fn(&Error) -> gotoes::StoreErrorKind = StoreError::kind;
}
