//! The conversion of the flat options to `gotoes::QueryOptions`: Go's
//! rules (`internal/store/query_options.go` at d9c89c7), and how Go's
//! stores read the values it accepts (`memorystore/store.go:198,230`,
//! `postgresstore/query_builder.go:40`; `MAPPING.md`, area A, "Query
//! options"). Go: the tests of `ValidateQueryOptions` in
//! `internal/store/query_options_at_least_test.go`, each a case below or of
//! `table_tests.rs` (`query_options_test.go` holds only
//! `TestResolveTimeStart`, ported in `gotoes`).

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Delivery, HistoricalRead, QueryOptions, Seq, Start, StoreError, StoreErrorKind};
use time::macros::datetime;

use super::{QueryOptionsError, QueryRequestOptions};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).unwrap()
}

fn convert(wire: QueryRequestOptions) -> Result<QueryOptions, QueryOptionsError> {
    QueryOptions::try_from(wire)
}

#[test]
fn given_no_option_then_it_is_a_historical_query_from_the_beginning() {
    assert_eq!(
        convert(QueryRequestOptions::default()),
        Ok(QueryOptions::default())
    );
}

/// Options with one field set by `set`.
fn with(set: impl FnOnce(&mut QueryRequestOptions)) -> QueryRequestOptions {
    let mut options = QueryRequestOptions::default();
    set(&mut options);
    options
}

/// Each start selector alone, and the start it is.
fn start_selectors() -> [(QueryRequestOptions, Start); 6] {
    let time = datetime!(2026-12-05 09:00 +02:00);
    let interval = Duration::from_millis(1500);
    let schema = "quote_received_v1".to_owned();
    [
        (
            with(|o| o.since_sequence = Some(42)),
            Start::AfterSeq(seq(42)),
        ),
        (with(|o| o.from_time = Some(time)), Start::Time(time)),
        (
            with(|o| o.from_interval = Some(interval)),
            Start::Interval(interval),
        ),
        (with(|o| o.from_now = true), Start::Now),
        (
            with(|o| o.from_latest_schema_type = Some(schema.clone())),
            Start::LatestOfSchemaType(schema.clone()),
        ),
        (
            with(|o| o.latest_n = Some(7)),
            Start::LatestN(NonZeroU32::new(7).unwrap()),
        ),
    ]
}

#[test]
fn given_each_start_selector_alone_then_it_is_the_start() {
    let cases = start_selectors();
    for (wire, start) in cases {
        let options = convert(wire.clone()).unwrap();
        assert_eq!(options.start, start, "{wire:?}");
        assert_eq!(options.delivery, Delivery::default(), "{wire:?}");
        assert_eq!(options.to_seq, None, "{wire:?}");
    }
}

#[test]
fn given_a_since_sequence_of_zero_or_below_or_a_latest_n_of_zero_then_it_starts_at_the_beginning() {
    for since in [0, -1, i64::MIN] {
        let wire = QueryRequestOptions {
            since_sequence: Some(since),
            ..Default::default()
        };
        assert_eq!(convert(wire).unwrap().start, Start::Beginning, "{since}");
    }
    let wire = QueryRequestOptions {
        latest_n: Some(0),
        ..Default::default()
    };
    assert_eq!(convert(wire).unwrap().start, Start::Beginning);
    let wire = QueryRequestOptions {
        since_sequence: Some(i64::MAX),
        ..Default::default()
    };
    assert_eq!(convert(wire).unwrap().start, Start::AfterSeq(seq(i64::MAX)));
}

#[test]
fn given_two_start_selectors_or_one_with_latest_n_then_they_are_refused_whatever_their_values() {
    let since = QueryRequestOptions {
        since_sequence: Some(0),
        ..Default::default()
    };
    let with_latest = QueryRequestOptions {
        latest_n: Some(0),
        ..since.clone()
    };
    let with_now = QueryRequestOptions {
        from_now: true,
        ..since
    };
    let latest_with_schema = QueryRequestOptions {
        latest_n: Some(3),
        from_latest_schema_type: Some(String::new()),
        ..Default::default()
    };
    for wire in [with_latest, with_now, latest_with_schema] {
        let refusal = convert(wire.clone()).unwrap_err();
        assert_eq!(
            refusal,
            QueryOptionsError::StartSelectorConflict,
            "{wire:?}"
        );
        assert_eq!(refusal.to_string(), "start selectors cannot be combined");
    }
}

#[test]
fn given_a_live_query_then_from_primary_and_at_least_are_refused_with_gos_texts() {
    let live = QueryRequestOptions::default();
    let options = live.clone().into_live().unwrap();
    assert_eq!(options.delivery, Delivery::Live);
    assert_eq!(options.start, Start::Beginning);
    let primary = QueryRequestOptions {
        from_primary: true,
        ..live.clone()
    };
    let refusal = primary.clone().into_live().unwrap_err();
    assert_eq!(refusal, QueryOptionsError::FromPrimaryOnLiveQuery);
    assert_eq!(
        refusal.to_string(),
        "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader"
    );
    assert!(convert(primary).is_ok(), "a historical read takes it");
    let at_least = QueryRequestOptions {
        at_least_sequence: Some(-5),
        ..live
    };
    let refusal = at_least.into_live().unwrap_err();
    assert_eq!(refusal, QueryOptionsError::AtLeastSequenceOnLiveQuery);
    assert_eq!(
        refusal.to_string(),
        "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused"
    );
}

#[test]
fn given_a_live_query_then_its_start_and_to_sequence_are_read_as_for_a_historical_one() {
    let wire = QueryRequestOptions {
        since_sequence: Some(4),
        to_sequence: Some(9),
        ..Default::default()
    };
    let live = wire.clone().into_live().unwrap();
    assert_eq!(live.start, Start::AfterSeq(seq(4)));
    assert_eq!(live.to_seq, Some(seq(9)));
    let conflict = QueryRequestOptions {
        from_now: true,
        ..wire
    };
    assert_eq!(
        conflict.into_live().unwrap_err(),
        QueryOptionsError::StartSelectorConflict
    );
    let below_one = QueryRequestOptions {
        to_sequence: Some(0),
        ..Default::default()
    };
    assert_eq!(
        below_one.into_live().unwrap_err(),
        QueryOptionsError::ToSequenceBelowOne(0)
    );
}

#[test]
fn given_a_historical_read_then_from_primary_and_at_least_are_kept() {
    let wire = QueryRequestOptions {
        from_primary: true,
        at_least_sequence: Some(12),
        to_sequence: Some(10),
        ..Default::default()
    };
    let options = convert(wire).unwrap();
    assert_eq!(
        options.delivery,
        Delivery::Historical(
            HistoricalRead::default()
                .with_from_primary(true)
                .with_at_least(seq(12))
        )
    );
    assert_eq!(options.to_seq, Some(seq(10)));
    assert_eq!(options.at_least_target(), Some(seq(10)));
}

#[test]
fn given_a_negative_at_least_then_it_is_refused_with_gos_text_and_zero_with_this_ports() {
    let negative = QueryRequestOptions {
        at_least_sequence: Some(-3),
        ..Default::default()
    };
    let refusal = convert(negative).unwrap_err();
    assert_eq!(refusal, QueryOptionsError::AtLeastSequenceNegative(-3));
    assert_eq!(
        refusal.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -3"
    );
    let zero = QueryRequestOptions {
        at_least_sequence: Some(0),
        ..Default::default()
    };
    let refusal = convert(zero).unwrap_err();
    assert_eq!(refusal, QueryOptionsError::AtLeastSequenceZero);
    assert_eq!(
        refusal.to_string(),
        "QueryOptions.AtLeastSequence of 0 is not accepted"
    );
    let one = QueryRequestOptions {
        at_least_sequence: Some(1),
        ..Default::default()
    };
    assert_eq!(convert(one).unwrap().at_least_target(), Some(seq(1)));
}

#[test]
fn given_a_to_sequence_below_one_then_it_is_refused_and_one_is_kept() {
    for value in [0, -1, i64::MIN] {
        let wire = QueryRequestOptions {
            to_sequence: Some(value),
            ..Default::default()
        };
        let refusal = convert(wire).unwrap_err();
        assert_eq!(refusal, QueryOptionsError::ToSequenceBelowOne(value));
        assert_eq!(
            refusal.to_string(),
            format!("QueryOptions.ToSequence must be 1 or above; it is {value}")
        );
    }
    let wire = QueryRequestOptions {
        to_sequence: Some(1),
        ..Default::default()
    };
    assert_eq!(convert(wire).unwrap().to_seq, Some(seq(1)));
}

#[test]
fn given_a_refusal_then_its_store_kind_is_other_and_it_has_no_source() {
    let all = [
        QueryOptionsError::StartSelectorConflict,
        QueryOptionsError::FromPrimaryOnLiveQuery,
        QueryOptionsError::AtLeastSequenceOnLiveQuery,
        QueryOptionsError::AtLeastSequenceNegative(-1),
        QueryOptionsError::AtLeastSequenceZero,
        QueryOptionsError::ToSequenceBelowOne(0),
        QueryOptionsError::LatestNTooLarge(4_294_967_296),
    ];
    for refusal in all {
        assert_eq!(refusal.kind(), StoreErrorKind::Other);
        assert!(std::error::Error::source(&refusal).is_none());
    }
}

#[test]
fn given_a_refusal_then_the_crates_error_holds_it_with_its_text_and_kind() {
    let error = crate::Error::from(QueryOptionsError::AtLeastSequenceNegative(-3));
    assert_eq!(
        error,
        crate::Error::QueryOptions(QueryOptionsError::AtLeastSequenceNegative(-3))
    );
    assert_eq!(
        error.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -3"
    );
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert_eq!(error.batch_position(), None);
}

// `PROTOCOL.md` section 6, v1: a `latest_n` of 0 or below is unset, as Go's
// stores read it (`memorystore/store.go:121,232`).
#[test]
fn given_a_latest_n_of_0_or_below_then_it_starts_at_the_beginning() {
    for value in [0, -1, i64::MIN] {
        let wire = with(|o| o.latest_n = Some(value));
        assert_eq!(
            convert(wire.clone()).unwrap().start,
            Start::Beginning,
            "{value}"
        );
        assert_eq!(wire.into_live().unwrap().start, Start::Beginning, "{value}");
    }
    let most = with(|o| o.latest_n = Some(i64::from(u32::MAX)));
    assert_eq!(
        convert(most).unwrap().start,
        Start::LatestN(NonZeroU32::new(u32::MAX).unwrap())
    );
}

// Go counts a present `LatestN` with a start selector whatever its value.
#[test]
fn given_a_latest_n_of_0_or_below_with_a_start_selector_then_they_cannot_be_combined() {
    for value in [0, -5] {
        let wire = with(|o| {
            o.latest_n = Some(value);
            o.from_now = true;
        });
        assert_eq!(convert(wire), Err(QueryOptionsError::StartSelectorConflict));
    }
}

#[test]
fn given_a_latest_n_above_u32_max_then_it_is_refused_with_this_ports_text() {
    for value in [4_294_967_296, i64::MAX] {
        let wire = with(|o| o.latest_n = Some(value));
        let refusal = convert(wire.clone()).unwrap_err();
        assert_eq!(refusal, QueryOptionsError::LatestNTooLarge(value));
        assert_eq!(
            refusal.to_string(),
            format!("QueryOptions.LatestN must be at most 4294967295; it is {value}")
        );
        assert_eq!(
            wire.into_live(),
            Err(QueryOptionsError::LatestNTooLarge(value))
        );
    }
}
