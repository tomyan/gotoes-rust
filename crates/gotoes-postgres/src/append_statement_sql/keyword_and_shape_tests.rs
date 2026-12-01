//! Tests over two families of input the third adversary review found
//! untested: every PostgreSQL key word as the table or sequence name, which
//! Go writes as given, and every shape of references up to ten events and
//! position 11. Go's `buildAppendStatement` at 9bdd029 is the reference; the
//! golden table checks the text byte for byte for 58 shapes, and these
//! tests carry its rules to every shape in the range.

use super::{AppendParameter, ROW_COLUMNS, append_statement_text};

/// PostgreSQL's reserved key words, those reserved as a function or type
/// name, and some unreserved ones an application might use as a name.
const KEY_WORDS: &[&str] = &[
    "all",
    "analyse",
    "analyze",
    "and",
    "any",
    "array",
    "as",
    "asc",
    "asymmetric",
    "both",
    "case",
    "cast",
    "check",
    "collate",
    "column",
    "constraint",
    "create",
    "current_catalog",
    "current_date",
    "current_role",
    "current_time",
    "current_timestamp",
    "current_user",
    "default",
    "deferrable",
    "desc",
    "distinct",
    "do",
    "else",
    "end",
    "except",
    "false",
    "fetch",
    "for",
    "foreign",
    "from",
    "grant",
    "group",
    "having",
    "in",
    "initially",
    "intersect",
    "into",
    "lateral",
    "leading",
    "limit",
    "localtime",
    "localtimestamp",
    "not",
    "null",
    "offset",
    "on",
    "only",
    "or",
    "order",
    "placing",
    "primary",
    "references",
    "returning",
    "select",
    "session_user",
    "some",
    "symmetric",
    "system_user",
    "table",
    "then",
    "to",
    "trailing",
    "true",
    "union",
    "unique",
    "user",
    "using",
    "variadic",
    "when",
    "where",
    "window",
    "with",
    "authorization",
    "binary",
    "collation",
    "concurrently",
    "cross",
    "current_schema",
    "freeze",
    "full",
    "ilike",
    "inner",
    "is",
    "isnull",
    "join",
    "left",
    "like",
    "natural",
    "notnull",
    "outer",
    "overlaps",
    "right",
    "similar",
    "tablesample",
    "verbose",
    "event",
    "data",
    "owner",
    "quotes",
    "sequence",
    "name",
    "type",
    "value",
    "position",
];

/// The statement for `references` with `table` and `sequence` written where
/// the placeholder names were. The placeholders are control characters, so
/// no name can be mistaken for one.
fn with_names(table: &str, sequence: &str, references: &[Vec<usize>]) -> String {
    append_statement_text("\u{1}", "\u{2}", references)
        .sql
        .replace('\u{1}', table)
        .replace('\u{2}', sequence)
}

#[test]
fn given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given() {
    let references = vec![Vec::new(), vec![0]];
    for word in KEY_WORDS {
        for name in [(*word).to_owned(), word.to_ascii_uppercase()] {
            let both = append_statement_text(&name, &name, &references).sql;
            assert_eq!(both, with_names(&name, &name, &references), "{name}");
            let table = append_statement_text(&name, "events_seq_id_seq", &references).sql;
            assert_eq!(table, with_names(&name, "events_seq_id_seq", &references));
        }
    }
}

/// The parameters Go binds for `references`, in order: the creation time,
/// then for each event its ten values followed by its markers.
fn expected_parameters(references: &[Vec<usize>]) -> Vec<AppendParameter> {
    let mut out = vec![AppendParameter::Created];
    for (event, positions) in references.iter().enumerate() {
        out.extend(ROW_COLUMNS.map(|column| AppendParameter::Column { column, event }));
        out.extend((0..positions.len()).map(|marker| AppendParameter::Marker { event, marker }));
    }
    out
}

/// The data expression Go writes for `references`: one `WHEN` branch for
/// each event with markers, each marker a nested `replace`, and an `ELSE`
/// for the rest; or the plain cast when no event has markers.
fn expected_data(references: &[Vec<usize>]) -> String {
    let mut number = 1;
    let mut branches = Vec::new();
    for (event, positions) in references.iter().enumerate() {
        number += 10;
        let mut expression = "i.data".to_owned();
        for position in positions {
            number += 1;
            expression = format!(
                "replace({expression}, ${number}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"
            );
        }
        if !positions.is_empty() {
            branches.push(format!("WHEN {event} THEN {expression}::jsonb"));
        }
    }
    if branches.is_empty() {
        return "i.data::jsonb".to_owned();
    }
    format!("CASE i.idx {} ELSE i.data::jsonb END", branches.join(" "))
}

/// Every reference list tried: each position from 0 to 11 alone, and all of
/// them in order.
fn reference_lists() -> Vec<Vec<usize>> {
    let mut lists: Vec<Vec<usize>> = (0..=11).map(|position| vec![position]).collect();
    lists.push((0..=11).collect());
    lists
}

fn assert_built_as_go_builds(references: &[Vec<usize>]) {
    let built = append_statement_text("events", "events_seq_id_seq", references);
    let data = format!("\n\t\t\t\t{},\n", expected_data(references));
    assert!(built.sql.contains(&data), "{references:?}: {}", built.sql);
    assert_eq!(
        built.parameters,
        expected_parameters(references),
        "{references:?}"
    );
}

#[test]
fn given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos() {
    let mut tried = 0;
    for events in 1..=10 {
        for list in reference_lists() {
            for event in 0..events {
                let mut one = vec![Vec::new(); events];
                one[event].clone_from(&list);
                assert_built_as_go_builds(&one);
                tried += 1;
            }
            assert_built_as_go_builds(&vec![list; events]);
            tried += 1;
        }
    }
    assert_eq!(tried, 13 * (55 + 10), "every shape in the range");
}
