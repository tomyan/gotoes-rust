//! The schema check against Go, case by case.
//! `golden/postgres_schema_check.json` records, from Go's `postgresstore` at
//! the commit in `golden/SOURCE`: the text of the four catalogue queries as
//! `checkSchema` sends them; the definition of `schema.go` for several table
//! names; what `checkSchema` returns for each of 4910 catalogue
//! contents; and what `%q` writes. The header of
//! `golden/gen/postgres_schema_check_gen_test.go.txt` says how it is written.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::queries::{
    COLUMNS_QUERY, CONSTRAINTS_QUERY, ColumnRow, ConstraintRow, INDEXES_QUERY, IndexRow,
    TABLE_EXISTS_QUERY,
};
use super::{SchemaCheckError, TableCatalogue, check_schema};
use crate::TableName;
use crate::go_quote::quote;
use crate::go_quote_table::NOT_PRINTABLE;
use crate::schema::{
    EVENT_COLUMNS, EVENT_CONSTRAINTS, EVENT_INDEXES, RETIRED_COLUMNS, constraint_name, index_name,
};
use crate::table_name::tests::table_name;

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

#[derive(Clone, Deserialize)]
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

    /// The case to check, with the table name it is checked for. The
    /// generator gives six table names that Go's store refuses when it is
    /// built (the empty name, `Quotes`, ` quotes `, `delivery.events` and
    /// two whose derived names are too long), to record what Go's
    /// `checkSchema` writes for them; a `TableName` cannot hold them. Such
    /// a case is checked for [`IN_PLACE`] in their place, with the name put
    /// where Go's text and the catalogue's names hold it, so its catalogue
    /// is still compared. The second value says whether the name was put
    /// in place.
    fn checked(&self) -> (TableName, Self, bool) {
        if let Ok(table) = TableName::try_from(self.table.as_str()) {
            return (table, self.clone(), false);
        }
        let from = &self.table;
        let in_place = |text: &String| {
            text.replace(&format!("idx_{from}_"), &format!("idx_{IN_PLACE}_"))
                .replace(&format!("{from}_pkey"), &format!("{IN_PLACE}_pkey"))
                .replace(
                    &format!("{from}_unique_event"),
                    &format!("{IN_PLACE}_unique_event"),
                )
                .replace(&format!("table {from} "), &format!("table {IN_PLACE} "))
        };
        let case = Self {
            name: self.name.clone(),
            table: IN_PLACE.to_owned(),
            exists: self.exists,
            columns: self.columns.clone(),
            indexes: self
                .indexes
                .iter()
                .map(|(name, definition, unique, valid)| {
                    (in_place(name), definition.clone(), *unique, *valid)
                })
                .collect(),
            constraints: self
                .constraints
                .iter()
                .map(|(name, definition)| (in_place(name), definition.clone()))
                .collect(),
            error: in_place(&self.error),
        };
        (table_name(IN_PLACE), case, true)
    }

    /// What Rust returns for the case, as Go's generator records a result.
    fn rust_error(&self, table: &TableName) -> String {
        let catalogue = self.catalogue();
        match check_schema(table, self.exists.then_some(&catalogue)) {
            Ok(()) => String::new(),
            Err(error) => error.to_string(),
        }
    }
}

/// The table name checked in place of a name the check refuses.
const IN_PLACE: &str = "quotes_in_place";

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

fn columns() -> Vec<Column> {
    let text = str::to_owned;
    EVENT_COLUMNS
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

fn indexes(table_name: &str) -> Vec<Named> {
    EVENT_INDEXES
        .iter()
        .map(|i| (index_name(table_name, i.suffix), i.definition.to_owned()))
        .collect()
}

fn constraints(table_name: &str) -> Vec<Named> {
    EVENT_CONSTRAINTS
        .iter()
        .map(|c| {
            (
                constraint_name(table_name, c.suffix),
                c.definition.to_owned(),
            )
        })
        .collect()
}

#[test]
fn the_expected_schema_is_go_s_definition_for_every_table_name() {
    let golden = golden();
    assert_eq!(
        golden.expected.len(),
        11,
        "the generator writes eleven table names"
    );
    for want in golden.expected {
        assert_eq!(
            columns(),
            want.columns,
            "columns for table {:?}",
            want.table
        );
        assert_eq!(
            indexes(&want.table),
            want.indexes,
            "indexes for table {:?}",
            want.table
        );
        assert_eq!(
            constraints(&want.table),
            want.constraints,
            "constraints for table {:?}",
            want.table
        );
        assert_eq!(
            RETIRED_COLUMNS.as_slice(),
            want.retired_columns,
            "retired columns for table {:?}",
            want.table
        );
    }
}

#[test]
fn every_catalogue_gets_go_s_result_or_go_s_error_text() {
    let cases = golden().cases;
    assert_eq!(cases.len(), 4910, "the generator writes 4910 cases");
    let agreeing = cases.iter().filter(|case| case.error.is_empty()).count();
    assert_eq!(agreeing, 94, "cases Go accepts");
    let mut in_place = 0;
    for (number, original) in cases.iter().enumerate() {
        let (table, case, substituted) = original.checked();
        in_place += usize::from(substituted);
        assert_eq!(
            case.rust_error(&table),
            case.error,
            "case {number}: {} on table {:?}",
            case.name,
            original.table
        );
    }
    assert_eq!(in_place, 1792, "the cases of the six refused names");
}

#[test]
fn the_differences_are_the_sentences_of_go_s_error_in_its_order() {
    for (number, case) in golden()
        .cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.exists)
    {
        let (table, case, _) = case.checked();
        let differences = case.catalogue().differences_from(&table);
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
        let result = check_schema(&table, Some(&case.catalogue()));
        let want = if differences.is_empty() {
            Ok(())
        } else {
            Err(SchemaCheckError::Differs {
                table_name: table.clone(),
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
    for case in quotes {
        assert_eq!(quote(&case.text), case.quoted, "text {:?}", case.text);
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
                quote(&character.to_string()),
                want,
                "U+{:04X}",
                u32::from(character)
            );
            checked += 1;
        }
    }
    assert!(checked > 4000, "checked {checked} code points");
}
