//! The events table, and the SQL text that creates it. A port of Go's
//! `postgresstore/schema.go`.
//!
//! The table is defined once, here, in the spelling the system catalogues
//! use: `format_type` for column types, `pg_get_expr` for defaults,
//! `pg_get_indexdef` from `USING` on for indexes, `pg_get_constraintdef` for
//! constraints. `PostgreSQL` accepts that spelling as input, so the text
//! that creates the table is written from this definition.

use crate::TableName;

/// One column of the events table.
pub(crate) struct SchemaColumn {
    pub(crate) name: &'static str,
    /// In `format_type`'s spelling.
    pub(crate) data_type: &'static str,
    pub(crate) not_null: bool,
    /// In `pg_get_expr`'s spelling; empty for no default.
    pub(crate) default_sql: &'static str,
    /// `pg_attribute.attidentity`: [`IDENTITY_ALWAYS`] for `GENERATED ALWAYS
    /// AS IDENTITY`, empty for none.
    pub(crate) identity: &'static str,
}

/// `pg_attribute.attidentity` for a `GENERATED ALWAYS AS IDENTITY` column.
pub(crate) const IDENTITY_ALWAYS: &str = "a";

/// One index, named `idx_<table>_<suffix>`. Every index here is non-unique;
/// uniqueness is carried by constraints.
pub(crate) struct SchemaIndex {
    pub(crate) suffix: &'static str,
    /// What `pg_get_indexdef` writes from `USING` on.
    pub(crate) definition: &'static str,
}

/// One table constraint, named `<table>_<suffix>`.
pub(crate) struct SchemaConstraint {
    pub(crate) suffix: &'static str,
    /// In `pg_get_constraintdef`'s spelling.
    pub(crate) definition: &'static str,
}

/// A `text NOT NULL` column with no default.
const fn text(name: &'static str) -> SchemaColumn {
    column(name, "text", true, "")
}

/// A column that is not an identity column.
const fn column(
    name: &'static str,
    data_type: &'static str,
    not_null: bool,
    default_sql: &'static str,
) -> SchemaColumn {
    SchemaColumn {
        name,
        data_type,
        not_null,
        default_sql,
        identity: "",
    }
}

/// The columns, in Go's order (`eventColumnsSchema`).
pub(crate) const EVENT_COLUMNS: [SchemaColumn; 12] = [
    SchemaColumn {
        identity: IDENTITY_ALWAYS,
        ..column("seq", "bigint", true, "")
    },
    text("id"),
    column("owner", "text", true, "'default'::text"),
    column("created", "timestamp with time zone", true, ""),
    text("schema_type"),
    text("aggregate_type"),
    text("aggregate_id"),
    text("namespace"),
    column("data", "jsonb", true, ""),
    column("erasure_expires_at", "timestamp with time zone", false, ""),
    column("origin_actor", "text", true, "''::text"),
    column("origin_agent", "text", true, "''::text"),
];

/// An index.
const fn index(suffix: &'static str, definition: &'static str) -> SchemaIndex {
    SchemaIndex { suffix, definition }
}

/// The indexes, in Go's order (`eventIndexesSchema`).
pub(crate) const EVENT_INDEXES: [SchemaIndex; 8] = [
    index("owner", "btree (owner)"),
    index("owner_namespace", "btree (owner, namespace)"),
    index("namespace", "btree (namespace)"),
    index(
        "aggregate",
        "btree (owner, namespace, aggregate_type, aggregate_id)",
    ),
    index("created", "btree (created)"),
    index("schema_type", "btree (schema_type)"),
    index(
        "owner_schema_type_seq_desc",
        "btree (owner, schema_type, seq DESC)",
    ),
    index(
        "erasure_expires",
        "btree (erasure_expires_at) WHERE (erasure_expires_at IS NOT NULL)",
    ),
];

/// The constraints, in Go's order (`eventConstraintsSchema`).
pub(crate) const EVENT_CONSTRAINTS: [SchemaConstraint; 2] = [
    SchemaConstraint {
        suffix: "pkey",
        definition: "PRIMARY KEY (seq)",
    },
    SchemaConstraint {
        suffix: "unique_event",
        definition: "UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)",
    },
];

/// Columns GoToES once declared and no longer does (Go's `retiredColumns`,
/// `retired_columns.go`). A table that still has one is refused by the
/// schema check. `erasure_on_newer_aggregate_event` was the erase-on-newer
/// feature, removed from Go on 2026-10-12.
pub(crate) const RETIRED_COLUMNS: [&str; 1] = ["erasure_on_newer_aggregate_event"];

/// The name of the index with this suffix on the table.
pub(crate) fn index_name(table_name: &str, suffix: &str) -> String {
    format!("idx_{table_name}_{suffix}")
}

/// The name of the constraint with this suffix on the table.
pub(crate) fn constraint_name(table_name: &str, suffix: &str) -> String {
    format!("{table_name}_{suffix}")
}

/// The SQL text that creates a current events table and its indexes: Go's
/// `createTableSQL`. One text of nine statements, each ended by `;` and a
/// line feed: `CREATE TABLE IF NOT EXISTS` with the columns and the
/// constraints, then one `CREATE INDEX IF NOT EXISTS` per index in the order
/// of [`EVENT_INDEXES`]. The table name is written unquoted.
pub(crate) fn create_table_sql(table_name: &TableName) -> String {
    let table_name = table_name.as_str();
    let columns = EVENT_COLUMNS.iter().map(column_ddl);
    let constraints = EVENT_CONSTRAINTS.iter().map(|constraint| {
        let name = constraint_name(table_name, constraint.suffix);
        format!("CONSTRAINT {name} {}", constraint.definition)
    });
    let clauses: Vec<String> = columns.chain(constraints).collect();
    let indexes = EVENT_INDEXES.iter().map(|index| {
        let name = index_name(table_name, index.suffix);
        let definition = index.definition;
        format!("CREATE INDEX IF NOT EXISTS {name} ON {table_name} USING {definition};\n")
    });
    let table = format!(
        "CREATE TABLE IF NOT EXISTS {table_name} (\n\t{}\n);\n",
        clauses.join(",\n\t")
    );
    std::iter::once(table).chain(indexes).collect()
}

/// One column's clause of the `CREATE TABLE` statement.
fn column_ddl(column: &SchemaColumn) -> String {
    let mut clauses = vec![column.name.to_owned(), column.data_type.to_owned()];
    if column.identity == IDENTITY_ALWAYS {
        clauses.push("GENERATED ALWAYS AS IDENTITY".to_owned());
    }
    if column.not_null {
        clauses.push("NOT NULL".to_owned());
    }
    if !column.default_sql.is_empty() {
        clauses.push(format!("DEFAULT {}", column.default_sql));
    }
    clauses.join(" ")
}

#[cfg(test)]
mod tests;
