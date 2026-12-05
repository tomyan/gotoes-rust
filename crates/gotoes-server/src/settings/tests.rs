//! Settings, from Go's `sse/config_test.go` and `sse/config.go`. The Go
//! tests build a handler; Go's rules that need no store are ruled out by
//! the types here, so these check the defaults and the setters.

use std::time::Duration;

use gotoes::{QueryOptions, Seq, Start};

use super::StreamSettings;
use crate::NonZeroDuration;

fn duration(value: Duration) -> NonZeroDuration {
    NonZeroDuration::new(value).expect("a test's duration is not zero")
}

/// Go's `DefaultMaxConnectionDuration` and `DefaultWriteTimeout`, and the
/// heartbeat of `PROTOCOL.md` section 11.
#[test]
fn given_the_defaults_then_they_are_five_minutes_and_fifteen_seconds() {
    assert_eq!(
        StreamSettings::DEFAULT_MAX_CONNECTION_DURATION
            .get()
            .as_nanos(),
        300_000_000_000
    );
    assert_eq!(
        StreamSettings::DEFAULT_WRITE_TIMEOUT.get().as_nanos(),
        15_000_000_000
    );
    assert_eq!(
        StreamSettings::DEFAULT_HEARTBEAT.get(),
        Duration::from_secs(15)
    );
}

#[test]
fn given_default_settings_then_they_hold_the_defaults_and_the_default_query() {
    let settings = StreamSettings::default();
    assert_eq!(settings.heartbeat.get(), Duration::from_secs(15));
    assert_eq!(
        settings.max_connection_duration.get(),
        Duration::from_mins(5)
    );
    assert_eq!(settings.write_timeout.get(), Duration::from_secs(15));
    assert_eq!(settings.query_options, QueryOptions::default());
}

const LENGTHS: [Duration; 6] = [
    Duration::from_nanos(1),
    Duration::from_millis(999),
    Duration::from_secs(14),
    Duration::from_secs(16),
    Duration::from_hours(49),
    Duration::MAX,
];

#[test]
fn given_each_setter_then_it_changes_its_field_and_no_other() {
    let defaults = StreamSettings::default();
    for length in LENGTHS {
        let limit = duration(length);
        let heartbeat = defaults.clone().with_heartbeat(limit);
        assert_eq!(heartbeat.heartbeat, limit);
        assert_eq!(
            heartbeat,
            StreamSettings {
                heartbeat: limit,
                ..defaults.clone()
            }
        );
        let maximum = defaults.clone().with_max_connection_duration(limit);
        assert_eq!(
            maximum,
            StreamSettings {
                max_connection_duration: limit,
                ..defaults.clone()
            }
        );
        let write = defaults.clone().with_write_timeout(limit);
        assert_eq!(
            write,
            StreamSettings {
                write_timeout: limit,
                ..defaults.clone()
            }
        );
    }
    let query_options = QueryOptions::default()
        .with_start(Start::Now)
        .with_to_seq(Seq::try_from(9).expect("9 is a sequence"));
    assert_eq!(
        defaults.clone().with_query_options(query_options.clone()),
        StreamSettings {
            query_options,
            ..defaults
        }
    );
}
