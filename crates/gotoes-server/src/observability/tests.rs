//! The observation values. Go has no test of the strings alone; its
//! observer test (`handler_hardening_test.go`) needs the handler. The
//! strings are checked against Go in `table_tests.rs`; these are written
//! by hand from `sse/observability.go`.

use super::{CloseReason, Observation, ObservationType};

#[test]
fn given_each_observation_type_then_its_text_is_gos_constant() {
    let cases = [
        (ObservationType::ConnectionOpened, "connection_opened"),
        (ObservationType::ConnectionClosed, "connection_closed"),
        (ObservationType::EventSent, "event_sent"),
        (ObservationType::HeartbeatSent, "heartbeat_sent"),
    ];
    for (kind, text) in cases {
        assert_eq!(kind.as_str(), text);
        assert_eq!(kind.to_string(), text);
    }
}

#[test]
fn given_each_close_reason_then_its_text_is_gos_constant() {
    let cases = [
        (CloseReason::RequestCancelled, "request_cancelled"),
        (CloseReason::MaxDuration, "maximum_duration"),
        (CloseReason::WriteTimeout, "write_timeout"),
        (CloseReason::WriteError, "write_error"),
        (CloseReason::StreamEnded, "stream_ended"),
        (CloseReason::StreamError, "stream_error"),
        (CloseReason::MarshalError, "marshal_error"),
    ];
    for (reason, text) in cases {
        assert_eq!(reason.as_str(), text);
        assert_eq!(reason.to_string(), text);
    }
}

#[test]
fn given_two_observations_then_they_are_equal_only_when_every_field_is() {
    let sent = Observation {
        kind: ObservationType::EventSent,
        sequence: 7,
        close_reason: None,
    };
    let copy = sent;
    assert_eq!(copy, sent);
    assert_ne!(
        sent,
        Observation {
            sequence: 8,
            ..sent
        }
    );
    assert_ne!(
        sent,
        Observation {
            kind: ObservationType::HeartbeatSent,
            ..sent
        }
    );
    assert_ne!(
        sent,
        Observation {
            close_reason: Some(CloseReason::StreamEnded),
            ..sent
        }
    );
}

// No Go test records this. Go's `fmt` pads and cuts these string types
// with `%20s`, `%-20s` and `%.3s`; `Display` honours a width and a
// precision in the same way, as the `Display` of `str` does.
#[test]
fn given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it() {
    assert_eq!(
        format!("{:>16}|", CloseReason::StreamEnded),
        "    stream_ended|"
    );
    assert_eq!(
        format!("{:<12}|", ObservationType::EventSent),
        "event_sent  |"
    );
    assert_eq!(format!("{:.5}", CloseReason::WriteError), "write");
    assert_eq!(format!("{:.5}", ObservationType::HeartbeatSent), "heart");
}
