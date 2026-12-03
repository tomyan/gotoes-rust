//! Tests for the append statement's text. `golden/postgres_append.json`
//! holds, for a table of batch shapes, the text and the parameter order Go's
//! `buildAppendStatement` writes; `golden/gen/postgres_append_gen_test.go.txt`
//! generates it and says how to run it.

use serde::Deserialize;

use super::{AppendColumn, AppendParameter, AppendStatementText, append_statement_text};
use crate::TableName;
use crate::table_name::tests::table_name;

const GOLDEN: &str = include_str!("../../../../golden/postgres_append.json");

#[derive(Deserialize)]
struct GoldenCase {
    name: String,
    table: String,
    sequence_name: String,
    references: Vec<Vec<usize>>,
    erasure_expiry: bool,
    sql: String,
    parameters: Vec<String>,
    null_parameters: Vec<usize>,
}

fn golden_cases() -> Vec<GoldenCase> {
    serde_json::from_str(GOLDEN).expect("golden/postgres_append.json is a list of cases")
}

/// The golden cases, each with the [`TableName`] it is built for. Go's
/// builder writes any name it is given, and the generator gives it two that
/// Go's store refuses when it is built (`Quote_Events` and one with spaces
/// and braces); the check refuses them here, so no `TableName` holds them.
/// Those cases are built for `quote_events_in_place` in their place, with
/// that name put in Go's text where Go writes the table name, so their
/// sequence names, which are not plain identifiers, are still compared.
fn accepted_cases() -> Vec<(TableName, GoldenCase)> {
    let mut checked = Vec::new();
    let mut refused = Vec::new();
    for mut case in golden_cases() {
        if let Ok(table) = TableName::try_from(case.table.as_str()) {
            checked.push((table, case));
            continue;
        }
        case.sql = with_table_in_place(&case.sql, &case.table);
        refused.push(case.table.clone());
        checked.push((table_name("quote_events_in_place"), case));
    }
    refused.sort();
    refused.dedup();
    assert_eq!(refused, [" quote's {data} {values} ", "Quote_Events"]);
    assert_eq!(checked.len(), 58);
    checked
}

/// Go's text with `quote_events_in_place` where Go writes the table name
/// `table`: after `JOIN` and after `INSERT INTO`, once each.
fn with_table_in_place(sql: &str, table: &str) -> String {
    let mut text = sql.to_owned();
    for (before, after) in [("JOIN ", " e ON"), ("INSERT INTO ", " (seq,")] {
        let from = format!("{before}{table}{after}");
        assert_eq!(text.matches(&from).count(), 1, "{from:?} in {sql}");
        text = text.replace(&from, &format!("{before}quote_events_in_place{after}"));
    }
    text
}

fn column_name(column: AppendColumn) -> &'static str {
    match column {
        AppendColumn::Id => "id",
        AppendColumn::Owner => "owner",
        AppendColumn::SchemaType => "schema_type",
        AppendColumn::AggregateType => "aggregate_type",
        AppendColumn::AggregateId => "aggregate_id",
        AppendColumn::Namespace => "namespace",
        AppendColumn::Data => "data",
        AppendColumn::ErasureExpiresAt => "erasure_expires_at",
        AppendColumn::OriginActor => "origin_actor",
        AppendColumn::OriginAgent => "origin_agent",
    }
}

/// A parameter as the Go generator names it.
fn label(parameter: AppendParameter) -> String {
    match parameter {
        AppendParameter::Created => "created".to_owned(),
        AppendParameter::Column { column, event } => format!("{}:{event}", column_name(column)),
        AppendParameter::Marker { event, marker } => format!("marker:{event}:{marker}"),
    }
}

fn labels(statement: &AppendStatementText) -> Vec<String> {
    statement.parameters.iter().copied().map(label).collect()
}

/// The 1-based numbers of the parameters that carry an erasure expiry.
fn erasure_parameter_numbers(statement: &AppendStatementText) -> Vec<usize> {
    let is_erasure = |parameter: &AppendParameter| {
        matches!(
            parameter,
            AppendParameter::Column {
                column: AppendColumn::ErasureExpiresAt,
                ..
            }
        )
    };
    (1..=statement.parameters.len())
        .filter(|number| is_erasure(&statement.parameters[number - 1]))
        .collect()
}

fn shape(events: usize, references: &[(usize, &[usize])]) -> Vec<Vec<usize>> {
    let mut shape = vec![Vec::new(); events];
    for (event, positions) in references {
        shape[*event] = positions.to_vec();
    }
    shape
}

fn text(references: &[Vec<usize>]) -> AppendStatementText {
    append_statement_text(&table_name("events"), "public.events_seq_seq", references)
}

// Go: the table is generated from buildAppendStatement itself
// (postgresstore/append_statement_sql.go) by
// golden/gen/postgres_append_gen_test.go.txt.
#[test]
fn given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte() {
    assert_eq!(
        golden_cases().len(),
        58,
        "the number of cases the generator writes"
    );
    let cases = accepted_cases();
    for (table, case) in cases {
        let statement = append_statement_text(&table, &case.sequence_name, &case.references);
        assert_eq!(statement.sql, case.sql, "{}", case.name);
    }
}

#[test]
fn given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order() {
    for (table, case) in accepted_cases() {
        let statement = append_statement_text(&table, &case.sequence_name, &case.references);
        assert_eq!(labels(&statement), case.parameters, "{}", case.name);
    }
}

// The arguments Go passes as nil are those of an absent erasure expiry, and
// the text and the parameter order do not change with them.
#[test]
fn given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters()
 {
    let mut without_expiry = 0;
    for (table, case) in accepted_cases() {
        let statement = append_statement_text(&table, &case.sequence_name, &case.references);
        if case.erasure_expiry {
            assert_eq!(case.null_parameters, Vec::<usize>::new(), "{}", case.name);
        } else {
            without_expiry += 1;
            assert_eq!(
                erasure_parameter_numbers(&statement),
                case.null_parameters,
                "{}",
                case.name
            );
        }
    }
    assert_eq!(
        without_expiry, 4,
        "the cases the generator writes without an erasure expiry"
    );
}

// Go: postgresstore/append_statement_sql_test.go,
// TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments.
// The Rust function is not given the markers' values, so the text cannot
// hold them; what remains is that the marker is a parameter of replace().
#[test]
fn given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace() {
    let statement = text(&shape(2, &[(1, &[0])]));

    assert!(
        statement.sql.contains("replace(i.data, $22::text, "),
        "{}",
        statement.sql
    );
    assert_eq!(statement.parameters.len(), 22);
    assert_eq!(
        statement.parameters[21],
        AppendParameter::Marker {
            event: 1,
            marker: 0
        }
    );
}

/// The input row Go writes for the event at `event` when its first
/// parameter is `$first`.
fn expected_row(event: usize, first: usize) -> String {
    let n = |offset: usize| first + offset;
    format!(
        "({event}, ${}, ${}, $1::timestamptz, ${}, ${}, ${}, ${}, ${}::text, ${}::timestamptz, ${}, ${})",
        n(0),
        n(1),
        n(2),
        n(3),
        n(4),
        n(5),
        n(6),
        n(7),
        n(8),
        n(9)
    )
}

/// The parameters of a batch of `events` events with no references, as the
/// Go generator names them.
fn expected_labels(events: usize) -> Vec<String> {
    const COLUMNS: [&str; 10] = [
        "id",
        "owner",
        "schema_type",
        "aggregate_type",
        "aggregate_id",
        "namespace",
        "data",
        "erasure_expires_at",
        "origin_actor",
        "origin_agent",
    ];
    let columns = (0..events).flat_map(|event| COLUMNS.map(|column| format!("{column}:{event}")));
    std::iter::once("created".to_owned())
        .chain(columns)
        .collect()
}

#[test]
fn given_batches_of_1_to_100_events_when_built_then_each_row_takes_the_next_ten_parameters() {
    for events in 1..=100 {
        let statement = text(&shape(events, &[]));
        let rows: Vec<String> = (0..events)
            .map(|event| expected_row(event, 2 + 10 * event))
            .collect();

        let values = format!("\t\t\tVALUES {}\n\t\t),", rows.join(",\n"));
        assert!(
            statement.sql.contains(&values),
            "{events} events: {}",
            statement.sql
        );
        assert_eq!(
            statement.parameters.len(),
            1 + 10 * events,
            "{events} events"
        );
        assert_eq!(
            labels(&statement),
            expected_labels(events),
            "{events} events"
        );
        assert!(!statement.sql.contains("CASE"), "{events} events");
        assert!(
            statement.sql.contains("\t\t\t\ti.data::jsonb,\n"),
            "{events} events"
        );
    }
}

#[test]
fn given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers()
{
    let statement = text(&shape(3, &[(0, &[0, 0]), (1, &[0])]));

    let rows = [expected_row(0, 2), expected_row(1, 14), expected_row(2, 25)].join(",\n");
    assert!(statement.sql.contains(&rows), "{}", statement.sql);
    assert_eq!(
        labels(&statement)[11..15],
        ["marker:0:0", "marker:0:1", "id:1", "owner:1"]
    );
    assert_eq!(labels(&statement)[23..25], ["marker:1:0", "id:2"]);
}

#[test]
fn given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence()
 {
    let statement = text(&shape(4, &[(3, &[2, 0, 1])]));

    let patch = "CASE i.idx WHEN 3 THEN replace(replace(replace(i.data, \
                 $42::text, (SELECT seq FROM assigned WHERE idx = 2)::text), \
                 $43::text, (SELECT seq FROM assigned WHERE idx = 0)::text), \
                 $44::text, (SELECT seq FROM assigned WHERE idx = 1)::text)::jsonb \
                 ELSE i.data::jsonb END,\n";
    assert!(statement.sql.contains(patch), "{}", statement.sql);
}

#[test]
fn given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch() {
    let statement = text(&shape(3, &[(1, &[0]), (2, &[1])]));

    let patch = "CASE i.idx \
                 WHEN 1 THEN replace(i.data, $22::text, (SELECT seq FROM assigned WHERE idx = 0)::text)::jsonb \
                 WHEN 2 THEN replace(i.data, $33::text, (SELECT seq FROM assigned WHERE idx = 1)::text)::jsonb \
                 ELSE i.data::jsonb END,\n";
    assert!(statement.sql.contains(patch), "{}", statement.sql);
}

#[test]
fn given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it() {
    let statement = append_statement_text(
        &table_name("quote_events"),
        "delivery.quotes_seq",
        &shape(2, &[(1, &[0])]),
    );

    assert_eq!(statement.sql.matches("quote_events").count(), 2);
    assert!(
        statement
            .sql
            .contains("FROM input i JOIN quote_events e ON e.owner = i.owner")
    );
    assert!(
        statement
            .sql
            .contains("INSERT INTO quote_events (seq, id, owner,")
    );
    assert_eq!(statement.sql.matches("delivery.quotes_seq").count(), 1);
    assert!(
        statement
            .sql
            .contains("SELECT nextval('delivery.quotes_seq') AS seq FROM input")
    );
    assert!(!statement.sql.contains(" events"), "{}", statement.sql);
}

#[test]
fn given_any_shape_when_built_then_every_parameter_number_is_in_the_text_and_none_above_them() {
    let shapes = [
        (shape(1, &[]), 11),
        (shape(3, &[(2, &[0, 1])]), 33),
        (shape(12, &[(5, &[4]), (11, &[0, 10])]), 124),
    ];
    for (references, expected_count) in shapes {
        let statement = text(&references);
        let count = statement.parameters.len();
        assert_eq!(count, expected_count);
        let has = |number: usize| {
            let token = format!("${number}");
            statement.sql.match_indices(&token).any(|(at, found)| {
                !statement.sql[at + found.len()..].starts_with(|next: char| next.is_ascii_digit())
            })
        };

        assert!((1..=count).all(has), "{}", statement.sql);
        assert!(!has(count + 1) && !has(0), "{}", statement.sql);
    }
}

// Go refuses a reference to the event's own position or a later one before
// it builds the statement (internal/store/prepare_batch_event.go); its
// builder, like this one, writes whatever position it is given.
#[test]
fn given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given() {
    let statement = text(&shape(2, &[(0, &[1, 0, 7])]));

    let patch = "CASE i.idx WHEN 0 THEN replace(replace(replace(i.data, \
                 $12::text, (SELECT seq FROM assigned WHERE idx = 1)::text), \
                 $13::text, (SELECT seq FROM assigned WHERE idx = 0)::text), \
                 $14::text, (SELECT seq FROM assigned WHERE idx = 7)::text)::jsonb \
                 ELSE i.data::jsonb END,\n";
    assert!(statement.sql.contains(patch), "{}", statement.sql);
    assert_eq!(
        labels(&statement)[11..15],
        ["marker:0:0", "marker:0:1", "marker:0:2", "id:1"]
    );
    assert_eq!(statement.parameters.len(), 24);
}

/// The text for `table` and `sequence`, worked out from the text for two
/// plain names by putting the given names where the plain ones are.
fn text_with_names_substituted(table: &str, sequence: &str, references: &[Vec<usize>]) -> String {
    let plain = append_statement_text(&table_name("zq_table"), "SEQUENCE", references);
    assert_eq!(plain.sql.matches("zq_table").count(), 2);
    assert_eq!(plain.sql.matches("SEQUENCE").count(), 1);
    plain
        .sql
        .replace("SEQUENCE", sequence)
        .replace("zq_table", table)
}

/// Every character from U+0000 to U+007F, then some outside ASCII.
fn every_ascii_character_and_more() -> String {
    let ascii: String = (0_u8..=127).map(char::from).collect();
    ascii + "\u{80}\u{e9}\u{df}\u{3a9}\u{5f15}\u{1f4e6}\u{feff}\u{2028}"
}

// Go checks the table name when the store is built (validateTableName),
// and here making the `TableName` checks it, so neither builder is given a
// table name that is not a plain identifier. The sequence name is read from
// the catalogue and not checked; both builders write it as given.
#[test]
fn given_a_sequence_name_that_is_not_a_plain_identifier_when_built_then_it_is_written_as_given() {
    let tokens = "{values} {table} {sequence_name} {data} {} {0} %s %d $1 {{values}}";
    let awkward = every_ascii_character_and_more();
    let names = [
        (
            " Quote's ".to_owned() + tokens + " ",
            " \"Delivery\".Seq's ".to_owned() + tokens + " ",
        ),
        (awkward.clone() + "t", awkward + "s"),
        ("back\\slash\ttab\nline".to_owned(), "s\\q\tt\nn".to_owned()),
    ];
    for (table, sequence) in names {
        let references = shape(2, &[(1, &[0])]);
        let statement = append_statement_text(&table_name("quote_events"), &sequence, &references);

        assert!(TableName::try_from(table.as_str()).is_err(), "{table:?}");
        assert_eq!(
            statement.sql,
            text_with_names_substituted("quote_events", &sequence, &references),
            "sequence {sequence:?}"
        );
    }
}

#[test]
fn given_an_empty_sequence_name_when_built_then_nothing_is_written_in_its_place() {
    let references = shape(2, &[(1, &[0])]);
    let statement = append_statement_text(&table_name("events"), "", &references);

    assert!(TableName::try_from("").is_err());
    assert_eq!(
        statement.sql,
        text_with_names_substituted("events", "", &references)
    );
    assert!(
        statement.sql.contains("SELECT nextval('') AS seq"),
        "{}",
        statement.sql
    );
}

// As for the positions above: Go refuses these before it builds.
#[test]
fn given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given() {
    let statement = text(&shape(3, &[(1, &[2, 3, 9, 1])]));

    let patch = "CASE i.idx WHEN 1 THEN replace(replace(replace(replace(i.data, \
                 $22::text, (SELECT seq FROM assigned WHERE idx = 2)::text), \
                 $23::text, (SELECT seq FROM assigned WHERE idx = 3)::text), \
                 $24::text, (SELECT seq FROM assigned WHERE idx = 9)::text), \
                 $25::text, (SELECT seq FROM assigned WHERE idx = 1)::text)::jsonb \
                 ELSE i.data::jsonb END,\n";
    assert!(statement.sql.contains(patch), "{}", statement.sql);
    assert_eq!(
        labels(&statement)[20..26],
        [
            "origin_agent:1",
            "marker:1:0",
            "marker:1:1",
            "marker:1:2",
            "marker:1:3",
            "id:2"
        ]
    );
    assert_eq!(statement.parameters.len(), 35);
}

#[test]
fn given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own() {
    let references = shape(2, &[(1, &[0])]);

    let first = append_statement_text(&table_name("events"), "public.seq", &references);
    let second = append_statement_text(&table_name("quotes"), "public.seq", &references);

    assert_eq!(first.sql.matches("events").count(), 2);
    assert_eq!(second.sql.matches("quotes").count(), 2);
    assert!(!second.sql.contains("events"));
}

#[test]
fn given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own() {
    let references = shape(2, &[(1, &[0])]);

    let first = append_statement_text(&table_name("events"), "public.events_seq_seq", &references);
    let second = append_statement_text(
        &table_name("events"),
        "delivery.events_seq_seq",
        &references,
    );

    assert!(first.sql.contains("nextval('public.events_seq_seq')"));
    assert!(second.sql.contains("nextval('delivery.events_seq_seq')"));
    assert!(!second.sql.contains("public."));
}
