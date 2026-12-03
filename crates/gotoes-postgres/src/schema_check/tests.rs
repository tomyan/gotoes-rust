//! The assertions of Go's schema check tests that need no database. Go's
//! tests alter a real table and call `Start`; here each alteration is
//! written as the rows the catalogue queries return for the altered table,
//! and `check_schema` is called with them. That `Start` changes nothing in
//! the table, and what the store does after a refused start, are tested
//! with the store, in a later slice.

use super::queries::{ColumnRow, ConstraintRow, IndexRow};
use super::{SchemaCheckError, TableCatalogue, check_schema};
use crate::schema::{EVENT_COLUMNS, EVENT_CONSTRAINTS, EVENT_INDEXES, constraint_name, index_name};
use crate::table_name::tests::table_name;

/// The table name of these tests. Go's tests use a name unique to the run.
pub(super) const TABLE: &str = "quotes";

/// The rows the catalogue queries return for a table.
#[derive(Clone)]
pub(super) struct Rows {
    pub(super) columns: Vec<ColumnRow>,
    pub(super) indexes: Vec<IndexRow>,
    pub(super) constraints: Vec<ConstraintRow>,
}

pub(super) fn column(
    name: &str,
    data_type: &str,
    not_null: bool,
    identity: &str,
    default_sql: &str,
) -> ColumnRow {
    ColumnRow {
        name: name.to_owned(),
        data_type: data_type.to_owned(),
        not_null,
        identity: identity.to_owned(),
        default_sql: default_sql.to_owned(),
    }
}

fn index(name: &str, definition: &str, unique: bool, valid: bool) -> IndexRow {
    IndexRow {
        name: name.to_owned(),
        definition: definition.to_owned(),
        unique,
        valid,
    }
}

fn constraint(name: &str, definition: &str) -> ConstraintRow {
    ConstraintRow {
        name: name.to_owned(),
        definition: definition.to_owned(),
    }
}

impl Rows {
    /// The rows of a table as `ApplySchema` leaves it.
    pub(super) fn applied(table: &str) -> Self {
        Self {
            columns: EVENT_COLUMNS
                .iter()
                .map(|c| column(c.name, c.data_type, c.not_null, c.identity, c.default_sql))
                .collect(),
            indexes: EVENT_INDEXES
                .iter()
                .map(|i| index(&index_name(table, i.suffix), i.definition, false, true))
                .collect(),
            constraints: EVENT_CONSTRAINTS
                .iter()
                .map(|c| constraint(&constraint_name(table, c.suffix), c.definition))
                .collect(),
        }
    }

    pub(super) fn without_column(mut self, name: &str) -> Self {
        let before = self.columns.len();
        self.columns.retain(|column| column.name != name);
        assert_eq!(self.columns.len(), before - 1, "no column {name}");
        self
    }

    fn with_column(mut self, name: &str, change: impl FnOnce(&mut ColumnRow)) -> Self {
        change(
            self.columns
                .iter_mut()
                .find(|column| column.name == name)
                .expect("the column is defined"),
        );
        self
    }

    fn adding_column(mut self, row: ColumnRow) -> Self {
        self.columns.push(row);
        self
    }

    pub(super) fn without_index(mut self, name: &str) -> Self {
        let before = self.indexes.len();
        self.indexes.retain(|index| index.name != name);
        assert_eq!(self.indexes.len(), before - 1, "no index {name}");
        self
    }

    fn with_index(mut self, name: &str, change: impl FnOnce(&mut IndexRow)) -> Self {
        change(
            self.indexes
                .iter_mut()
                .find(|index| index.name == name)
                .expect("the index is defined"),
        );
        self
    }

    fn without_constraint(mut self, name: &str) -> Self {
        let before = self.constraints.len();
        self.constraints
            .retain(|constraint| constraint.name != name);
        assert_eq!(self.constraints.len(), before - 1, "no constraint {name}");
        self
    }

    pub(super) fn check(self, table: &str) -> Result<(), SchemaCheckError> {
        let catalogue = TableCatalogue::from_rows(self.columns, self.indexes, self.constraints);
        check_schema(&table_name(table), Some(&catalogue))
    }
}

/// The text of the refusal, which must name the table.
pub(super) fn refusal(rows: Rows) -> String {
    let text = rows
        .check(TABLE)
        .expect_err("the table differs")
        .to_string();
    assert!(text.contains(TABLE), "{text:?} names the table");
    text
}

pub(super) const REFUSED: &str = "postgresstore: table quotes does not match the schema ApplySchema produces (run ApplySchema): ";

// Go: TestStart_GivenNoTable_ThenTheErrorNamesTheTable
#[test]
fn given_no_table_then_the_error_names_the_table() {
    let error = check_schema(&table_name(TABLE), None).expect_err("there is no table");

    let text = error.to_string();
    for wanted in [TABLE, "does not exist", "ApplySchema"] {
        assert!(text.contains(wanted), "{text:?} holds {wanted:?}");
    }
    assert_eq!(
        text,
        "postgresstore: table quotes does not exist; run ApplySchema"
    );
    assert_eq!(
        error,
        SchemaCheckError::TableMissing {
            table_name: table_name(TABLE)
        }
    );
}

/// One case of Go's `schemaBreaks`: an applied table taken to a shape that
/// must be refused, the substrings Go's test requires of the error, and the
/// whole text Go's source gives.
struct SchemaBreak {
    name: &'static str,
    rows: Rows,
    wanted: &'static [&'static str],
    differences: &'static str,
}

fn schema_breaks() -> Vec<SchemaBreak> {
    [column_breaks(), index_breaks(), unique_breaks()]
        .into_iter()
        .flatten()
        .collect()
}

fn applied() -> Rows {
    Rows::applied(TABLE)
}

/// The retired column as `ADD COLUMN erasure_on_newer_aggregate_event
/// BOOLEAN DEFAULT FALSE` makes it.
fn retired_column() -> ColumnRow {
    column(
        "erasure_on_newer_aggregate_event",
        "boolean",
        false,
        "",
        "false",
    )
}

fn column_breaks() -> Vec<SchemaBreak> {
    vec![
        // ALTER TABLE quotes DROP COLUMN origin_agent
        SchemaBreak {
            name: "a missing column",
            rows: applied().without_column("origin_agent"),
            wanted: &["missing column origin_agent"],
            differences: "missing column origin_agent",
        },
        // ALTER COLUMN created TYPE TIMESTAMP
        SchemaBreak {
            name: "a differently typed column",
            rows: applied().with_column("created", |c| {
                "timestamp without time zone".clone_into(&mut c.data_type);
            }),
            wanted: &[
                "column created",
                "timestamp without time zone",
                "timestamp with time zone",
            ],
            differences: "column created has type timestamp without time zone, want timestamp with time zone",
        },
        // ALTER COLUMN owner DROP NOT NULL
        SchemaBreak {
            name: "a nullable column that must be NOT NULL",
            rows: applied().with_column("owner", |c| c.not_null = false),
            wanted: &["column owner", "NOT NULL"],
            differences: "column owner is nullable, want NOT NULL",
        },
        // ADD COLUMN erasure_on_newer_aggregate_event BOOLEAN DEFAULT FALSE
        SchemaBreak {
            name: "a retired column",
            rows: applied().adding_column(retired_column()),
            wanted: &[
                "column erasure_on_newer_aggregate_event was retired",
                "outdated",
            ],
            differences: "column erasure_on_newer_aggregate_event was retired and the table is outdated",
        },
    ]
}

fn index_breaks() -> Vec<SchemaBreak> {
    vec![
        // DROP INDEX idx_quotes_created
        SchemaBreak {
            name: "a missing index",
            rows: applied().without_index("idx_quotes_created"),
            wanted: &["missing index idx_quotes_created"],
            differences: "missing index idx_quotes_created",
        },
        // idx_quotes_aggregate created again ON quotes (aggregate_type, aggregate_id)
        SchemaBreak {
            name: "an index on other columns",
            rows: applied().with_index("idx_quotes_aggregate", |i| {
                "btree (aggregate_type, aggregate_id)".clone_into(&mut i.definition);
            }),
            wanted: &[
                "index idx_quotes_aggregate",
                "(aggregate_type, aggregate_id)",
                "(owner, namespace, aggregate_type, aggregate_id)",
            ],
            differences: "index idx_quotes_aggregate is btree (aggregate_type, aggregate_id), \
                          want btree (owner, namespace, aggregate_type, aggregate_id)",
        },
    ]
}

fn unique_breaks() -> Vec<SchemaBreak> {
    vec![
        // idx_quotes_owner created again as CREATE UNIQUE INDEX ... (owner)
        SchemaBreak {
            name: "a unique index with the right name and columns",
            rows: applied().with_index("idx_quotes_owner", |i| i.unique = true),
            wanted: &["index idx_quotes_owner is UNIQUE, want non-unique"],
            differences: "index idx_quotes_owner is UNIQUE, want non-unique",
        },
        // CREATE UNIQUE INDEX CONCURRENTLY idx_quotes_created ... (created),
        // which fails on two equal rows and leaves the index invalid
        SchemaBreak {
            name: "an invalid index",
            rows: applied().with_index("idx_quotes_created", |i| {
                (i.unique, i.valid) = (true, false);
            }),
            wanted: &["index idx_quotes_created is INVALID"],
            differences: "index idx_quotes_created is UNIQUE, want non-unique; index idx_quotes_created is INVALID",
        },
        // ALTER TABLE quotes DROP CONSTRAINT quotes_unique_event
        SchemaBreak {
            name: "a missing unique constraint",
            rows: applied().without_constraint("quotes_unique_event"),
            wanted: &["missing constraint quotes_unique_event"],
            differences: "missing constraint quotes_unique_event",
        },
    ]
}

// Go: TestStart_GivenATableThatDiffersFromApplySchema_ThenTheErrorNamesTheTableAndEveryDifference
#[test]
fn given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference()
 {
    let breaks = schema_breaks();
    assert_eq!(breaks.len(), 9, "Go's schemaBreaks has nine cases");
    for case in breaks {
        let text = refusal(case.rows);

        for wanted in case.wanted {
            assert!(
                text.contains(wanted),
                "given {}: {text:?} holds {wanted:?}",
                case.name
            );
        }
        assert_eq!(
            text,
            format!("{REFUSED}{}", case.differences),
            "given {}",
            case.name
        );
    }
}

// Go: TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds
#[test]
fn given_a_column_the_operator_added_then_the_table_is_accepted() {
    // ALTER TABLE quotes ADD COLUMN audit_note TEXT
    let rows = Rows::applied(TABLE).adding_column(column("audit_note", "text", false, "", ""));

    assert_eq!(rows.check(TABLE), Ok(()));
}

// Go: TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds
#[test]
fn given_a_refused_table_when_the_schema_is_fixed_then_it_is_accepted() {
    let missing = Rows::applied(TABLE).without_column("origin_agent");
    assert!(missing.check(TABLE).is_err());

    assert_eq!(Rows::applied(TABLE).check(TABLE), Ok(()));
}

// Go: TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds
// ("Start must refuse the outdated table"; the migration is ApplySchema's).
#[test]
fn given_the_shapes_the_migrations_handle_then_the_table_is_refused() {
    let naive = |c: &mut ColumnRow| "timestamp without time zone".clone_into(&mut c.data_type);
    let rows = Rows::applied(TABLE)
        .with_column("created", naive)
        .with_column("erasure_expires_at", naive)
        .without_column("origin_actor")
        .without_column("origin_agent")
        .adding_column(retired_column());

    assert_eq!(
        refusal(rows),
        format!(
            "{REFUSED}column created has type timestamp without time zone, want timestamp with time zone; \
             column erasure_expires_at has type timestamp without time zone, want timestamp with time zone; \
             missing column origin_actor; missing column origin_agent; \
             column erasure_on_newer_aggregate_event was retired and the table is outdated"
        )
    );
}

/// The table of the deleted `migrations/001_create_events_table.sql` as
/// PostgreSQL reports it: `BIGSERIAL`, no owner, no origin columns, the old
/// unique key, and the index Go's test adds.
fn old_sql_file_rows() -> Rows {
    let text_column = |name| column(name, "text", true, "", "");
    Rows {
        columns: vec![
            column(
                "seq",
                "bigint",
                true,
                "",
                "nextval('quotes_seq_seq'::regclass)",
            ),
            text_column("id"),
            column("created", "timestamp with time zone", true, "", ""),
            text_column("schema_type"),
            text_column("aggregate_type"),
            text_column("aggregate_id"),
            text_column("namespace"),
            column("data", "jsonb", true, "", ""),
            column(
                "erasure_expires_at",
                "timestamp with time zone",
                false,
                "",
                "",
            ),
        ],
        indexes: vec![index(
            "idx_quotes_aggregate",
            "btree (aggregate_type, aggregate_id)",
            false,
            true,
        )],
        constraints: vec![
            constraint("quotes_pkey", "PRIMARY KEY (seq)"),
            constraint(
                "quotes_namespace_aggregate_type_aggregate_id_id_key",
                "UNIQUE (namespace, aggregate_type, aggregate_id, id)",
            ),
        ],
    }
}

// Go: TestApplySchema_GivenATableOfTheOldSQLFileShape_WhenApplied_ThenItFailsNamingOwnerAndStartNamesEveryDifference
// (the assertions on Start's error). The rows are the old file's table as
// PostgreSQL reports it. Go's test runs ApplySchema on it first; that
// returns at its first step, the index on owner, and leaves the table as it
// was.
#[test]
fn given_a_table_of_the_old_sql_file_shape_then_the_error_names_every_difference() {
    let text = refusal(old_sql_file_rows());

    for wanted in [
        "missing column owner",
        "missing column origin_actor",
        "column seq is not an identity column",
        "missing constraint quotes_unique_event",
        "index idx_quotes_aggregate is btree (aggregate_type, aggregate_id)",
    ] {
        assert!(text.contains(wanted), "{text:?} holds {wanted:?}");
    }
    assert!(
        text.starts_with(&format!(
            "{REFUSED}column seq has default \"nextval('quotes_seq_seq'::regclass)\", want \"\"; \
             column seq is not an identity column, want GENERATED ALWAYS AS IDENTITY; missing column owner; "
        )),
        "{text:?}"
    );
}
