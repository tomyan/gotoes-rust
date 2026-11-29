//! Tests for query option validation and resolution. The rules are Go's
//! `internal/store/query_options.go`.

use std::time::Duration;

use time::macros::datetime;
use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::{QueryOptions, QueryOptionsError};

/// The default options with one change.
pub(super) fn with(change: impl FnOnce(&mut QueryOptions)) -> QueryOptions {
    let mut options = QueryOptions::default();
    change(&mut options);
    options
}

/// One option set per start selector.
fn start_selectors() -> Vec<(&'static str, QueryOptions)> {
    let base = QueryOptions::default;
    vec![
        (
            "since_sequence",
            QueryOptions {
                since_sequence: Some(3),
                ..base()
            },
        ),
        (
            "from_time",
            QueryOptions {
                from_time: Some(OffsetDateTime::UNIX_EPOCH),
                ..base()
            },
        ),
        (
            "from_interval",
            QueryOptions {
                from_interval: Some(Duration::from_mins(1)),
                ..base()
            },
        ),
        (
            "from_now",
            QueryOptions {
                from_now: true,
                ..base()
            },
        ),
        (
            "from_latest_schema_type",
            QueryOptions {
                from_latest_schema_type: Some("quote_received".to_owned()),
                ..base()
            },
        ),
    ]
}

/// The options of `first` with the start selector of `second` also set.
fn combined(first: &QueryOptions, second: &QueryOptions) -> QueryOptions {
    QueryOptions {
        since_sequence: first.since_sequence.or(second.since_sequence),
        from_time: first.from_time.or(second.from_time),
        from_interval: first.from_interval.or(second.from_interval),
        from_now: first.from_now || second.from_now,
        from_latest_schema_type: first
            .from_latest_schema_type
            .clone()
            .or_else(|| second.from_latest_schema_type.clone()),
        ..first.clone()
    }
}

#[test]
fn given_no_options_or_one_start_selector_when_validated_then_it_is_accepted() {
    assert_eq!(QueryOptions::default().validate(), Ok(()));
    for (name, options) in start_selectors() {
        assert_eq!(options.validate(), Ok(()), "selector {name}");
        let live = QueryOptions {
            stream: true,
            ..options
        };
        assert_eq!(live.validate(), Ok(()), "selector {name} on a live query");
    }
}

#[test]
fn given_two_start_selectors_when_validated_then_it_is_refused() {
    let selectors = start_selectors();
    for (first_name, first) in &selectors {
        for (second_name, second) in &selectors {
            if first_name == second_name {
                continue;
            }
            assert_eq!(
                combined(first, second).validate(),
                Err(QueryOptionsError::StartSelectorConflict),
                "{first_name} with {second_name}"
            );
        }
    }
}

#[test]
fn given_latest_n_when_validated_then_it_is_accepted_alone_and_refused_with_a_start_selector() {
    let latest = QueryOptions {
        latest_n: Some(2),
        ..QueryOptions::default()
    };
    assert_eq!(latest.validate(), Ok(()));
    for (name, options) in start_selectors() {
        let with_latest = QueryOptions {
            latest_n: Some(2),
            ..options
        };
        assert_eq!(
            with_latest.validate(),
            Err(QueryOptionsError::StartSelectorConflict),
            "latest_n with {name}"
        );
    }
}

#[test]
fn given_from_primary_when_validated_then_it_is_refused_only_on_a_live_query() {
    let historical = QueryOptions {
        from_primary: true,
        ..QueryOptions::default()
    };
    assert_eq!(historical.validate(), Ok(()));
    let live = QueryOptions {
        stream: true,
        ..historical
    };
    assert_eq!(
        live.validate(),
        Err(QueryOptionsError::FromPrimaryOnLiveQuery)
    );
}

// Go: internal/store/query_options_at_least_test.go,
// TestValidateQueryOptions_GivenANegativeAtLeastSequence_ThenItIsRefusedNamingTheFieldAndTheValue.
#[test]
fn given_a_negative_at_least_sequence_then_it_is_refused_naming_the_field_and_the_value() {
    let options = QueryOptions {
        at_least_sequence: Some(-1),
        ..QueryOptions::default()
    };
    let error = options.validate().expect_err("a negative value is refused");
    assert_eq!(error, QueryOptionsError::NegativeAtLeastSequence(-1));
    assert_eq!(
        error.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -1"
    );
}

// Go: internal/store/query_options_at_least_test.go,
// TestValidateQueryOptions_GivenAnAtLeastSequenceOfZeroOrMoreWithEachStartSelector_ThenItIsAccepted.
#[test]
fn given_an_at_least_sequence_of_zero_or_more_with_each_start_selector_then_it_is_accepted() {
    let cases = [
        ("no selector", QueryOptions::default()),
        (
            "SinceSequence",
            with(|options| options.since_sequence = Some(3)),
        ),
        ("LatestN", with(|options| options.latest_n = Some(2))),
        ("FromNow", with(|options| options.from_now = true)),
        (
            "FromLatestSchemaType",
            with(|options| options.from_latest_schema_type = Some("quote_received".to_owned())),
        ),
        ("ToSequence", with(|options| options.to_sequence = Some(3))),
        ("FromPrimary", with(|options| options.from_primary = true)),
    ];
    for (name, options) in cases {
        for value in [0, 7] {
            let with_at_least = QueryOptions {
                at_least_sequence: Some(value),
                ..options.clone()
            };
            assert_eq!(
                with_at_least.validate(),
                Ok(()),
                "case {name}, value {value}"
            );
        }
    }
}

// Go: internal/store/query_options_at_least_test.go,
// TestValidateQueryOptions_GivenAtLeastSequenceOnALiveQuery_ThenItIsRefusedNamingTheOption.
#[test]
fn given_at_least_sequence_on_a_live_query_then_it_is_refused_naming_the_option() {
    let options = QueryOptions {
        stream: true,
        at_least_sequence: Some(3),
        ..QueryOptions::default()
    };
    let error = options
        .validate()
        .expect_err("the option is refused on a live query");
    assert_eq!(error, QueryOptionsError::AtLeastSequenceOnLiveQuery);
    assert_eq!(
        error.to_string(),
        "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused"
    );
}

#[test]
fn given_the_other_refusals_when_displayed_then_the_text_is_gos() {
    assert_eq!(
        QueryOptionsError::StartSelectorConflict.to_string(),
        "start selectors cannot be combined"
    );
    assert_eq!(
        QueryOptionsError::FromPrimaryOnLiveQuery.to_string(),
        "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader"
    );
}

#[test]
fn given_several_broken_rules_when_validated_then_the_first_in_gos_order_is_returned() {
    let everything = QueryOptions {
        since_sequence: Some(1),
        from_now: true,
        stream: true,
        from_primary: true,
        at_least_sequence: Some(-1),
        ..QueryOptions::default()
    };
    assert_eq!(
        everything.validate(),
        Err(QueryOptionsError::StartSelectorConflict)
    );
    let no_conflict = QueryOptions {
        from_now: false,
        ..everything
    };
    assert_eq!(
        no_conflict.validate(),
        Err(QueryOptionsError::FromPrimaryOnLiveQuery)
    );
    let not_from_primary = QueryOptions {
        from_primary: false,
        ..no_conflict
    };
    assert_eq!(
        not_from_primary.validate(),
        Err(QueryOptionsError::AtLeastSequenceOnLiveQuery)
    );
}

// Go: internal/store/query_options_test.go,
// TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant, case FromTime.
#[test]
fn given_from_time_when_resolved_then_it_is_the_same_instant_in_utc() {
    let from_time = datetime!(2026-07-19 5:30 -7);
    let options = QueryOptions {
        from_time: Some(from_time),
        ..QueryOptions::default()
    };
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    let start = resolved.from_time.expect("from_time is kept");
    assert_eq!(start, datetime!(2026-07-19 12:30 UTC));
    assert_eq!(start.offset(), UtcOffset::UTC);
    assert_eq!(resolved.from_interval, None);
}

// Go: the same test, case FromInterval.
#[test]
fn given_from_interval_when_resolved_then_it_is_the_query_start_less_the_interval_in_utc() {
    let options = QueryOptions {
        from_interval: Some(Duration::from_mins(45)),
        ..QueryOptions::default()
    };
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    let start = resolved
        .from_time
        .expect("from_time is set from the interval");
    assert_eq!(start, datetime!(2026-07-19 9:15 UTC));
    assert_eq!(start.offset(), UtcOffset::UTC);
    assert_eq!(resolved.from_interval, None);
}

#[test]
fn given_no_time_selector_when_resolved_then_the_options_are_unchanged() {
    let options = QueryOptions {
        since_sequence: Some(4),
        stream: true,
        ..QueryOptions::default()
    };
    assert_eq!(
        options
            .clone()
            .resolve_time_start(datetime!(2026-07-19 12:00 +2)),
        options
    );
}

#[test]
fn given_at_least_sequence_when_the_target_is_asked_then_it_is_the_lower_of_it_and_to_sequence() {
    let target = |at_least, to| {
        QueryOptions {
            at_least_sequence: at_least,
            to_sequence: to,
            ..QueryOptions::default()
        }
        .at_least_target()
    };
    assert_eq!(target(None, None), None);
    assert_eq!(target(None, Some(5)), None);
    assert_eq!(target(Some(9), None), Some(9));
    assert_eq!(target(Some(9), Some(5)), Some(5));
    assert_eq!(target(Some(5), Some(9)), Some(5));
    assert_eq!(target(Some(5), Some(5)), Some(5));
}

#[test]
fn given_a_selector_holding_a_zero_or_empty_value_then_it_still_counts_as_set() {
    let zero_valued = [
        (
            "since_sequence 0",
            with(|options| options.since_sequence = Some(0)),
        ),
        (
            "from_interval 0",
            with(|options| options.from_interval = Some(Duration::ZERO)),
        ),
        (
            "empty schema type",
            with(|options| options.from_latest_schema_type = Some(String::new())),
        ),
    ];
    for (name, options) in zero_valued {
        let with_now = QueryOptions {
            from_now: true,
            ..options.clone()
        };
        assert_eq!(
            with_now.validate(),
            Err(QueryOptionsError::StartSelectorConflict),
            "{name}"
        );
        let with_latest = QueryOptions {
            latest_n: Some(0),
            ..options
        };
        assert_eq!(
            with_latest.validate(),
            Err(QueryOptionsError::StartSelectorConflict),
            "{name}"
        );
    }
}

#[test]
fn given_latest_n_on_a_live_query_then_it_is_accepted() {
    let options = QueryOptions {
        latest_n: Some(2),
        stream: true,
        ..QueryOptions::default()
    };
    assert_eq!(options.validate(), Ok(()));
}

#[test]
fn given_from_primary_on_a_live_query_with_other_options_then_it_is_still_refused() {
    let options = QueryOptions {
        from_primary: true,
        stream: true,
        to_sequence: Some(9),
        since_sequence: Some(1),
        ..QueryOptions::default()
    };
    assert_eq!(
        options.validate(),
        Err(QueryOptionsError::FromPrimaryOnLiveQuery)
    );
}

#[test]
fn given_another_negative_at_least_sequence_then_the_error_carries_and_prints_that_value() {
    let options = QueryOptions {
        at_least_sequence: Some(-42),
        ..QueryOptions::default()
    };
    let error = options.validate().expect_err("a negative value is refused");
    assert_eq!(error, QueryOptionsError::NegativeAtLeastSequence(-42));
    assert_eq!(
        error.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -42"
    );
}

#[test]
fn given_an_interval_with_a_fraction_of_a_second_when_resolved_then_the_fraction_is_kept() {
    let options = with(|options| options.from_interval = Some(Duration::from_millis(1500)));
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    assert_eq!(
        resolved.from_time,
        Some(datetime!(2026-07-19 9:59:58.5 UTC))
    );
}

// Go's ResolveTimeStart takes the interval when both are set; validate
// refuses the combination before a store resolves it.
#[test]
fn given_both_time_selectors_when_resolved_then_the_interval_is_used() {
    let options = QueryOptions {
        from_time: Some(datetime!(2020-01-01 0:00 UTC)),
        from_interval: Some(Duration::from_mins(45)),
        ..QueryOptions::default()
    };
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    assert_eq!(resolved.from_time, Some(datetime!(2026-07-19 9:15 UTC)));
    assert_eq!(resolved.from_interval, None);
}

#[test]
fn given_an_interval_reaching_before_the_earliest_time_when_resolved_then_it_is_the_earliest() {
    let earliest = PrimitiveDateTime::MIN.assume_utc();
    for interval in [Duration::from_hours(20_000 * 366 * 24), Duration::MAX] {
        let options = with(|options| options.from_interval = Some(interval));
        let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
        assert_eq!(resolved.from_time, Some(earliest), "interval {interval:?}");
    }
}

#[test]
fn given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held() {
    let resolve = |time| {
        let options = with(|options| options.from_time = Some(time));
        options
            .resolve_time_start(datetime!(2026-07-19 12:00 +2))
            .from_time
    };
    let after_latest = datetime!(9999-12-31 23:59:59 -1);
    assert_eq!(
        resolve(after_latest),
        Some(PrimitiveDateTime::MAX.assume_utc())
    );
    let before_earliest = datetime!(-9999-01-01 0:00 +1);
    assert_eq!(
        resolve(before_earliest),
        Some(PrimitiveDateTime::MIN.assume_utc())
    );
}

#[test]
fn given_a_negative_at_least_sequence_with_each_other_option_then_it_is_still_refused() {
    let others = [
        with(|options| options.since_sequence = Some(3)),
        with(|options| options.latest_n = Some(2)),
        with(|options| options.from_now = true),
        with(|options| options.to_sequence = Some(3)),
        with(|options| options.from_primary = true),
    ];
    for options in others {
        let negative = QueryOptions {
            at_least_sequence: Some(-5),
            ..options
        };
        assert_eq!(
            negative.validate(),
            Err(QueryOptionsError::NegativeAtLeastSequence(-5))
        );
    }
}

#[test]
fn given_latest_n_with_a_start_selector_on_a_live_query_then_it_is_refused() {
    for (name, options) in start_selectors() {
        let live = QueryOptions {
            latest_n: Some(2),
            stream: true,
            ..options
        };
        assert_eq!(
            live.validate(),
            Err(QueryOptionsError::StartSelectorConflict),
            "{name}"
        );
    }
}
