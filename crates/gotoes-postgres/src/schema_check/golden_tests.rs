//! The schema check against Go, case by case.
//! `golden/postgres_schema_check.json` records, from Go's `postgresstore` at
//! the commit in `golden/SOURCE`: the text of the four catalogue queries as
//! `checkSchema` sends them; the definition of `schema.go` for several table
//! names; what `checkSchema` returns for each of about a thousand catalogue
//! contents; and what `%q` writes. The header of
//! `golden/gen/postgres_schema_check_gen_test.go.txt` says how it is written.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::go_quote::go_quote;
use super::go_quote_table::NOT_PRINTABLE;
use super::queries::{
    COLUMNS_QUERY, CONSTRAINTS_QUERY, ColumnRow, ConstraintRow, INDEXES_QUERY, IndexRow,
    TABLE_EXISTS_QUERY,
};
use super::{ExpectedDefinition, ExpectedSchema, SchemaCheckError, TableCatalogue, check_schema};

const GOLDEN: &str = include_str!("../../../../golden/postgres_schema_check.json");

/// Name, type, not null, identity, default: the order of the columns query.
type Column = (String, String, bool, String, String);
/// Name, definition, unique, valid: the order of the indexes query.
type Index = (String, String, bool, bool);
/// Name, definition.
type Named = (String, String);

#[derive(Deserialize)]
struct Golden {
    queries: BTreeMap<String, String>,
    expected: Vec<Expected>,
    quotes: Vec<Quote>,
    not_printable: Vec<u32>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Expected {
    table: String,
    columns: Vec<Column>,
    indexes: Vec<Named>,
    constraints: Vec<Named>,
    retired_columns: Vec<String>,
}

#[derive(Deserialize)]
struct Quote {
    text: String,
    quoted: String,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    table: String,
    exists: bool,
    columns: Vec<Column>,
    indexes: Vec<Index>,
    constraints: Vec<Named>,
    /// The text of Go's error, or empty where Go returned none.
    error: String,
}

fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("golden/postgres_schema_check.json is the generator's JSON")
}

impl Case {
    fn catalogue(&self) -> TableCatalogue {
        TableCatalogue::from_rows(
            self.columns.iter().cloned().map(
                |(name, data_type, not_null, identity, default_sql)| ColumnRow {
                    name,
                    data_type,
                    not_null,
                    identity,
                    default_sql,
                },
            ),
            self.indexes
                .iter()
                .cloned()
                .map(|(name, definition, unique, valid)| IndexRow {
                    name,
                    definition,
                    unique,
                    valid,
                }),
            self.constraints
                .iter()
                .cloned()
                .map(|(name, definition)| ConstraintRow { name, definition }),
        )
    }

    /// What Rust returns for the case, as Go's generator records a result.
    fn rust_error(&self) -> String {
        let catalogue = self.catalogue();
        match check_schema(&self.table, self.exists.then_some(&catalogue)) {
            Ok(()) => String::new(),
            Err(error) => error.to_string(),
        }
    }
}

#[test]
fn the_query_texts_are_the_ones_go_sends() {
    let expected = BTreeMap::from([
        ("columns".to_owned(), COLUMNS_QUERY.to_owned()),
        ("constraints".to_owned(), CONSTRAINTS_QUERY.to_owned()),
        ("indexes".to_owned(), INDEXES_QUERY.to_owned()),
        ("table_exists".to_owned(), TABLE_EXISTS_QUERY.to_owned()),
    ]);
    assert_eq!(golden().queries, expected);
}

fn columns_of(schema: &ExpectedSchema) -> Vec<Column> {
    let text = str::to_owned;
    schema
        .columns
        .iter()
        .map(|c| {
            (
                text(c.name),
                text(c.data_type),
                c.not_null,
                text(c.identity),
                text(c.default_sql),
            )
        })
        .collect()
}

fn names_of(definitions: &[ExpectedDefinition]) -> Vec<Named> {
    definitions
        .iter()
        .map(|d| (d.name.clone(), d.definition.to_owned()))
        .collect()
}

#[test]
fn the_expected_schema_is_go_s_definition_for_every_table_name() {
    let golden = golden();
    assert_eq!(
        golden.expected.len(),
        8,
        "the generator writes eight table names"
    );
    for want in golden.expected {
        let got = ExpectedSchema::for_table(&want.table);
        assert_eq!(
            columns_of(&got),
            want.columns,
            "columns for table {:?}",
            want.table
        );
        assert_eq!(
            names_of(&got.indexes),
            want.indexes,
            "indexes for table {:?}",
            want.table
        );
        assert_eq!(
            names_of(&got.constraints),
            want.constraints,
            "constraints for table {:?}",
            want.table
        );
        assert_eq!(
            got.retired_columns, want.retired_columns,
            "retired columns for table {:?}",
            want.table
        );
    }
}

#[test]
fn every_catalogue_gets_go_s_result_or_go_s_error_text() {
    let cases = golden().cases;
    assert_eq!(cases.len(), 1022, "the generator writes 1022 cases");
    let agreeing = cases.iter().filter(|case| case.error.is_empty()).count();
    assert_eq!(agreeing, 34, "cases Go accepts");
    for (number, case) in cases.iter().enumerate() {
        assert_eq!(
            case.rust_error(),
            case.error,
            "case {number}: {} on table {:?}",
            case.name,
            case.table
        );
    }
}

#[test]
fn the_differences_are_the_sentences_of_go_s_error_in_its_order() {
    for (number, case) in golden()
        .cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.exists)
    {
        let differences = case.catalogue().differences_from(&case.table);
        let prefix = format!(
            "postgresstore: table {} does not match the schema ApplySchema produces (run ApplySchema): ",
            case.table
        );
        let want = if case.error.is_empty() {
            String::new()
        } else {
            format!("{prefix}{}", differences.join("; "))
        };
        assert_eq!(want, case.error, "case {number}: {}", case.name);
        let result = check_schema(&case.table, Some(&case.catalogue()));
        let want = if differences.is_empty() {
            Ok(())
        } else {
            Err(SchemaCheckError::Differs {
                table_name: case.table.clone(),
                differences,
            })
        };
        assert_eq!(result, want, "case {number}: {}", case.name);
    }
}

#[test]
fn a_string_is_quoted_as_go_s_percent_q_quotes_it() {
    let quotes = golden().quotes;
    assert_eq!(
        quotes.len(),
        287,
        "every code point below U+0100 and the generator's 31 texts"
    );
    for quote in quotes {
        assert_eq!(go_quote(&quote.text), quote.quoted, "text {:?}", quote.text);
    }
}

#[test]
fn the_table_of_code_points_go_escapes_is_the_one_go_reports() {
    assert_eq!(NOT_PRINTABLE.as_slice(), golden().not_printable.as_slice());
}

/// What Go's `%q` writes for one character from U+0080 up, given whether
/// `strconv.IsPrint` reports it printable.
fn quoted_from_table(character: char, printable: bool) -> String {
    let code = u32::from(character);
    match (printable, code < 0x1_0000) {
        (true, _) => format!("\"{character}\""),
        (false, true) => format!("\"\\u{code:04x}\""),
        (false, false) => format!("\"\\U{code:08x}\""),
    }
}

#[test]
fn every_boundary_of_the_table_is_quoted_as_the_table_says() {
    let ranges = golden().not_printable;
    let escaped = |code: u32| {
        ranges
            .chunks_exact(2)
            .any(|range| range[0] <= code && code <= range[1])
    };
    let mut checked = 0;
    for (number, range) in ranges.chunks_exact(2).enumerate() {
        let (start, end) = (range[0], range[1]);
        // After the last range, which ends at U+10FFFF, there is no character.
        let next_start = ranges.get(number * 2 + 2).copied().unwrap_or(0x11_0001);
        assert!(
            start <= end && end + 1 < next_start,
            "range {number} is in order and apart from the next"
        );
        let last_before_next = next_start - 1;
        let codes = [
            start - 1,
            start,
            start.midpoint(end),
            end,
            end + 1,
            (end + 1).midpoint(last_before_next),
            last_before_next,
        ];
        for character in codes
            .into_iter()
            .filter(|&code| code >= 0x80)
            .filter_map(char::from_u32)
        {
            let want = quoted_from_table(character, !escaped(u32::from(character)));
            assert_eq!(
                go_quote(&character.to_string()),
                want,
                "U+{:04X}",
                u32::from(character)
            );
            checked += 1;
        }
    }
    assert!(checked > 4000, "checked {checked} code points");
}
