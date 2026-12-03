//! Tests for table name validation and the derived names. The Go tests are
//! in `postgresstore/table_name_test.go` and `table_name_internal_test.go`.
//! Go's tests reach `validateTableName` through `NewWithTable` and
//! `ApplySchema`; here the one check is making a `TableName`, which both
//! `apply_schema` and the store take.

use std::str::FromStr;

use crate::notification::notification_channel;
use crate::table_name::{
    MAX_IDENTIFIER_BYTES, TableName, TableNameError, derived_identifiers, describe_byte,
    longest_derived_identifier,
};

/// Go's `longestIndexSuffix`.
const LONGEST_INDEX_SUFFIX: &str = "_owner_schema_type_seq_desc";

/// Go's `longestAcceptedTableName`.
const LONGEST_ACCEPTED_TABLE_NAME: usize = 32;

/// Makes a `TableName` from `table_name`; when it is made, checks that it
/// holds the name given.
fn check(table_name: &str) -> Result<(), TableNameError> {
    TableName::try_from(table_name).map(|held| assert_eq!(held.as_str(), table_name))
}

fn refusal(table_name: &str) -> String {
    match check(table_name) {
        Ok(()) => panic!("table name {table_name:?} was accepted"),
        Err(error) => error.to_string(),
    }
}

/// `text` as a [`TableName`], for a test that needs one; it must be a name
/// the check accepts.
pub(crate) fn table_name(text: &str) -> TableName {
    TableName::try_from(text).expect("an accepted table name")
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|&name| name.to_owned()).collect()
}

// Go: TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted
#[test]
fn an_unquoted_identifier_that_fits_is_accepted() {
    let longest_accepted = "t".repeat(LONGEST_ACCEPTED_TABLE_NAME);
    let accepted = [
        ("the default events", "events"),
        ("a leading underscore", "_events"),
        ("digits after the first character", "events_2026_v1"),
        (
            "the longest name whose index names fit 63 bytes",
            &longest_accepted,
        ),
    ];

    for (case, table_name) in accepted {
        assert_eq!(check(table_name), Ok(()), "{case}");
    }
}

/// Checks that each name is refused with a text that holds each wanted part.
fn assert_refused_with(refused: &[(&str, &str, &[&str])]) {
    for (case, table_name, wanted) in refused {
        let text = refusal(table_name);
        for want in *wanted {
            assert!(
                text.contains(want),
                "{case}: {text:?} does not hold {want:?}"
            );
        }
    }
}

// Go: TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_IsRefusedByTheConstructorAndApplySchema.
// Go's case "not UTF-8" has no Rust form: a &str is UTF-8.
#[test]
fn a_name_that_is_not_an_unquoted_identifier_is_refused() {
    let refused: [(&str, &str, &[&str]); 7] = [
        (
            "upper case",
            "Events",
            &[r#""Events""#, "'E' at position 1"],
        ),
        (
            "upper case after the first character",
            "eventS",
            &["'S' at position 6"],
        ),
        ("a hyphen", "my-events", &["'-' at position 3"]),
        ("a space", "my events", &["' ' at position 3"]),
        ("a double quote", r#"my"events"#, &[r#"'"' at position 3"#]),
        (
            "a semicolon",
            "events; drop table events",
            &["';' at position 7"],
        ),
        ("a dot", "public.events", &["'.' at position 7"]),
    ];

    assert_refused_with(&refused);
}

// Go: the same test, its cases of a leading digit, the empty name and
// characters outside ASCII.
#[test]
fn a_name_with_a_leading_digit_or_no_bytes_or_a_byte_outside_ascii_is_refused() {
    let refused: [(&str, &str, &[&str]); 5] = [
        (
            "a leading digit",
            "2events",
            &["'2' at position 1", "letter or underscore"],
        ),
        ("empty", "", &["table name is empty"]),
        (
            "non-ASCII, named by its first byte",
            "evénements",
            &["the byte 0xc3 at position 3"],
        ),
        (
            "non-ASCII first",
            "événements",
            &["the byte 0xc3 at position 1", "letter or underscore"],
        ),
        (
            "a literal U+FFFD, refused by its first byte like any non-ASCII character",
            "ev\u{fffd}ents",
            &["the byte 0xef at position 3"],
        ),
    ];

    assert_refused_with(&refused);
}

// Go: the last three cases of the same test.
#[test]
fn a_name_whose_longest_index_name_is_over_63_bytes_is_refused() {
    for (length, index_length) in [(33, 64), (63, 94), (64, 95)] {
        let table_name = "t".repeat(length);

        let text = refusal(&table_name);

        let wanted = [
            format!(r#""{table_name}" is {length} bytes"#),
            format!(r#""idx_{table_name}{LONGEST_INDEX_SUFFIX}" would be {index_length} bytes"#),
            "at most 63 bytes".to_owned(),
        ];
        for want in wanted {
            assert!(text.contains(&want), "{text:?} does not hold {want:?}");
        }
    }
}

// Go: TestDerivedIdentifiers_AreTheSchemaIndexAndConstraintNames
#[test]
fn the_derived_identifiers_are_the_schema_index_and_constraint_names() {
    assert_eq!(
        derived_identifiers("t"),
        names(&[
            "idx_t_owner",
            "idx_t_owner_namespace",
            "idx_t_namespace",
            "idx_t_aggregate",
            "idx_t_created",
            "idx_t_schema_type",
            "idx_t_owner_schema_type_seq_desc",
            "idx_t_erasure_expires",
            "t_pkey",
            "t_unique_event",
        ])
    );
}

// Go: TestLongestDerivedIdentifier_IsTheOwnerSchemaTypeSeqDescIndex
#[test]
fn the_longest_derived_identifier_is_the_owner_schema_type_seq_desc_index() {
    let longest = longest_derived_identifier("t");

    assert_eq!(longest, "idx_t_owner_schema_type_seq_desc");
    assert_eq!(longest.len() - "t".len(), 31);
    assert_eq!(MAX_IDENTIFIER_BYTES - (longest.len() - "t".len()), 32);
}

#[test]
fn the_error_texts_are_gos_word_for_word() {
    assert_eq!(
        refusal(""),
        "postgresstore: table name is empty; a table name is an unquoted identifier: a lower-case letter or underscore, then lower-case letters, digits and underscores"
    );
    assert_eq!(
        refusal("2quotes"),
        r#"postgresstore: table name "2quotes" has '2' at position 1; an unquoted identifier starts with a lower-case letter or underscore"#
    );
    assert_eq!(
        refusal("carrier-quotes"),
        r#"postgresstore: table name "carrier-quotes" has '-' at position 8; an unquoted identifier has only lower-case letters, digits and underscores"#
    );
    assert_eq!(
        refusal("carrier_quotes_received_in_2026_q4"),
        r#"postgresstore: table name "carrier_quotes_received_in_2026_q4" is 34 bytes; its index or constraint name "idx_carrier_quotes_received_in_2026_q4_owner_schema_type_seq_desc" would be 65 bytes; PostgreSQL identifiers are at most 63 bytes"#
    );
}

#[test]
fn each_refusal_is_its_own_error_value() {
    assert_eq!(check(""), Err(TableNameError::Empty));
    assert_eq!(
        check("Quotes"),
        Err(TableNameError::InvalidByte {
            table_name: "Quotes".to_owned(),
            byte: b'Q',
            position: 1
        })
    );
    assert_eq!(
        check("quotes!"),
        Err(TableNameError::InvalidByte {
            table_name: "quotes!".to_owned(),
            byte: b'!',
            position: 7
        })
    );
    let too_long = "q".repeat(33);
    assert_eq!(
        check(&too_long),
        Err(TableNameError::DerivedNameTooLong {
            longest: format!("idx_{too_long}_owner_schema_type_seq_desc"),
            table_name: too_long,
        })
    );
}

#[test]
fn the_first_byte_that_is_not_allowed_is_the_one_reported() {
    // Three bytes are not allowed; the report is of the first. A character
    // of two bytes before the reported one counts as two positions.
    assert!(refusal("quotes-A B").contains("'-' at position 7"));
    assert!(refusal("é-quotes").contains("the byte 0xc3 at position 1"));
    assert!(refusal("qé-").contains("the byte 0xc3 at position 2"));
    assert!(refusal("q_1é").contains("the byte 0xc3 at position 4"));
}

#[test]
fn a_digit_is_refused_first_and_accepted_anywhere_after() {
    for digit in '0'..='9' {
        assert!(refusal(&format!("{digit}q")).contains(&format!("'{digit}' at position 1")));
        assert_eq!(check(&format!("q{digit}")), Ok(()));
        assert_eq!(check(&format!("_{digit}{digit}")), Ok(()));
    }
}

#[test]
fn every_lower_case_letter_and_the_underscore_is_accepted_first_and_after() {
    for letter in ('a'..='z').chain(['_']) {
        assert_eq!(check(&letter.to_string()), Ok(()));
        assert_eq!(check(&format!("q{letter}")), Ok(()));
    }
}

#[test]
fn every_other_ascii_character_is_refused_first_and_after() {
    let allowed = |byte: u8| byte == b'_' || byte.is_ascii_lowercase() || byte.is_ascii_digit();

    for byte in (0..0x80_u8).filter(|&byte| !allowed(byte)) {
        let character = char::from(byte);
        assert!(check(&character.to_string()).is_err(), "{byte:#04x}");
        assert!(check(&format!("q{character}")).is_err(), "{byte:#04x}");
        assert!(check(&format!("q{character}q")).is_err(), "{byte:#04x}");
    }
}

#[test]
fn a_character_refused_in_a_name_that_is_also_too_long_is_reported_and_not_the_length() {
    let text = refusal(&format!("{}-", "t".repeat(40)));

    assert!(text.contains("'-' at position 41"), "{text}");
    assert!(!text.contains("bytes"), "{text}");
}

#[test]
fn a_name_of_32_bytes_is_the_longest_accepted_whatever_its_characters() {
    for filler in ["t", "_", "q9"] {
        let at_limit: String = filler.repeat(32).chars().take(32).collect();
        let over_limit = format!("{at_limit}_");

        assert_eq!(check(&at_limit), Ok(()));
        assert!(refusal(&over_limit).contains("is 33 bytes"));
    }
}

#[test]
fn every_name_derived_from_the_longest_accepted_name_fits_the_limit_and_one_is_at_it() {
    let table_name = "t".repeat(LONGEST_ACCEPTED_TABLE_NAME);

    let derived = derived_identifiers(&table_name);

    assert_eq!(derived.len(), 10);
    assert!(
        derived
            .iter()
            .all(|name| name.len() <= MAX_IDENTIFIER_BYTES)
    );
    assert_eq!(
        derived
            .iter()
            .filter(|name| name.len() == MAX_IDENTIFIER_BYTES)
            .count(),
        1
    );
    assert!(notification_channel(&self::table_name(&table_name)).len() <= MAX_IDENTIFIER_BYTES);
}

#[test]
fn the_limit_is_63_bytes() {
    assert_eq!(MAX_IDENTIFIER_BYTES, 63);
}

#[test]
fn the_notification_channel_is_the_table_name() {
    // Go: Store.notificationChannel returns the table name.
    assert_eq!(notification_channel(&table_name("events")), "events");
    assert_eq!(
        notification_channel(&table_name("carrier_quotes")),
        "carrier_quotes"
    );
}

#[test]
fn an_ascii_byte_is_described_as_its_character_and_any_other_as_its_hex_value() {
    assert_eq!(describe_byte(b'E'), "'E'");
    assert_eq!(describe_byte(b'\''), r"'\''");
    assert_eq!(describe_byte(b'\n'), r"'\n'");
    assert_eq!(describe_byte(0x7f), r"'\x7f'");
    assert_eq!(describe_byte(0x80), "the byte 0x80");
    assert_eq!(describe_byte(0xc3), "the byte 0xc3");
    assert_eq!(describe_byte(0xff), "the byte 0xff");
}

#[test]
fn a_table_name_is_made_from_a_str_a_string_or_by_parsing_and_each_way_checks_it() {
    let from_str = TableName::try_from("carrier_quotes");
    let from_string = TableName::try_from("carrier_quotes".to_owned());
    let parsed = TableName::from_str("carrier_quotes");
    let parsed_by_method: Result<TableName, _> = "carrier_quotes".parse();

    assert_eq!(from_str, Ok(table_name("carrier_quotes")));
    assert_eq!(from_string, Ok(table_name("carrier_quotes")));
    assert_eq!(parsed, Ok(table_name("carrier_quotes")));
    assert_eq!(parsed_by_method, Ok(table_name("carrier_quotes")));
}

#[test]
fn a_refused_table_name_is_refused_the_same_way_whichever_way_it_is_made() {
    for refused in ["Quotes", "", "carrier-quotes", &"q".repeat(33)] {
        let expected = TableName::try_from(refused).expect_err("refused");
        assert_eq!(
            TableName::try_from(refused.to_owned()),
            Err(expected.clone())
        );
        assert_eq!(TableName::from_str(refused), Err(expected.clone()));
        assert_eq!(refused.parse::<TableName>(), Err(expected));
    }
}

#[test]
fn a_table_name_is_written_read_and_compared_as_the_name_it_holds() {
    let quotes = table_name("carrier_quotes");
    let other = table_name("carrier_quotes_2026");

    let as_ref: &str = quotes.as_ref();
    assert_eq!(quotes.as_str(), "carrier_quotes");
    assert_eq!(as_ref, "carrier_quotes");
    assert_eq!(quotes.to_string(), "carrier_quotes");
    assert_eq!(format!("{quotes:>16}|"), "  carrier_quotes|");
    assert_eq!(quotes.clone(), quotes);
    assert_ne!(quotes, other);
    assert!(quotes < other);
}
