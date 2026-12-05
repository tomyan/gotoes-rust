//! `equal_json` and `idempotency_conflict_reason` against Go.
//!
//! `golden/json_equality.json` lists texts, and for every ordered pair of
//! them what Go's `EqualJSON` returns: character `j` of `equal[i]` is `1`
//! when `EqualJSON(inputs[i], inputs[j])` is true. Every pair is in the table
//! in both orders. `golden/json_equality_deep.json` is the same for values
//! nested to Go's limit of 10000, values holding more than 10000 arrays or
//! objects side by side, and long arrays of numbers, which are too long to
//! pair with every other text, with six short texts to pair them with.
//! `golden/idempotency.json` holds Go's two reason texts and
//! what `IdempotencyConflictReason` returns for each of its cases.

use serde::Deserialize;

use super::{EventContent, IdempotencyConflictReason, equal_json, idempotency_conflict_reason};

const PAIRS: &str = include_str!("../../../../golden/json_equality.json");
const DEEP_PAIRS: &str = include_str!("../../../../golden/json_equality_deep.json");
const IDEMPOTENCY: &str = include_str!("../../../../golden/idempotency.json");

/// One text, in the three forms `golden/gen/main.go` writes.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Input {
    /// The text itself.
    Text(String),
    /// The bytes in hexadecimal, for a text that is not UTF-8.
    Hex(String),
    /// `before`, then `depth` copies of `open`, then `leaf`, then `depth`
    /// copies of `shut`, then `after`.
    Nested {
        #[serde(default)]
        before: String,
        open: String,
        depth: usize,
        leaf: String,
        shut: String,
        #[serde(default)]
        after: String,
    },
}

impl Input {
    fn bytes(&self) -> Vec<u8> {
        match self {
            Input::Text(text) => text.clone().into_bytes(),
            Input::Hex(digits) => digits
                .as_bytes()
                .chunks(2)
                .map(|pair| {
                    let pair = std::str::from_utf8(pair).expect("hexadecimal digits are ASCII");
                    u8::from_str_radix(pair, 16).expect("two hexadecimal digits")
                })
                .collect(),
            Input::Nested {
                before,
                open,
                depth,
                leaf,
                shut,
                after,
            } => {
                let (opened, shut) = (open.repeat(*depth), shut.repeat(*depth));
                [before.as_str(), &opened, leaf, &shut, after]
                    .concat()
                    .into_bytes()
            }
        }
    }
}

#[derive(Deserialize)]
struct PairTable {
    inputs: Vec<Input>,
    equal: Vec<String>,
}

/// The texts of a table and Go's answer for each ordered pair, after
/// checking the table has the size expected and holds both answers.
fn pairs(golden: &str, inputs: usize, equal_pairs: usize) -> (Vec<Vec<u8>>, Vec<Vec<bool>>) {
    let table: PairTable = serde_json::from_str(golden).expect("the table decodes");
    assert_eq!(table.inputs.len(), inputs, "texts in the table");
    assert_eq!(table.equal.len(), inputs, "one row for each text");
    let rows: Vec<Vec<bool>> = table
        .equal
        .iter()
        .map(|row| row.bytes().map(|answer| answer == b'1').collect())
        .collect();
    assert!(rows.iter().all(|row| row.len() == inputs), "row lengths");
    let equal = rows.iter().flatten().filter(|answer| **answer).count();
    assert_eq!(equal, equal_pairs, "pairs Go finds equal");
    (table.inputs.iter().map(Input::bytes).collect(), rows)
}

/// Each ordered pair whose left text is in `share` and for which
/// `equal_json` does not give Go's answer: the two texts and Go's answer.
fn differences<'a>(
    texts: &'a [Vec<u8>],
    rows: &'a [Vec<bool>],
    share: Share,
) -> impl Iterator<Item = (&'a [u8], &'a [u8], bool)> {
    let lefts = texts.iter().zip(rows).skip(share.index).step_by(share.of);
    lefts
        .flat_map(move |(left, row)| {
            let rights = texts.iter().zip(row);
            rights.map(move |(right, &go)| (left.as_slice(), right.as_slice(), go))
        })
        .filter(|&(left, right, go)| equal_json(left, right) != go)
}

/// The start of a text, for a failure message.
fn shown(text: &[u8]) -> String {
    let start = &text[..text.len().min(80)];
    format!("{:?}", String::from_utf8_lossy(start))
}

/// One share of a table's rows: every `of`th row, starting at `index`. A
/// table is checked in shares so that each test is short and the shares
/// run side by side.
#[derive(Clone, Copy)]
struct Share {
    index: usize,
    of: usize,
}

fn assert_as_go(golden: &str, inputs: usize, equal_pairs: usize, share: Share) {
    assert!(share.index < share.of, "the share is one of the shares");
    let (texts, rows) = pairs(golden, inputs, equal_pairs);
    let mut wrong = differences(&texts, &rows, share);
    let first: Vec<String> = wrong
        .by_ref()
        .take(20)
        .map(|(left, right, go)| format!("Go says {go} for {} and {}", shown(left), shown(right)))
        .collect();
    let count = first.len() + wrong.count();
    assert_eq!(count, 0, "pairs differ from Go; the first: {first:#?}");
}

fn assert_texts_as_go(index: usize) {
    assert_as_go(PAIRS, 852, 5190, Share { index, of: 6 });
}

fn assert_deep_texts_as_go(index: usize) {
    assert_as_go(DEEP_PAIRS, 39, 46, Share { index, of: 6 });
}

#[test]
fn given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_1_of_6() {
    assert_texts_as_go(0);
}

#[test]
fn given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_2_of_6() {
    assert_texts_as_go(1);
}

#[test]
fn given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_3_of_6() {
    assert_texts_as_go(2);
}

#[test]
fn given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_4_of_6() {
    assert_texts_as_go(3);
}

#[test]
fn given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_5_of_6() {
    assert_texts_as_go(4);
}

#[test]
fn given_every_ordered_pair_of_the_texts_when_compared_then_the_answer_is_gos_share_6_of_6() {
    assert_texts_as_go(5);
}

#[test]
fn given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_1_of_6() {
    assert_deep_texts_as_go(0);
}

#[test]
fn given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_2_of_6() {
    assert_deep_texts_as_go(1);
}

#[test]
fn given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_3_of_6() {
    assert_deep_texts_as_go(2);
}

#[test]
fn given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_4_of_6() {
    assert_deep_texts_as_go(3);
}

#[test]
fn given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_5_of_6() {
    assert_deep_texts_as_go(4);
}

#[test]
fn given_every_ordered_pair_of_the_deep_texts_when_compared_then_the_answer_is_gos_share_6_of_6() {
    assert_deep_texts_as_go(5);
}

#[derive(Deserialize)]
struct ReasonTable {
    schema_type_reason: String,
    payload_reason: String,
    cases: Vec<ReasonCase>,
}

#[derive(Deserialize)]
struct ReasonCase {
    name: String,
    prepared_schema_type: String,
    prepared_data: String,
    stored_schema_type: String,
    stored_data: String,
    reason: String,
}

fn reason_table() -> ReasonTable {
    serde_json::from_str(IDEMPOTENCY).expect("golden/idempotency.json decodes")
}

#[test]
fn given_each_reason_when_displayed_then_the_text_is_gos_constant() {
    let table = reason_table();
    assert_eq!(table.schema_type_reason, "schema type differs");
    assert_eq!(table.payload_reason, "payload differs");
    assert_eq!(
        IdempotencyConflictReason::SchemaTypeDiffers.to_string(),
        table.schema_type_reason
    );
    assert_eq!(
        IdempotencyConflictReason::PayloadDiffers.to_string(),
        table.payload_reason
    );
}

#[test]
fn given_each_case_of_the_table_when_classified_then_the_reason_is_gos() {
    let table = reason_table();
    assert_eq!(table.cases.len(), 17);
    for expected in ["", "schema type differs", "payload differs"] {
        let cases = table.cases.iter().filter(|case| case.reason == expected);
        assert!(cases.count() >= 3, "cases with the reason {expected:?}");
    }
    for case in &table.cases {
        let prepared = EventContent {
            schema_type: &case.prepared_schema_type,
            data: case.prepared_data.as_bytes(),
        };
        let stored = EventContent {
            schema_type: &case.stored_schema_type,
            data: case.stored_data.as_bytes(),
        };
        let reason = idempotency_conflict_reason(prepared, stored);
        let text = reason.map(|reason| reason.to_string()).unwrap_or_default();
        assert_eq!(text, case.reason, "{}", case.name);
    }
}
