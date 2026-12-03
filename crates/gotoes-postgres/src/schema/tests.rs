//! Tests for the schema's SQL text. Go has no test of `createTableSQL` that
//! runs without a database; `golden/postgres_names.json` records its output,
//! and these tests state the properties of that text one at a time.

use crate::TableName;
use crate::schema::{
    EVENT_COLUMNS, EVENT_CONSTRAINTS, EVENT_INDEXES, RETIRED_COLUMNS, constraint_name,
    create_table_sql, index_name,
};
use crate::table_name::tests::table_name;

/// The text for the default table, as Go's `createTableSQL("events")` writes it.
const EVENTS_SQL: &str = "CREATE TABLE IF NOT EXISTS events (
\tseq bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
\tid text NOT NULL,
\towner text NOT NULL DEFAULT 'default'::text,
\tcreated timestamp with time zone NOT NULL,
\tschema_type text NOT NULL,
\taggregate_type text NOT NULL,
\taggregate_id text NOT NULL,
\tnamespace text NOT NULL,
\tdata jsonb NOT NULL,
\terasure_expires_at timestamp with time zone,
\torigin_actor text NOT NULL DEFAULT ''::text,
\torigin_agent text NOT NULL DEFAULT ''::text,
\tCONSTRAINT events_pkey PRIMARY KEY (seq),
\tCONSTRAINT events_unique_event UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)
);
CREATE INDEX IF NOT EXISTS idx_events_owner ON events USING btree (owner);
CREATE INDEX IF NOT EXISTS idx_events_owner_namespace ON events USING btree (owner, namespace);
CREATE INDEX IF NOT EXISTS idx_events_namespace ON events USING btree (namespace);
CREATE INDEX IF NOT EXISTS idx_events_aggregate ON events USING btree (owner, namespace, aggregate_type, aggregate_id);
CREATE INDEX IF NOT EXISTS idx_events_created ON events USING btree (created);
CREATE INDEX IF NOT EXISTS idx_events_schema_type ON events USING btree (schema_type);
CREATE INDEX IF NOT EXISTS idx_events_owner_schema_type_seq_desc ON events USING btree (owner, schema_type, seq DESC);
CREATE INDEX IF NOT EXISTS idx_events_erasure_expires ON events USING btree (erasure_expires_at) WHERE (erasure_expires_at IS NOT NULL);
";

#[test]
fn the_text_for_the_default_table_is_gos() {
    assert_eq!(create_table_sql(&table_name("events")), EVENTS_SQL);
}

#[test]
fn the_text_is_the_table_statement_then_one_statement_per_index_in_gos_order() {
    let sql = create_table_sql(&table_name("quotes"));
    let statements: Vec<&str> = sql.split_inclusive(";\n").collect();

    assert_eq!(statements.len(), 9);
    assert!(statements[0].starts_with("CREATE TABLE IF NOT EXISTS quotes (\n"));
    for (statement, index) in statements[1..].iter().zip(EVENT_INDEXES) {
        let suffix = index.suffix;
        let start =
            format!("CREATE INDEX IF NOT EXISTS idx_quotes_{suffix} ON quotes USING btree (");
        assert!(statement.starts_with(&start), "{statement}");
    }
    assert!(
        statements
            .iter()
            .all(|statement| statement.ends_with(";\n"))
    );
}

#[test]
fn the_table_name_is_written_in_every_place_and_the_default_name_in_none() {
    // The table statement names the table once and in each of two
    // constraints; each of eight index statements names it twice.
    let sql = create_table_sql(&table_name("carrier_quotes"));

    assert_eq!(sql.matches("carrier_quotes").count(), 3 + 8 * 2);
    assert_eq!(sql, EVENTS_SQL.replace("events", "carrier_quotes"));
    assert!(!sql.contains("events"));
}

#[test]
fn a_table_name_that_is_part_of_a_column_name_changes_no_column() {
    // "owner" and "id" are column names. Only the places that hold the table
    // name differ from the text for "events".
    for table_name in ["owner", "id", "seq", "created"] {
        let sql = create_table_sql(&self::table_name(table_name));
        let events_lines = EVENTS_SQL.lines();

        for (line, events_line) in sql.lines().zip(events_lines) {
            let expected = events_line
                .replace(
                    "IF NOT EXISTS events (",
                    &format!("IF NOT EXISTS {table_name} ("),
                )
                .replace("CONSTRAINT events_", &format!("CONSTRAINT {table_name}_"))
                .replace("idx_events_", &format!("idx_{table_name}_"))
                .replace(" ON events USING", &format!(" ON {table_name} USING"));
            assert_eq!(line, expected);
        }
        assert_eq!(sql.lines().count(), EVENTS_SQL.lines().count());
    }
}

#[test]
fn a_name_the_check_refuses_cannot_reach_the_function() {
    // Go's createTableSQL writes any name it is given; its callers check
    // the name first. Here the function takes a `TableName`, which cannot
    // hold these names.
    assert!(TableName::try_from("").is_err());
    assert!(TableName::try_from("My Quotes").is_err());
}

#[test]
fn an_index_is_named_idx_table_suffix_and_a_constraint_table_suffix() {
    assert_eq!(index_name("quotes", "owner"), "idx_quotes_owner");
    assert_eq!(constraint_name("quotes", "pkey"), "quotes_pkey");
    assert_eq!(index_name("", ""), "idx__");
    assert_eq!(constraint_name("", ""), "_");
}

#[test]
fn the_suffixes_are_gos_eight_indexes_and_two_constraints() {
    assert_eq!(
        EVENT_INDEXES.map(|index| index.suffix),
        [
            "owner",
            "owner_namespace",
            "namespace",
            "aggregate",
            "created",
            "schema_type",
            "owner_schema_type_seq_desc",
            "erasure_expires",
        ]
    );
    assert_eq!(
        EVENT_CONSTRAINTS.map(|constraint| constraint.suffix),
        ["pkey", "unique_event"]
    );
}

#[test]
fn a_retired_column_is_not_a_column_of_the_table_and_the_text_does_not_create_it() {
    // Go's retired_columns.go: a column GoToES once declared and no longer
    // does. The schema check refuses a table that still has one, so the
    // text that creates the table must not create it.
    assert_eq!(RETIRED_COLUMNS, ["erasure_on_newer_aggregate_event"]);
    let sql = create_table_sql(&table_name("quotes"));
    for retired in RETIRED_COLUMNS {
        assert!(EVENT_COLUMNS.iter().all(|column| column.name != retired));
        assert!(!sql.contains(retired), "{retired}");
    }
}
