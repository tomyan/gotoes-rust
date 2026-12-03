//! Every function of this slice against Go, for each table name of
//! `golden/postgres_names.json`. The file records what Go's
//! `validateTableName`, `%q`, `derivedIdentifiers`,
//! `longestDerivedIdentifier`, `notificationChannel` and `createTableSQL`
//! return for 417 names, and what `describeByte` writes for each byte value.
//! `golden/gen/postgres_names_gen_test.go.txt` writes it and says how to run
//! it; `scripts/gen-golden` does not.

use serde::Deserialize;

use crate::TableName;
use crate::go_quote::quote;
use crate::notification::notification_channel;
use crate::schema::create_table_sql;
use crate::table_name::{
    MAX_IDENTIFIER_BYTES, derived_identifiers, describe_byte, longest_derived_identifier,
};

const GOLDEN: &str = include_str!("../../../../golden/postgres_names.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    max_identifier_bytes: usize,
    byte_descriptions: Vec<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    table_name: String,
    /// Go's error text, or `None` where Go accepts the name.
    error: Option<String>,
    quoted: String,
    derived: Vec<String>,
    longest: String,
    channel: String,
    /// `None` for the names of the generator's byte sweep.
    sql: Option<String>,
}

fn table() -> Table {
    serde_json::from_str(GOLDEN).expect("golden/postgres_names.json is the generator's JSON")
}

#[test]
fn the_table_has_the_cases_the_generator_wrote() {
    let table = table();
    let accepted = table.cases.iter().filter(|case| case.error.is_none());
    let with_sql = table.cases.iter().filter(|case| case.sql.is_some());

    assert_eq!(table.cases.len(), 417);
    assert_eq!(accepted.count(), 87);
    assert_eq!(with_sql.count(), 163);
    assert_eq!(table.byte_descriptions.len(), 256);
}

#[test]
fn the_identifier_limit_is_gos() {
    assert_eq!(MAX_IDENTIFIER_BYTES, table().max_identifier_bytes);
}

#[test]
fn validation_accepts_what_go_accepts_and_refuses_with_gos_text() {
    for case in table().cases {
        let result = TableName::try_from(case.table_name.as_str());

        let held = result.as_ref().map(TableName::as_str).ok();
        let refusal = result.as_ref().err().map(ToString::to_string);
        assert_eq!(refusal, case.error, "table name {:?}", case.table_name);
        if case.error.is_none() {
            assert_eq!(held, Some(case.table_name.as_str()));
        }
    }
}

/// Each case's table name as a [`TableName`], with the case, for the names
/// Go accepts; each name Go refuses is checked to be refused by
/// `TableName` too, so that no function that takes a `TableName` can be
/// given it. Go's functions write a refused name as given.
fn accepted_cases() -> Vec<(TableName, Case)> {
    let mut accepted = Vec::new();
    for case in table().cases {
        match TableName::try_from(case.table_name.as_str()) {
            Ok(table_name) => accepted.push((table_name, case)),
            Err(error) => assert!(case.error.is_some(), "{error}"),
        }
    }
    assert_eq!(accepted.len(), 87);
    accepted
}

#[test]
fn derived_identifiers_are_gos_in_gos_order() {
    for case in table().cases {
        assert_eq!(
            derived_identifiers(&case.table_name),
            case.derived,
            "table name {:?}",
            case.table_name
        );
        assert_eq!(
            longest_derived_identifier(&case.table_name),
            case.longest,
            "table name {:?}",
            case.table_name
        );
    }
}

#[test]
fn the_notification_channel_is_gos() {
    for (table_name, case) in accepted_cases() {
        assert_eq!(notification_channel(&table_name), case.channel);
    }
}

#[test]
fn the_schema_text_is_gos_byte_for_byte() {
    let mut compared = 0;
    for (table_name, case) in accepted_cases() {
        let Some(sql) = case.sql else { continue };
        compared += 1;

        assert_eq!(
            create_table_sql(&table_name),
            sql,
            "table name {:?}",
            case.table_name
        );
    }
    assert!(compared > 0);
}

#[test]
fn a_quoted_name_is_what_gos_percent_q_writes() {
    for case in table().cases {
        assert_eq!(
            quote(&case.table_name),
            case.quoted,
            "table name {:?}",
            case.table_name
        );
    }
}

#[test]
fn every_byte_value_is_described_as_go_describes_it() {
    let table = table();

    for byte in u8::MIN..=u8::MAX {
        assert_eq!(
            describe_byte(byte),
            table.byte_descriptions[usize::from(byte)],
            "byte {byte:#04x}"
        );
    }
}
