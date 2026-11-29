//! Tests for the reserved-key rule itself. Go asserts it through its stores
//! in `internal/testutil/reserved_key_contract.go`; how a store applies the
//! rule on append is tested with the stores. `golden/reserved_keys.json`
//! records what Go's `store.RefuseReservedKey` returns for every pair of its
//! values as the namespace and the aggregate type.

use std::collections::HashMap;

use serde::Deserialize;

use super::{ReservedKeyError, refuse_reserved_key};

const GOLDEN: &str = include_str!("../../../../golden/reserved_keys.json");

const SYSTEM_TEXT: &str = r#"event key namespace "system", aggregate type "system" is reserved for the store's gap markers and watermark checkpoints"#;
const WATERMARK_TEXT: &str = r#"event key namespace "system", aggregate type "watermark" is reserved for the store's gap markers and watermark checkpoints"#;

#[derive(Deserialize)]
struct Table {
    values: Vec<String>,
    errors: Vec<String>,
    /// Index of the namespace, index of the aggregate type, index into
    /// `errors`. A pair that is not listed is accepted.
    refused: Vec<(usize, usize, usize)>,
}

fn table() -> Table {
    serde_json::from_str(GOLDEN).expect("golden/reserved_keys.json decodes")
}

fn refusal(namespace: &str, aggregate_type: &str) -> ReservedKeyError {
    refuse_reserved_key(namespace, aggregate_type).expect_err("the key is reserved")
}

#[test]
fn given_gos_table_then_it_holds_the_values_the_tests_rely_on() {
    let table = table();
    assert_eq!(table.values.len(), 32);
    for value in [
        "system",
        "watermark",
        "",
        "System",
        "WATERMARK",
        "sys",
        "systems",
        "quote",
        "\tsystem",
        "system\t",
        "system\r",
        "\twatermark",
        "watermark\t",
        "watermark\r",
    ] {
        assert!(table.values.iter().any(|held| held == value), "{value:?}");
    }
    assert_eq!(table.errors, [SYSTEM_TEXT, WATERMARK_TEXT]);
    assert_eq!(table.refused, [(0, 0, 0), (0, 1, 1)]);
    assert_eq!(&table.values[..2], ["system", "watermark"]);
}

#[test]
fn given_every_pair_of_gos_values_when_checked_then_the_result_is_gos() {
    let table = table();
    let refused: HashMap<(usize, usize), &str> = table
        .refused
        .iter()
        .map(|&(namespace, aggregate_type, error)| {
            ((namespace, aggregate_type), table.errors[error].as_str())
        })
        .collect();
    let mut checked = 0;
    for (namespace_index, namespace) in table.values.iter().enumerate() {
        for (type_index, aggregate_type) in table.values.iter().enumerate() {
            let text = refuse_reserved_key(namespace, aggregate_type)
                .err()
                .map(|error| error.to_string());
            let go = refused
                .get(&(namespace_index, type_index))
                .map(|text| (*text).to_owned());
            assert_eq!(
                text, go,
                "namespace {namespace:?}, aggregate type {aggregate_type:?}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 32 * 32);
}

// Go: RunReservedKeyContract, "it is refused naming the key", for the two
// aggregate types in the order Go lists them.
#[test]
fn given_namespace_system_and_a_reserved_aggregate_type_then_it_is_refused_naming_the_key() {
    for aggregate_type in ["watermark", "system"] {
        let error = refusal("system", aggregate_type);
        let text = error.to_string();
        assert!(text.contains("reserved"), "{text}");
        let key = format!(r#"namespace "system", aggregate type "{aggregate_type}""#);
        assert!(text.contains(&key), "{text}");
        assert_eq!(error.namespace(), "system");
        assert_eq!(error.aggregate_type(), aggregate_type);
    }
}

#[test]
fn given_each_reserved_key_then_the_error_text_is_gos_word_for_word() {
    assert_eq!(refusal("system", "system").to_string(), SYSTEM_TEXT);
    assert_eq!(refusal("system", "watermark").to_string(), WATERMARK_TEXT);
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_compared_by_its_key() {
    let system = refusal("system", "system");
    let watermark = refusal("system", "watermark");
    assert_ne!(system, watermark);
    assert_eq!(system.clone(), refusal("system", "system"));
    let standard: &dyn std::error::Error = &watermark;
    assert_eq!(standard.to_string(), WATERMARK_TEXT);
    assert!(standard.source().is_none());
}

#[test]
fn given_the_reserved_values_the_other_way_round_then_the_key_is_accepted() {
    assert_eq!(refuse_reserved_key("watermark", "system"), Ok(()));
    assert_eq!(refuse_reserved_key("watermark", "watermark"), Ok(()));
    assert_eq!(refuse_reserved_key("delivery", "system"), Ok(()));
    assert_eq!(refuse_reserved_key("delivery", "watermark"), Ok(()));
    assert_eq!(refuse_reserved_key("system", "quote"), Ok(()));
    assert_eq!(refuse_reserved_key("delivery", "quote"), Ok(()));
}

#[test]
fn given_an_empty_value_then_the_key_is_accepted() {
    assert_eq!(refuse_reserved_key("", ""), Ok(()));
    assert_eq!(refuse_reserved_key("system", ""), Ok(()));
    assert_eq!(refuse_reserved_key("", "system"), Ok(()));
    assert_eq!(refuse_reserved_key("", "watermark"), Ok(()));
}

/// Strings near `value` that are not it.
fn near_misses(value: &str) -> Vec<String> {
    let mut capitalised = value.to_owned();
    capitalised[..1].make_ascii_uppercase();
    let mut out = vec![
        value.to_ascii_uppercase(),
        capitalised,
        format!(" {value}"),
        format!("{value} "),
        format!("{value}\n"),
        format!("\n{value}"),
        format!("{value}\r\n"),
        format!("{value}\r"),
        format!("\r{value}"),
        format!("{value}\t"),
        format!("\t{value}"),
        format!("{value}\0"),
        format!("{value}s"),
        format!("{value}{value}"),
        // U+017F, a letter that lower-cases to "s" under Unicode folding.
        value.replace('s', "\u{17f}"),
    ];
    // Every part of it: each beginning, each ending and each middle.
    for start in 0..value.len() {
        out.extend((start..value.len()).map(|end| value[start..end].to_owned()));
        out.push(value[start..].to_owned());
    }
    out.retain(|near| near != value);
    out
}

#[test]
fn given_a_value_near_a_reserved_one_then_the_key_is_accepted() {
    for near in near_misses("system") {
        for aggregate_type in ["system", "watermark"] {
            assert_eq!(
                refuse_reserved_key(&near, aggregate_type),
                Ok(()),
                "namespace {near:?}"
            );
        }
    }
    for reserved in ["system", "watermark"] {
        let near_types = near_misses(reserved);
        assert!(near_types.len() >= 18, "the near misses were tried");
        for near in near_types {
            assert_eq!(
                refuse_reserved_key("system", &near),
                Ok(()),
                "aggregate type {near:?}"
            );
        }
    }
}
