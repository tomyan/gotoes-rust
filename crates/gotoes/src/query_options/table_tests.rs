//! `validate` and `at_least_target` against Go, for every combination of the
//! ten options being set or not. `golden/query_options.json` records what
//! Go's `ValidateQueryOptions` and `AtLeastTarget` return for each of the
//! 1024 combinations with typical values, with zeros, and with negative
//! sequences.

use std::time::Duration;

use serde::Deserialize;
use time::OffsetDateTime;

use super::QueryOptions;

const GOLDEN: &str = include_str!("../../../../golden/query_options.json");

/// The order of the options in a case's mask, as `golden/gen/main.go` writes it.
const OPTIONS: [&str; 10] = [
    "since_sequence",
    "from_interval",
    "from_time",
    "from_now",
    "from_latest_schema_type",
    "stream",
    "latest_n",
    "to_sequence",
    "from_primary",
    "at_least_sequence",
];

#[derive(Deserialize)]
struct Table {
    options: Vec<String>,
    values: Vec<String>,
    errors: Vec<String>,
    /// Value set, mask, index into `errors`, and the target or `null`.
    cases: Vec<(usize, u32, usize, Option<i64>)>,
}

/// One set of values for the options that hold one.
struct Values {
    since: i64,
    to: i64,
    at_least: i64,
    latest: u32,
    interval: Duration,
    from_time: OffsetDateTime,
    schema: &'static str,
}

/// The three value sets of `golden/gen/main.go`: typical, zero, negative.
fn value_sets() -> [Values; 3] {
    let hour_after_epoch = OffsetDateTime::UNIX_EPOCH + Duration::from_hours(1);
    let typical = |since, to, at_least| Values {
        since,
        to,
        at_least,
        latest: 2,
        interval: Duration::from_mins(1),
        from_time: hour_after_epoch,
        schema: "quote_received",
    };
    let zero = Values {
        since: 0,
        to: 0,
        at_least: 0,
        latest: 0,
        interval: Duration::ZERO,
        from_time: OffsetDateTime::UNIX_EPOCH,
        schema: "",
    };
    [typical(3, 9, 7), zero, typical(-1, -2, -3)]
}

fn options_for(mask: u32, values: &Values) -> QueryOptions {
    let set = |bit: u32| mask & (1 << bit) != 0;
    QueryOptions {
        since_sequence: set(0).then_some(values.since),
        from_interval: set(1).then_some(values.interval),
        from_time: set(2).then_some(values.from_time),
        from_now: set(3),
        from_latest_schema_type: set(4).then(|| values.schema.to_owned()),
        stream: set(5),
        latest_n: set(6).then_some(values.latest),
        to_sequence: set(7).then_some(values.to),
        from_primary: set(8),
        at_least_sequence: set(9).then_some(values.at_least),
    }
}

fn table() -> Table {
    let table: Table = serde_json::from_str(GOLDEN).expect("golden/query_options.json decodes");
    assert_eq!(table.options, OPTIONS, "the order of the options in a mask");
    assert_eq!(table.values, ["typical", "zero", "negative"]);
    assert_eq!(
        table.cases.len(),
        3 * 1024,
        "three value sets, every combination of ten options"
    );
    assert_eq!(
        table.errors.len(),
        5,
        "accepted, three refusals, and one negative value"
    );
    table
}

#[test]
fn given_every_combination_of_options_when_validated_then_the_result_is_gos() {
    let table = table();
    let sets = value_sets();
    for &(set, mask, error, _) in &table.cases {
        let options = options_for(mask, &sets[set]);
        let refusal = options
            .validate()
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert_eq!(
            refusal, table.errors[error],
            "{} values, {options:?}",
            table.values[set]
        );
    }
}

#[test]
fn given_every_combination_of_options_when_the_target_is_asked_then_it_is_gos() {
    let table = table();
    let sets = value_sets();
    for &(set, mask, _, target) in &table.cases {
        let options = options_for(mask, &sets[set]);
        assert_eq!(
            options.at_least_target(),
            target,
            "{} values, {options:?}",
            table.values[set]
        );
    }
}
