//! Parsing health names over generated strings. An example list cannot
//! hold every string that is nearly a name; these tests try the strings of
//! `crate::generated_tests`. The text of a refusal is compared with
//! `Debug`'s quoting for every character, in eight ranges that run side by
//! side.

use super::super::ParseHealthError;
use super::{HealthCondition, HealthState, Named};
use crate::generated_tests::{CONDITION_NAMES, STATE_NAMES, candidates, health_names};

/// Every generated string parses to the variant it names, when it is one of
/// `names`, and is otherwise refused.
fn assert_generated_strings_parsed<T: Named>(names: &[&str], seed: u64) {
    let accepted = candidates(&health_names(), seed, 4000)
        .into_iter()
        .filter(|text| assert_parsed_or_refused::<T>(text, names))
        .count();
    assert!(accepted >= names.len(), "each real name was tried");
}

/// Checks the parse of `text`: the variant it names, when it is one of
/// `names`, or a refusal that names it and quotes it as `Debug` does.
/// Returns whether it was accepted.
fn assert_parsed_or_refused<T: Named>(text: &str, names: &[&str]) -> bool {
    match text.parse::<T>() {
        Ok(variant) => {
            assert!(names.contains(&text), "{text:?} was accepted");
            assert_eq!(variant.go_name(), text);
            true
        }
        Err(error) => {
            assert!(!names.contains(&text), "{text:?} was refused");
            assert_eq!(error, T::unknown(text.to_owned()), "{text:?}");
            assert_eq!(
                error.to_string(),
                format!("unknown health {} {text:?}", T::KIND)
            );
            false
        }
    }
}

#[test]
fn given_a_generated_string_that_is_not_a_states_name_when_parsed_then_it_is_refused_naming_it() {
    assert_generated_strings_parsed::<HealthState>(&STATE_NAMES, 7);
}

#[test]
fn given_a_generated_string_that_is_not_a_conditions_name_when_parsed_then_it_is_refused_naming_it()
{
    assert_generated_strings_parsed::<HealthCondition>(&CONDITION_NAMES, 11);
}

/// The code points, cut into eight ranges of equal width, each tested by
/// its own test so that they run side by side: one test over every scalar
/// value took longer than the test time limit on a busy machine.
const CODE_POINT_RANGES: [(u32, u32); 8] = [
    (0x00_0000, 0x02_1FFF),
    (0x02_2000, 0x04_3FFF),
    (0x04_4000, 0x06_5FFF),
    (0x06_6000, 0x08_7FFF),
    (0x08_8000, 0x0A_9FFF),
    (0x0A_A000, 0x0C_BFFF),
    (0x0C_C000, 0x0E_DFFF),
    (0x0E_E000, 0x10_FFFF),
];

/// Every Unicode scalar value in range `index`, alone and after a letter:
/// `Debug` quotes a combining mark at the start of a string differently
/// from one after another character.
fn names_in_range(index: usize) -> impl Iterator<Item = String> {
    let (first, last) = CODE_POINT_RANGES[index];
    (first..=last)
        .filter_map(char::from_u32)
        .flat_map(|character| [character.to_string(), format!("a{character}")])
}

/// Checks both refusals' text against `Debug`'s quoting for every name in
/// range `index`.
fn assert_quoted_as_debug_in_range(index: usize) {
    let mut tried = 0;
    for name in names_in_range(index) {
        let state = ParseHealthError::UnknownState(name.clone());
        assert_eq!(state.to_string(), format!("unknown health state {name:?}"));
        let condition = ParseHealthError::UnknownCondition(name.clone());
        assert_eq!(
            condition.to_string(),
            format!("unknown health condition {name:?}")
        );
        tried += 1;
    }
    assert!(tried > 0, "range {index} holds scalar values");
}

#[test]
fn given_the_code_point_ranges_then_together_they_hold_every_scalar_value_once() {
    let mut next = 0;
    for (first, last) in CODE_POINT_RANGES {
        assert_eq!(first, next, "no gap and no overlap");
        next = last + 1;
    }
    assert_eq!(next, 0x11_0000, "up to the last code point");
    let scalars: usize = (0..CODE_POINT_RANGES.len())
        .map(|index| names_in_range(index).count())
        .sum();
    assert_eq!(scalars, 2 * 1_112_064, "every scalar value, twice");
}

#[test]
fn given_any_character_of_the_first_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(0);
}

#[test]
fn given_any_character_of_the_second_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(1);
}

#[test]
fn given_any_character_of_the_third_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(2);
}

#[test]
fn given_any_character_of_the_fourth_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(3);
}

#[test]
fn given_any_character_of_the_fifth_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(4);
}

#[test]
fn given_any_character_of_the_sixth_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(5);
}

#[test]
fn given_any_character_of_the_seventh_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(6);
}

#[test]
fn given_any_character_of_the_eighth_range_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does()
 {
    assert_quoted_as_debug_in_range(7);
}
