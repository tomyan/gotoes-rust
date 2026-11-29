//! The wire form against Go, for every combination of the ten options
//! being set or not. `golden/query_options.json` records what Go's
//! `ValidateQueryOptions` returns for each of the 1024 combinations with
//! typical values, with zeros, and with negative sequences. Each set of
//! options is written to the wire and read back: the options read must be
//! the ones written, and the validation result must be the one Go recorded.
//!
//! The values and the reading of a mask are those of
//! `crates/gotoes/src/query_options/table_tests.rs`.

use std::time::Duration;

use gotoes::QueryOptions;
use serde::Deserialize;
use time::OffsetDateTime;

use super::{QueryDecodeError, QueryEncodeError, decode, decode_query, encode_query};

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

/// The bit of `latest_n` in a mask, and the index of the value set of zeros.
const LATEST_N_BIT: u32 = 6;
const ZERO_VALUES: usize = 1;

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
        latest_n: set(LATEST_N_BIT).then_some(values.latest),
        to_sequence: set(7).then_some(values.to),
        from_primary: set(8),
        at_least_sequence: set(9).then_some(values.at_least),
    }
}

fn table() -> Table {
    let table: Table = serde_json::from_str(GOLDEN).expect("golden/query_options.json decodes");
    assert_eq!(table.options, OPTIONS, "the order of the options in a mask");
    assert_eq!(table.values, ["typical", "zero", "negative"]);
    assert_eq!(table.cases.len(), 3 * 1024, "three value sets, ten options");
    assert_eq!(table.errors.len(), 5, "accepted and four refusals");
    assert_eq!(table.errors[0], "", "index 0 is accepted");
    table
}

/// The one kind of case the wire cannot express: `latest_n` of 0, which is
/// outside 1 to 100. It is set in half of the value set of zeros.
fn wire_cannot_express(set: usize, mask: u32) -> bool {
    set == ZERO_VALUES && mask & (1 << LATEST_N_BIT) != 0
}

/// Writes `options` to the wire and checks what was carried: every option
/// but `stream`, which the object does not hold.
fn carried_text(options: &QueryOptions) -> String {
    let text = encode_query(&[], options).expect("the wire can express the options");
    let (filters, mut carried) = decode::unvalidated(text.as_bytes()).expect("the text decodes");
    assert!(filters.is_empty(), "{text}");
    assert!(!carried.stream, "the object has no stream field: {text}");
    carried.stream = options.stream;
    assert_eq!(&carried, options, "{text}");
    text
}

/// Checks the server's answer to `text` on the route `options.stream` names
/// against Go's refusal, which is empty when Go accepts. Returns whether
/// the query was accepted.
fn answer_is_gos(text: &str, options: &QueryOptions, go_refusal: &str) -> bool {
    match decode_query(text.as_bytes(), options.stream) {
        Ok(decoded) => {
            assert_eq!(go_refusal, "", "Go refuses {options:?}");
            assert_eq!(decoded, (Vec::new(), options.clone()), "{text}");
            true
        }
        Err(refusal) => {
            assert!(
                matches!(refusal, QueryDecodeError::InvalidQueryOptions(_)),
                "{text}"
            );
            assert_eq!(refusal.kind(), "invalid_query_options", "{text}");
            assert_eq!(refusal.to_string(), go_refusal, "{options:?}");
            false
        }
    }
}

#[test]
fn given_every_combination_of_options_when_sent_over_the_wire_then_the_result_is_gos() {
    let table = table();
    let sets = value_sets();
    let (mut accepted, mut refused) = (0, 0);
    let expressible =
        |&&(set, mask, _, _): &&(usize, u32, usize, Option<i64>)| !wire_cannot_express(set, mask);
    for &(set, mask, error, _) in table.cases.iter().filter(expressible) {
        let options = options_for(mask, &sets[set]);
        let text = carried_text(&options);
        if answer_is_gos(&text, &options, &table.errors[error]) {
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    assert_eq!(accepted + refused, 3 * 1024 - 512);
    assert!(
        accepted > 100 && refused > 2000,
        "{accepted} accepted, {refused} refused"
    );
}

#[test]
fn given_a_latest_n_of_zero_when_encoded_then_the_wire_cannot_express_it() {
    let table = table();
    let sets = value_sets();
    let mut inexpressible = 0;
    for &(set, mask, _, _) in &table.cases {
        if wire_cannot_express(set, mask) {
            let options = options_for(mask, &sets[set]);
            let refusal = Err(QueryEncodeError::LatestNOutOfRange(0));
            assert_eq!(encode_query(&[], &options), refusal, "{options:?}");
            inexpressible += 1;
        }
    }
    assert_eq!(inexpressible, 512, "half of the value set of zeros");
}
