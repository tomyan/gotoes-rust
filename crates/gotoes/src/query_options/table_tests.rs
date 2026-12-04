//! The types against Go's validation, for every combination of the ten
//! options being set or not. `golden/query_options.json` records what Go's
//! `ValidateQueryOptions` and `AtLeastTarget` return for each of the 1024
//! combinations with typical values, with zeros, and with negative
//! sequences. Each combination is converted to this crate's form as Go's
//! stores read it (`go_form_tests.rs`): every combination Go refuses must
//! have no form, and every one Go accepts must have one, except those whose
//! `ToSequence` is 0 or below or whose `AtLeastSequence` is 0.

use std::time::Duration;

use serde::Deserialize;
use time::OffsetDateTime;

use super::go_form_tests::GoOptions;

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

/// The bits of `to_sequence` and `at_least_sequence` in a mask.
const TO_SEQUENCE: u32 = 1 << 7;
const AT_LEAST_SEQUENCE: u32 = 1 << 9;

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

fn options_for(mask: u32, values: &Values) -> GoOptions {
    let set = |bit: u32| mask & (1 << bit) != 0;
    GoOptions {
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

// Go: internal/store/query_options_test.go and
// query_options_at_least_test.go, every test of ValidateQueryOptions: each
// rule they check is a combination of this table.
#[test]
fn given_every_combination_of_options_then_go_refuses_exactly_those_with_no_form() {
    let table = table();
    let sets = value_sets();
    let mut without_form_but_accepted = 0;
    for &(set, mask, error, _) in &table.cases {
        let values = &sets[set];
        let go = options_for(mask, values);
        let accepted = table.errors[error].is_empty();
        let has_form = go.rust_form().is_some();
        let bound_below_one = (mask & TO_SEQUENCE != 0 && values.to < 1)
            || (mask & AT_LEAST_SEQUENCE != 0 && values.at_least == 0);
        let context = format!("{} values, {go:?}", table.values[set]);
        if accepted && !has_form {
            assert!(
                bound_below_one,
                "Go accepts it and it has no form: {context}"
            );
            without_form_but_accepted += 1;
        } else {
            assert_eq!(has_form, accepted, "{context}");
        }
    }
    assert_eq!(
        without_form_but_accepted, 70,
        "the combinations Go accepts with a ToSequence of 0 or below or an AtLeastSequence of 0"
    );
}

#[test]
fn given_every_combination_with_a_form_when_the_target_is_asked_then_it_is_gos() {
    let table = table();
    let sets = value_sets();
    for &(set, mask, _, target) in &table.cases {
        let go = options_for(mask, &sets[set]);
        let Some(options) = go.rust_form() else {
            continue;
        };
        assert_eq!(
            options.at_least_target().map(i64::from),
            target,
            "{} values, {go:?}",
            table.values[set]
        );
    }
}
