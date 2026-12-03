//! Settings, from Go's `sse/config_test.go`. The Go tests build a handler;
//! these call the checks `NewHandler` runs that need no store.

use std::error::Error;
use std::time::Duration;

use gotoes::{Delivery, HistoricalRead, QueryOptions, Seq, Start};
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

/// The sequence `value`, which the test knows is 1 or more.
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// Query options with each start, each with each delivery.
fn every_query_option() -> Vec<QueryOptions> {
    let starts = [
        Start::Beginning,
        Start::AfterSeq(seq(1)),
        Start::Time(OffsetDateTime::UNIX_EPOCH),
        Start::Interval(Duration::from_hours(1)),
        Start::Now,
        Start::LatestOfSchemaType("quote_received".to_owned()),
    ];
    let read = HistoricalRead::default()
        .with_from_primary(true)
        .with_at_least(seq(7));
    let deliveries = [
        Delivery::default(),
        Delivery::Historical(read),
        Delivery::Live,
    ];
    starts
        .iter()
        .flat_map(|start| {
            deliveries.map(|delivery| {
                QueryOptions::default()
                    .with_start(start.clone())
                    .with_delivery(delivery)
            })
        })
        .collect()
}

// Go: TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError.
// Go's three conflicting configurations ("FromNow and LatestN", "FromNow
// and SinceSequence", "FromTime and FromInterval") cannot be written since
// slice I1: `QueryOptions` holds one start. Every start, with every
// delivery, is accepted; `table_tests.rs` checks that Go refuses each
// configuration that has no form.
#[test]
fn given_each_start_and_delivery_when_validated_then_it_is_accepted() {
    for query_options in every_query_option() {
        let settings = StreamSettings {
            query_options,
            ..valid()
        };
        assert_eq!(settings.validate(), Ok(()), "{settings:?}");
    }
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
fn given_a_zero_heartbeat_then_it_is_refused_whatever_the_query_options() {
    for query_options in every_query_option() {
        let settings = StreamSettings {
            heartbeat: Duration::ZERO,
            query_options,
            ..valid()
        };
        assert_eq!(
            settings.validate(),
            Err(StreamSettingsError::HeartbeatNotPositive)
        );
    }
}

#[test]
fn given_the_defaults_then_they_are_five_minutes_and_fifteen_seconds() {
    assert_eq!(DEFAULT_MAX_CONNECTION_DURATION.as_nanos(), 300_000_000_000);
    assert_eq!(DEFAULT_WRITE_TIMEOUT.as_nanos(), 15_000_000_000);
}

#[test]
fn given_limits_of_zero_then_each_takes_its_default_and_nothing_else_changes() {
    let query_options = QueryOptions::default()
        .with_start(Start::Now)
        .with_to_seq(seq(9));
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
