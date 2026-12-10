//! What the tests of a whole round share: the lines a round writes, and
//! the check of one line.

use serde_json::Value;

/// The cases of a round on one store and transport, in order.
pub(crate) const CASES: [&str; 6] = [
    "append-1",
    "append-10",
    "append-100",
    "live-1",
    "live-10",
    "live-10-last",
];

/// The lines `out` holds, each parsed as JSON.
pub(crate) fn lines(out: &[u8]) -> Vec<Value> {
    String::from_utf8(out.to_vec())
        .expect("UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of JSON"))
        .collect()
}

/// The count of samples a summary of `case` holds when each append case
/// counts `appends` calls and each live case `deliveries` events.
pub(crate) fn count(case: &str, appends: u64, deliveries: u64) -> u64 {
    match case {
        "live-1" | "live-10-last" => deliveries,
        "live-10" => deliveries * 10,
        _ => appends,
    }
}

/// Asserts that `line` is the summary of `case` on `store` and
/// `transport`, by the Rust harness, holding `count` samples whose
/// figures are in order and under a second.
pub(crate) fn assert_line(line: &Value, store: &str, transport: &str, case: &str, count: u64) {
    let named = [
        &line["harness"],
        &line["store"],
        &line["transport"],
        &line["case"],
        &line["count"],
    ];
    let expected = [
        &Value::from("rust"),
        &Value::from(store),
        &Value::from(transport),
        &Value::from(case),
        &Value::from(count),
    ];
    assert_eq!(named, expected, "{line}");
    let figures: Vec<i64> = ["median_ns", "p90_ns", "p99_ns", "max_ns"]
        .iter()
        .map(|name| line[name].as_i64().expect("a whole number"))
        .collect();
    assert!(figures.is_sorted(), "{line}");
    assert!(
        figures.iter().all(|&figure| figure.abs() < 1_000_000_000),
        "{line}"
    );
    assert_eq!(
        line.as_object().map(serde_json::Map::len),
        Some(9),
        "{line}"
    );
}

/// Asserts that `lines` are a round's, on each of `blocks` (a store and a
/// transport) in turn.
pub(crate) fn assert_round(
    lines: &[Value],
    blocks: &[(&str, &str)],
    appends: u64,
    deliveries: u64,
) {
    assert_eq!(lines.len(), blocks.len() * CASES.len());
    for (block, (store, transport)) in blocks.iter().enumerate() {
        for (offset, case) in CASES.into_iter().enumerate() {
            let line = &lines[block * CASES.len() + offset];
            assert_line(
                line,
                store,
                transport,
                case,
                count(case, appends, deliveries),
            );
        }
    }
}
