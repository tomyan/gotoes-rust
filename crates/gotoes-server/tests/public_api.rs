//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::time::Duration;

use gotoes::{QueryOptions, QueryOptionsError};
use gotoes_server::{
    CloseReason, DEFAULT_MAX_CONNECTION_DURATION, DEFAULT_WRITE_TIMEOUT, Observation,
    ObservationType, RequestRefusal, StreamSettings, StreamSettingsError, event_frame,
    heartbeat_frame, resume_after, stream_options,
};

#[test]
fn given_only_public_items_then_frames_are_built() {
    let data: &[u8] = br#"{"carrier":"north","price":12.5}"#;
    let sequence: i64 = 7;
    let schema_type: &str = "quote_received_v1";
    let frame: Vec<u8> = event_frame(sequence, schema_type, data);
    assert_eq!(
        frame,
        b"id: 7\nevent: quote_received_v1\ndata: {\"carrier\":\"north\",\"price\":12.5}\n\n"
    );
    let heartbeat: &'static [u8] = heartbeat_frame();
    assert_eq!(heartbeat, b": heartbeat\n\n");
}

#[test]
fn given_only_public_items_then_stream_options_are_resolved_and_resumed() {
    let configured = QueryOptions {
        from_now: true,
        to_sequence: Some(9),
        ..QueryOptions::default()
    };
    let header: Option<&str> = Some("7");
    let resumed: Result<QueryOptions, RequestRefusal> = stream_options(&configured, header);
    let want = QueryOptions {
        since_sequence: Some(7),
        stream: true,
        to_sequence: Some(9),
        ..QueryOptions::default()
    };
    assert_eq!(resumed, Ok(want));
    let first: QueryOptions = stream_options(&configured, None).expect("no header is accepted");
    assert!(first.from_now && first.stream);
    let sequence: i64 = i64::MAX;
    let after: QueryOptions = resume_after(configured, sequence);
    assert_eq!(after.since_sequence, Some(i64::MAX));
    assert!(!after.from_now && !after.stream);
}

#[test]
fn given_a_refusal_then_it_is_built_field_by_field_and_is_a_standard_error() {
    let status: u16 = 400;
    let message: String = "invalid Last-Event-ID".to_owned();
    let refusal = RequestRefusal { status, message };
    let got = stream_options(&QueryOptions::default(), Some("-1"));
    assert_eq!(got, Err(refusal.clone()));
    let as_standard: &dyn std::error::Error = &refusal;
    assert_eq!(as_standard.to_string(), "invalid Last-Event-ID");
    assert!(as_standard.source().is_none());
    let status: u16 = refusal.status;
    let message: String = refusal.message;
    assert_eq!((status, message.as_str()), (400, "invalid Last-Event-ID"));
}

/// Go's value for each close reason, reached by naming every variant.
fn close_reason_text(reason: CloseReason) -> &'static str {
    match reason {
        CloseReason::RequestCancelled => "request_cancelled",
        CloseReason::MaxDuration => "maximum_duration",
        CloseReason::WriteTimeout => "write_timeout",
        CloseReason::WriteError => "write_error",
        CloseReason::StreamEnded => "stream_ended",
        CloseReason::StreamError => "stream_error",
        CloseReason::MarshalError => "marshal_error",
    }
}

/// Go's value for each observation type, reached by naming every variant.
fn observation_type_text(kind: ObservationType) -> &'static str {
    match kind {
        ObservationType::ConnectionOpened => "connection_opened",
        ObservationType::ConnectionClosed => "connection_closed",
        ObservationType::EventSent => "event_sent",
        ObservationType::HeartbeatSent => "heartbeat_sent",
    }
}

/// `as_str` is a `const fn`: an application can name a metric at compile time.
const REASON_IN_A_CONSTANT: &str = CloseReason::StreamEnded.as_str();
const TYPE_IN_A_CONSTANT: &str = ObservationType::EventSent.as_str();

#[test]
fn given_each_variant_then_it_can_be_matched_and_its_text_is_gos() {
    let reasons = [
        CloseReason::RequestCancelled,
        CloseReason::MaxDuration,
        CloseReason::WriteTimeout,
        CloseReason::WriteError,
        CloseReason::StreamEnded,
        CloseReason::StreamError,
        CloseReason::MarshalError,
    ];
    for reason in reasons {
        let text: &'static str = reason.as_str();
        assert_eq!(text, close_reason_text(reason));
        assert_eq!(reason.to_string(), close_reason_text(reason));
    }
    let kinds = [
        ObservationType::ConnectionOpened,
        ObservationType::ConnectionClosed,
        ObservationType::EventSent,
        ObservationType::HeartbeatSent,
    ];
    for kind in kinds {
        let text: &'static str = kind.as_str();
        assert_eq!(text, observation_type_text(kind));
        assert_eq!(kind.to_string(), observation_type_text(kind));
    }
    assert_eq!(
        (REASON_IN_A_CONSTANT, TYPE_IN_A_CONSTANT),
        ("stream_ended", "event_sent")
    );
}

#[test]
fn given_only_public_items_then_an_observation_is_built_field_by_field() {
    let kind: ObservationType = ObservationType::ConnectionClosed;
    let sequence: i64 = i64::MAX;
    let close_reason: Option<CloseReason> = Some(CloseReason::MaxDuration);
    let observation = Observation {
        kind,
        sequence,
        close_reason,
    };
    let copy = observation;
    assert_eq!(copy, observation);
    let kind: ObservationType = observation.kind;
    let sequence: i64 = observation.sequence;
    let close_reason: Option<CloseReason> = observation.close_reason;
    assert_eq!(kind, ObservationType::ConnectionClosed);
    assert_eq!(sequence, i64::MAX);
    assert_eq!(close_reason, Some(CloseReason::MaxDuration));
}

#[test]
fn given_only_public_items_then_settings_are_built_defaulted_and_validated() {
    let heartbeat: Duration = Duration::from_secs(1);
    let max_connection_duration: Duration = Duration::ZERO;
    let write_timeout: Duration = Duration::ZERO;
    let query_options: QueryOptions = QueryOptions::default();
    let settings = StreamSettings {
        heartbeat,
        max_connection_duration,
        write_timeout,
        query_options,
    };
    let maximum: Duration = DEFAULT_MAX_CONNECTION_DURATION;
    let write: Duration = DEFAULT_WRITE_TIMEOUT;
    assert_eq!((maximum.as_secs(), write.as_secs()), (300, 15));
    let checked: Result<(), StreamSettingsError> = settings.validate();
    assert_eq!(checked, Ok(()));
    let defaulted: StreamSettings = settings.with_defaults();
    assert_eq!(defaulted.heartbeat, Duration::from_secs(1));
    assert_eq!(
        defaulted.max_connection_duration,
        DEFAULT_MAX_CONNECTION_DURATION
    );
    assert_eq!(defaulted.write_timeout, DEFAULT_WRITE_TIMEOUT);
    assert_eq!(defaulted.query_options, QueryOptions::default());
}

/// A word for each refusal, reached by naming every variant.
fn describe(error: &StreamSettingsError) -> &'static str {
    match error {
        StreamSettingsError::HeartbeatNotPositive => "heartbeat",
        StreamSettingsError::QueryOptions(QueryOptionsError::StartSelectorConflict) => "conflict",
        StreamSettingsError::QueryOptions(_) => "query options",
    }
}

#[test]
fn given_a_settings_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched() {
    let settings = StreamSettings {
        heartbeat: Duration::ZERO,
        max_connection_duration: Duration::ZERO,
        write_timeout: Duration::ZERO,
        query_options: QueryOptions {
            from_now: true,
            latest_n: Some(2),
            ..QueryOptions::default()
        },
    };
    let error = settings
        .validate()
        .expect_err("a zero heartbeat is refused");
    assert_eq!(describe(&error), "heartbeat");
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        "SSE heartbeat must be greater than zero"
    );
    assert!(as_standard.source().is_none());
    let settings = StreamSettings {
        heartbeat: Duration::from_secs(1),
        ..settings
    };
    let error = settings.validate().expect_err("a conflict is refused");
    assert_eq!(describe(&error), "conflict");
    let inner: QueryOptionsError = QueryOptionsError::StartSelectorConflict;
    assert_eq!(error, StreamSettingsError::QueryOptions(inner));
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        "SSE QueryOptions: start selectors cannot be combined"
    );
    let source = as_standard
        .source()
        .expect("the store's reason is the source");
    assert_eq!(source.to_string(), "start selectors cannot be combined");
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync>() {}

fn assert_copy_type<T: Copy + std::fmt::Display>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<CloseReason>();
    assert_value_type::<ObservationType>();
    assert_value_type::<Observation>();
    assert_value_type::<RequestRefusal>();
    assert_value_type::<StreamSettings>();
    assert_value_type::<StreamSettingsError>();
    assert_copy_type::<CloseReason>();
    assert_copy_type::<ObservationType>();
    let observation = Observation {
        kind: ObservationType::EventSent,
        sequence: 7,
        close_reason: None,
    };
    assert_eq!(
        format!("{observation:?}"),
        "Observation { kind: EventSent, sequence: 7, close_reason: None }"
    );
}
