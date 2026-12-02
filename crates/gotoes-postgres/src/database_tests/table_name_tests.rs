//! The `apply_schema` half of Go's `TestTableName_*` (`table_name_test.go`):
//! a name `validate_table_name` refuses is refused by `apply_schema` with
//! the same error, before the database is touched. The constructor half
//! comes with the store (`MAPPING.md`, Area E).

use std::error::Error;

use super::closed_client;
use crate::apply_schema;
use crate::table_name::validate_table_name;

// Go: TestTableName_GivenANameThatIsNotAnUnquotedIdentifier_IsRefusedByTheConstructorAndApplySchema,
// the ApplySchema half. Go's client cannot connect, so a call that touched
// the database would fail another way; here the client's connection is
// closed. Go's case "not UTF-8" has no Rust form: a &str is UTF-8
// (MAPPING.md, Area E, "a table name that is not UTF-8").
#[tokio::test]
async fn given_a_name_that_is_not_an_unquoted_identifier_then_apply_schema_refuses_it_with_the_validation_error()
 {
    let mut client = closed_client().await;
    for (name, table_name, want) in refused_names() {
        // When
        let error = apply_schema(&mut client, &table_name)
            .await
            .expect_err(name);

        // Then
        let refused = validate_table_name(&table_name).expect_err(name);
        assert_eq!(error.to_string(), refused.to_string(), "{name}");
        assert!(error.to_string().contains(want), "{name}: {error}");
        assert!(error.source().is_none(), "{name}: {error:?}");
    }
}

// No Go test: the control for the test above. A valid name on the same
// closed client reaches the database and fails there, so the refusals
// above were made before the database was touched.
#[tokio::test]
async fn given_a_valid_name_and_a_closed_connection_then_apply_schema_fails_creating_the_table() {
    // Given
    let mut client = closed_client().await;

    // When
    let error = apply_schema(&mut client, "quote_events")
        .await
        .expect_err("the connection is closed");

    // Then
    assert_eq!(
        error.to_string(),
        "create table quote_events: connection closed"
    );
    let source = error.source().expect("the driver's error");
    let driver = source
        .downcast_ref::<tokio_postgres::Error>()
        .expect("a tokio-postgres error");
    assert!(driver.is_closed());
}

/// Go's cases with a name of their own, each with one of the substrings Go
/// asserts of its error.
const REFUSED_NAMES: [(&str, &str, &str); 12] = [
    ("upper case", "Events", "'E' at position 1"),
    (
        "upper case after the first character",
        "eventS",
        "'S' at position 6",
    ),
    ("a hyphen", "my-events", "'-' at position 3"),
    ("a space", "my events", "' ' at position 3"),
    ("a double quote", "my\"events", "'\"' at position 3"),
    (
        "a semicolon",
        "events; drop table events",
        "';' at position 7",
    ),
    ("a dot", "public.events", "'.' at position 7"),
    ("a leading digit", "2events", "letter or underscore"),
    ("empty", "", "table name is empty"),
    (
        "non-ASCII, named by its first byte",
        "evénements",
        "the byte 0xc3 at position 3",
    ),
    (
        "non-ASCII first",
        "événements",
        "the byte 0xc3 at position 1",
    ),
    (
        "a literal U+FFFD",
        "ev\u{FFFD}ents",
        "the byte 0xef at position 3",
    ),
];

/// Go's cases: [`REFUSED_NAMES`] and the three lengths.
fn refused_names() -> Vec<(&'static str, String, &'static str)> {
    let mut names: Vec<_> = REFUSED_NAMES
        .into_iter()
        .map(|(name, table_name, want)| (name, table_name.to_owned(), want))
        .collect();
    names.push((
        "one byte over the index-name boundary",
        "t".repeat(33),
        "would be 64 bytes",
    ));
    names.push(("63 bytes", "t".repeat(63), "would be 94 bytes"));
    names.push(("64 bytes", "t".repeat(64), "would be 95 bytes"));
    names
}
