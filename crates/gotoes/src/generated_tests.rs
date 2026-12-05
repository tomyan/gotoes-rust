//! Strings near the real values of the rules that compare text exactly,
//! for the tests of those rules: every single-character insertion, deletion
//! and substitution of each real value, a few thousand strings from a fixed
//! sequence, so every run tries the same strings, and a list of near misses
//! written by hand. The tests over them are with each rule: the health
//! names in `health/tests/generated_tests.rs`, the reserved-key rule in
//! `reserved_key/tests.rs`.

use std::collections::HashSet;

/// The strings of Go's three states.
pub(crate) const STATE_NAMES: [&str; 3] = ["ok", "degraded", "failed"];

/// The strings of Go's fourteen conditions.
pub(crate) const CONDITION_NAMES: [&str; 14] = [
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
pub(crate) struct Sequence(pub(crate) u64);

impl Sequence {
    /// The next number below `bound`, from the high bits of the state.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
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
pub(crate) fn candidates(values: &[&str], seed: u64, count: usize) -> Vec<String> {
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
pub(crate) fn health_names() -> Vec<&'static str> {
    STATE_NAMES.into_iter().chain(CONDITION_NAMES).collect()
}

/// Strings near `value` that are not it: another case, white space around
/// it, a character more, a letter that folds to one of its letters, its
/// separators changed, and every part of it.
pub(crate) fn near_misses(value: &str) -> Vec<String> {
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
        format!("\r\n{value}"),
        format!("{value}\r"),
        format!("\r{value}"),
        format!("{value}\t"),
        format!("\t{value}"),
        format!("{value}\0"),
        format!("{value}_"),
        format!("{value}s"),
        format!("{value}{value}"),
        value.replace('_', "-"),
        value.replace('_', " "),
        value.replace('_', ""),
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
