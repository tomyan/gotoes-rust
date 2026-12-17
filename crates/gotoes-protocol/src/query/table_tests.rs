//! Go's `ValidateQueryOptions` and `AtLeastTarget` for every combination of
//! the ten options being set or not, with typical values, zeros and
//! negative sequences (`golden/query_options.json`, written from Go at
//! d9c89c7 by `golden/gen/main.go`), replayed through the conversion.
//!
//! Go: `internal/store/query_options_at_least_test.go`, every test of
//! `ValidateQueryOptions` and `AtLeastTarget`: each rule they check is a
//! combination of this table. (`query_options_test.go` holds only
//! `TestResolveTimeStart`, ported in `gotoes`.)

use gotoes::QueryOptions;
use serde::Deserialize;
use time::OffsetDateTime;

use super::{QueryOptionsError, QueryRequestOptions};

const GOLDEN: &str = include_str!("../../../../golden/query_options.json");

#[derive(Deserialize)]
struct Table {
    options: Vec<String>,
    values: Vec<String>,
    errors: Vec<String>,
    /// Value set, mask, index into `errors`, and the target or `null`.
    cases: Vec<(usize, u32, usize, Option<i64>)>,
}

/// One value set of `golden/gen/main.go`.
struct Values {
    since: i64,
    to: i64,
    at_least: i64,
    latest: i64,
    interval: std::time::Duration,
    from_time: OffsetDateTime,
    schema: &'static str,
}

fn value_sets() -> [Values; 3] {
    let typical = |since, to, at_least| Values {
        since,
        to,
        at_least,
        latest: 2,
        interval: std::time::Duration::from_mins(1),
        from_time: OffsetDateTime::UNIX_EPOCH + std::time::Duration::from_hours(1),
        schema: "quote_received",
    };
    let zero = Values {
        since: 0,
        to: 0,
        at_least: 0,
        latest: 0,
        interval: std::time::Duration::ZERO,
        from_time: OffsetDateTime::UNIX_EPOCH,
        schema: "",
    };
    [typical(3, 9, 7), zero, typical(-1, -2, -3)]
}

/// The options of the mask, and whether Go's `Stream` is set.
fn options_for(mask: u32, values: &Values) -> (QueryRequestOptions, bool) {
    let set = |bit: u32| mask & (1 << bit) != 0;
    let options = QueryRequestOptions {
        since_sequence: set(0).then_some(values.since),
        from_interval: set(1).then_some(values.interval),
        from_time: set(2).then_some(values.from_time),
        from_now: set(3),
        from_latest_schema_type: set(4).then(|| values.schema.to_owned()),
        latest_n: set(6).then_some(values.latest),
        to_sequence: set(7).then_some(values.to),
        from_primary: set(8),
        at_least_sequence: set(9).then_some(values.at_least),
        limit: None,
    };
    (options, set(5))
}

/// What the conversion returns for options Go accepts: the refusal of a
/// `to_sequence` of 0 or below, then of an `at_least_sequence` of 0, or the
/// options.
fn expected_refusal_of_accepted(wire: &QueryRequestOptions) -> Option<QueryOptionsError> {
    if let Some(to) = wire.to_sequence.filter(|to| *to < 1) {
        return Some(QueryOptionsError::ToSequenceBelowOne(to));
    }
    (wire.at_least_sequence == Some(0)).then_some(QueryOptionsError::AtLeastSequenceZero)
}

/// What one case came to.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    RefusedByGo,
    RefusedHereOnly,
    Accepted,
}

/// The table, after its header is checked.
fn table() -> Table {
    let table: Table = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(
        table.options,
        [
            "since_sequence",
            "from_interval",
            "from_time",
            "from_now",
            "from_latest_schema_type",
            "stream",
            "latest_n",
            "to_sequence",
            "from_primary",
            "at_least_sequence"
        ]
    );
    assert_eq!(table.values, ["typical", "zero", "negative"]);
    assert_eq!(table.cases.len(), 3 * 1024);
    table
}

/// Converts one case's options and checks the result against Go's.
fn check(wire: &QueryRequestOptions, live: bool, go_error: &str, target: Option<i64>) -> Outcome {
    let context = format!("live {live}, {wire:?}");
    let converted = if live {
        wire.clone().into_live()
    } else {
        QueryOptions::try_from(wire.clone())
    };
    if !go_error.is_empty() {
        let refusal = converted.expect_err(&context);
        assert_eq!(refusal.to_string(), go_error, "{context}");
        return Outcome::RefusedByGo;
    }
    if let Some(refusal) = expected_refusal_of_accepted(wire) {
        assert_eq!(converted, Err(refusal), "{context}");
        return Outcome::RefusedHereOnly;
    }
    let options = converted.expect(&context);
    let target = target.map(|value| gotoes::Seq::try_from(value).unwrap());
    assert_eq!(options.at_least_target(), target, "{context}");
    Outcome::Accepted
}

#[test]
fn given_every_combination_of_options_then_the_conversion_refuses_as_go_does_with_gos_text() {
    let table = table();
    let sets = value_sets();
    let outcomes: Vec<Outcome> = table
        .cases
        .iter()
        .map(|&(set, mask, error, target)| {
            let (wire, live) = options_for(mask, &sets[set]);
            check(&wire, live, &table.errors[error], target)
        })
        .collect();
    let count = |outcome: Outcome| outcomes.iter().filter(|each| **each == outcome).count();
    assert!(count(Outcome::RefusedByGo) > 0);
    assert!(count(Outcome::Accepted) > 0);
    assert_eq!(
        count(Outcome::RefusedHereOnly),
        70,
        "the combinations Go accepts with a ToSequence of 0 or below or an AtLeastSequence of 0"
    );
}
