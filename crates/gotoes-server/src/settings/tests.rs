//! Settings, from Go's `sse/config_test.go`. The Go tests build a handler;
//! these call the checks `NewHandler` runs that need no store.

use std::error::Error;
use std::time::Duration;

use gotoes::{QueryOptions, QueryOptionsError};
use time::OffsetDateTime;

use super::{
    DEFAULT_MAX_CONNECTION_DURATION, DEFAULT_WRITE_TIMEOUT, StreamSettings, StreamSettingsError,
};

/// Go's `valid` configuration, less the fields that come with the handler.
fn valid() -> StreamSettings {
    StreamSettings {
        heartbeat: Duration::from_secs(1),
        max_connection_duration: Duration::ZERO,
        write_timeout: Duration::ZERO,
        query_options: QueryOptions::default(),
    }
}

// Go: TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError,
// case "non-positive heartbeat". The cases for a missing store, resolver
// or marshaller come with the handler; a negative duration cannot be held.
#[test]
fn given_a_heartbeat_of_zero_when_validated_then_it_is_refused() {
    let settings = StreamSettings {
        heartbeat: Duration::ZERO,
        ..valid()
    };
    let error = settings
        .validate()
        .expect_err("a zero heartbeat is refused");
    assert_eq!(error, StreamSettingsError::HeartbeatNotPositive);
    assert_eq!(error.to_string(), "SSE heartbeat must be greater than zero");
    assert!(error.source().is_none());
}

// Go: TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError
#[test]
fn given_conflicting_start_selectors_when_validated_then_the_stores_refusal_is_returned() {
    let cases = [
        (
            "FromNow and LatestN",
            QueryOptions {
                from_now: true,
                latest_n: Some(2),
                ..QueryOptions::default()
            },
        ),
        (
            "FromNow and SinceSequence",
            QueryOptions {
                from_now: true,
                since_sequence: Some(1),
                ..QueryOptions::default()
            },
        ),
        (
            "FromTime and FromInterval",
            QueryOptions {
                from_time: Some(OffsetDateTime::UNIX_EPOCH),
                from_interval: Some(Duration::from_hours(1)),
                ..QueryOptions::default()
            },
        ),
    ];
    for (name, query_options) in cases {
        let settings = StreamSettings {
            query_options,
            ..valid()
        };
        let error = settings.validate().expect_err("a conflict is refused");
        let text = error.to_string();
        assert!(text.contains("QueryOptions"), "{name}: {text}");
        assert!(
            text.contains("start selectors cannot be combined"),
            "{name}: {text}"
        );
        assert_eq!(text, "SSE QueryOptions: start selectors cannot be combined");
    }
}

#[test]
fn given_refused_query_options_then_the_stores_reason_is_carried_and_is_the_source() {
    let settings = StreamSettings {
        query_options: QueryOptions {
            at_least_sequence: Some(-3),
            ..QueryOptions::default()
        },
        ..valid()
    };
    let error = settings
        .validate()
        .expect_err("a negative value is refused");
    let inner = QueryOptionsError::NegativeAtLeastSequence(-3);
    assert_eq!(error, StreamSettingsError::QueryOptions(inner.clone()));
    assert_eq!(
        error.to_string(),
        "SSE QueryOptions: QueryOptions.AtLeastSequence must not be negative; it is -3"
    );
    let source = error.source().expect("the store's reason is the source");
    assert_eq!(source.to_string(), inner.to_string());
}

#[test]
fn given_valid_settings_then_they_are_accepted_with_or_without_defaults() {
    assert_eq!(valid().validate(), Ok(()));
    assert_eq!(valid().with_defaults().validate(), Ok(()));
    let shortest = StreamSettings {
        heartbeat: Duration::from_nanos(1),
        ..valid()
    };
    assert_eq!(shortest.validate(), Ok(()));
}

#[test]
fn given_a_zero_heartbeat_and_refused_options_then_the_heartbeat_is_reported_first() {
    let settings = StreamSettings {
        heartbeat: Duration::ZERO,
        query_options: QueryOptions {
            from_now: true,
            latest_n: Some(2),
            ..QueryOptions::default()
        },
        ..valid()
    };
    assert_eq!(
        settings.validate(),
        Err(StreamSettingsError::HeartbeatNotPositive)
    );
}

#[test]
fn given_the_defaults_then_they_are_five_minutes_and_fifteen_seconds() {
    assert_eq!(DEFAULT_MAX_CONNECTION_DURATION.as_nanos(), 300_000_000_000);
    assert_eq!(DEFAULT_WRITE_TIMEOUT.as_nanos(), 15_000_000_000);
}

#[test]
fn given_limits_of_zero_then_each_takes_its_default_and_nothing_else_changes() {
    let query_options = QueryOptions {
        from_now: true,
        to_sequence: Some(9),
        ..QueryOptions::default()
    };
    let settings = StreamSettings {
        query_options: query_options.clone(),
        ..valid()
    };
    let want = StreamSettings {
        heartbeat: Duration::from_secs(1),
        max_connection_duration: Duration::from_mins(5),
        write_timeout: Duration::from_secs(15),
        query_options,
    };
    assert_eq!(settings.with_defaults(), want);
}

#[test]
fn given_a_limit_of_any_length_above_zero_then_it_is_kept() {
    let lengths = [
        Duration::from_nanos(1),
        Duration::from_micros(1),
        Duration::from_millis(1),
        Duration::from_millis(500),
        Duration::from_millis(999),
        Duration::from_secs(1),
        Duration::from_secs(14),
        Duration::from_secs(16),
        Duration::from_mins(4),
        Duration::from_mins(6),
        Duration::from_hours(3),
        Duration::from_hours(24),
        Duration::from_hours(49),
        Duration::MAX,
    ];
    for maximum in lengths {
        for write in lengths {
            let settings = StreamSettings {
                max_connection_duration: maximum,
                write_timeout: write,
                ..valid()
            };
            assert_eq!(settings.clone().with_defaults(), settings);
        }
    }
}

#[test]
fn given_limits_that_are_set_then_each_is_kept_whatever_the_other_is() {
    let nanosecond = Duration::from_nanos(1);
    let day = Duration::from_hours(24);
    let only_maximum = StreamSettings {
        max_connection_duration: nanosecond,
        ..valid()
    }
    .with_defaults();
    assert_eq!(only_maximum.max_connection_duration, nanosecond);
    assert_eq!(only_maximum.write_timeout, DEFAULT_WRITE_TIMEOUT);
    let only_write = StreamSettings {
        write_timeout: day,
        ..valid()
    }
    .with_defaults();
    assert_eq!(
        only_write.max_connection_duration,
        DEFAULT_MAX_CONNECTION_DURATION
    );
    assert_eq!(only_write.write_timeout, day);
    let zero_heartbeat = StreamSettings {
        heartbeat: Duration::ZERO,
        ..valid()
    }
    .with_defaults();
    assert_eq!(
        zero_heartbeat.heartbeat,
        Duration::ZERO,
        "a heartbeat has no default"
    );
}
