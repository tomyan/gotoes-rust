//! Tests over generated strings, for the two rules that compare text
//! exactly: parsing the name of a health state or condition, and the
//! reserved-key rule. An example list cannot hold every string that is
//! nearly a name; these tests try every single-character insertion,
//! deletion and substitution of each real value, and a few thousand strings
//! from a fixed sequence, so every run tries the same strings. The text of
//! a refusal is compared with `Debug`'s quoting for every character.

use std::collections::HashSet;

use crate::{
    HealthCondition, HealthState, UnknownHealthCondition, UnknownHealthState, refuse_reserved_key,
};

/// The strings of Go's three states.
const STATE_NAMES: [&str; 3] = ["ok", "degraded", "failed"];

/// The strings of Go's fourteen conditions.
const CONDITION_NAMES: [&str; 14] = [
    "erasure_overdue",
    "reader_failing",
    "reader_stopped",
    "replica_on_writable_connection",
    "writes_refused",
    "primary_unreachable",
    "replica_unreachable",
    "endpoint_check_failed",
    "replica_missed_read_deadline",
    "hole_open",
    "checkpoints_not_advancing",
    "not_streaming_from_primary",
    "not_started",
    "closed",
];

/// The reserved namespace, then the two reserved aggregate types.
const RESERVED_NAMESPACE: &str = "system";
const RESERVED_AGGREGATE_TYPES: [&str; 2] = ["system", "watermark"];

/// The characters strings are made from: the lower-case letters and the
/// underscore, which between them spell every real value; upper case; white
/// space; quotes; control characters (NUL, ESC, DEL) and characters outside
/// ASCII that do not print (a byte-order mark, a no-break space, a soft
/// hyphen, a zero-width space, a line separator, NEL and a combining acute
/// accent), which a refusal's text must quote as `Debug` does; and letters
/// outside ASCII, one of which (U+017F) folds to "s" and one (U+FF53) is a
/// full-width "s".
fn alphabet() -> Vec<char> {
    let mut out: Vec<char> = ('a'..='z').collect();
    out.extend("_-. \t\n\r\0\u{1b}\u{7f}\u{feff}\u{a0}\u{ad}\u{200b}\u{2028}\u{85}\u{301}\"'ASYWEMOK\u{e9}\u{17f}\u{ff53}".chars());
    out
}

/// A linear congruential sequence with a fixed seed (the multiplier and
/// increment are Knuth's for MMIX).
struct Sequence(u64);

impl Sequence {
    /// The next number below `bound`, from the high bits of the state.
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let high = usize::try_from(self.0 >> 33).expect("31 bits fit");
        high % bound
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Every string one insertion, deletion or substitution away from `value`,
/// over the alphabet.
fn single_edits(value: &str, alphabet: &[char]) -> Vec<String> {
    let characters: Vec<char> = value.chars().collect();
    let mut out = Vec::new();
    for position in 0..=characters.len() {
        for &added in alphabet {
            let mut inserted = characters.clone();
            inserted.insert(position, added);
            out.push(inserted.into_iter().collect());
        }
    }
    for position in 0..characters.len() {
        let mut deleted = characters.clone();
        deleted.remove(position);
        out.push(deleted.into_iter().collect());
        for &replacement in alphabet {
            let mut substituted = characters.clone();
            substituted[position] = replacement;
            out.push(substituted.into_iter().collect());
        }
    }
    out
}

/// One string from the sequence: a real value with one to three edits at
/// positions the sequence chooses, or up to twelve characters of the
/// alphabet.
fn generated(sequence: &mut Sequence, values: &[&str], alphabet: &[char]) -> String {
    if sequence.below(4) == 0 {
        let length = sequence.below(13);
        return (0..length).map(|_| sequence.pick(alphabet)).collect();
    }
    let mut characters: Vec<char> = sequence.pick(values).chars().collect();
    for _ in 0..=sequence.below(3) {
        let position = sequence.below(characters.len() + 1);
        match sequence.below(3) {
            0 => characters.insert(position, sequence.pick(alphabet)),
            1 if position < characters.len() => {
                characters.remove(position);
            }
            _ if position < characters.len() => characters[position] = sequence.pick(alphabet),
            _ => {}
        }
    }
    characters.into_iter().collect()
}

/// The real values, every single edit of each, and `count` strings from the
/// sequence.
fn candidates(values: &[&str], seed: u64, count: usize) -> Vec<String> {
    let alphabet = alphabet();
    let mut out: Vec<String> = values.iter().map(|&value| value.to_owned()).collect();
    for value in values {
        out.extend(single_edits(value, &alphabet));
    }
    let mut sequence = Sequence(seed);
    out.extend((0..count).map(|_| generated(&mut sequence, values, &alphabet)));
    out
}

/// Every state and condition name.
fn health_names() -> Vec<&'static str> {
    STATE_NAMES.into_iter().chain(CONDITION_NAMES).collect()
}

#[test]
fn given_the_generator_then_it_makes_many_distinct_strings_and_the_same_ones_each_run() {
    let first = candidates(&health_names(), 7, 4000);
    assert_eq!(first, candidates(&health_names(), 7, 4000));
    let distinct: HashSet<&str> = first.iter().map(String::as_str).collect();
    assert!(
        distinct.len() > 20_000,
        "distinct strings: {}",
        distinct.len()
    );
    let samples = [
        "ok",
        "closed",
        "failed\r",
        "\tok",
        "hole.open",
        "\"ok",
        "o\u{1b}k",
        "closed\u{7f}",
        "\u{feff}ok",
        "ok\u{a0}",
        "",
    ];
    let missing: Vec<&str> = samples
        .into_iter()
        .filter(|sample| !distinct.contains(sample))
        .collect();
    assert!(missing.is_empty(), "not generated: {missing:?}");
}

/// Checks the refusal of `text`: it is not one of `names`, the error names
/// it, and the error's text quotes it as `Debug` does.
fn assert_refused(text: &str, names: &[&str], name: &str, message: &str, kind: &str) {
    assert!(!names.contains(&text), "{text:?} was refused");
    assert_eq!(name, text);
    assert_eq!(message, format!("unknown health {kind} {text:?}"));
}

#[test]
fn given_a_generated_string_that_is_not_a_states_name_when_parsed_then_it_is_refused_naming_it() {
    let mut accepted = 0;
    for text in candidates(&health_names(), 7, 4000) {
        match text.parse::<HealthState>() {
            Ok(state) => {
                assert!(
                    STATE_NAMES.contains(&text.as_str()),
                    "{text:?} was accepted"
                );
                assert_eq!(state.as_str(), text);
                accepted += 1;
            }
            Err(error) => assert_refused(
                &text,
                &STATE_NAMES,
                &error.name,
                &error.to_string(),
                "state",
            ),
        }
    }
    assert!(accepted >= STATE_NAMES.len(), "each real name was tried");
}

#[test]
fn given_a_generated_string_that_is_not_a_conditions_name_when_parsed_then_it_is_refused_naming_it()
{
    let mut accepted = 0;
    for text in candidates(&health_names(), 11, 4000) {
        match text.parse::<HealthCondition>() {
            Ok(condition) => {
                assert!(
                    CONDITION_NAMES.contains(&text.as_str()),
                    "{text:?} was accepted"
                );
                assert_eq!(condition.as_str(), text);
                accepted += 1;
            }
            Err(error) => assert_refused(
                &text,
                &CONDITION_NAMES,
                &error.name,
                &error.to_string(),
                "condition",
            ),
        }
    }
    assert!(
        accepted >= CONDITION_NAMES.len(),
        "each real name was tried"
    );
}

/// Whether Go refuses the key: namespace `system` with one of the two
/// reserved aggregate types, compared exactly.
fn is_reserved(namespace: &str, aggregate_type: &str) -> bool {
    namespace == RESERVED_NAMESPACE && RESERVED_AGGREGATE_TYPES.contains(&aggregate_type)
}

/// Checks one key and returns whether it was refused.
fn check_key(namespace: &str, aggregate_type: &str) -> bool {
    let result = refuse_reserved_key(namespace, aggregate_type);
    assert_eq!(
        result.is_err(),
        is_reserved(namespace, aggregate_type),
        "namespace {namespace:?}, aggregate type {aggregate_type:?}"
    );
    result.is_err()
}

#[test]
fn given_a_generated_key_other_than_the_two_reserved_ones_then_it_is_accepted() {
    let namespaces = candidates(&[RESERVED_NAMESPACE], 13, 3000);
    let aggregate_types = candidates(&RESERVED_AGGREGATE_TYPES, 17, 3000);
    let mut refused = 0;
    // Every candidate namespace with each reserved aggregate type, and the
    // reserved namespace with every candidate aggregate type.
    for namespace in &namespaces {
        for aggregate_type in RESERVED_AGGREGATE_TYPES {
            refused += usize::from(check_key(namespace, aggregate_type));
        }
    }
    for aggregate_type in &aggregate_types {
        refused += usize::from(check_key(RESERVED_NAMESPACE, aggregate_type));
    }
    // Pairs of candidates the sequence chooses.
    let mut sequence = Sequence(19);
    for _ in 0..20_000 {
        let namespace = &namespaces[sequence.below(namespaces.len())];
        let aggregate_type = &aggregate_types[sequence.below(aggregate_types.len())];
        refused += usize::from(check_key(namespace, aggregate_type));
    }
    assert!(
        refused >= 4,
        "the two reserved keys were tried each way: {refused}"
    );
}

/// Every Unicode scalar value, alone and after a letter: `Debug` quotes a
/// combining mark at the start of a string differently from one after
/// another character.
fn every_character_alone_and_after_a_letter() -> impl Iterator<Item = String> {
    (0..=0x0010_FFFF_u32)
        .filter_map(char::from_u32)
        .flat_map(|character| [character.to_string(), format!("a{character}")])
}

#[test]
fn given_any_character_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does() {
    let mut tried = 0;
    for name in every_character_alone_and_after_a_letter() {
        let state = UnknownHealthState { name: name.clone() };
        assert_eq!(state.to_string(), format!("unknown health state {name:?}"));
        let condition = UnknownHealthCondition { name: name.clone() };
        assert_eq!(
            condition.to_string(),
            format!("unknown health condition {name:?}")
        );
        tried += 1;
    }
    assert_eq!(tried, 2 * 1_112_064, "every scalar value, twice");
}
