//! What the events table must have: Go's `schema.go` definition, in the
//! spelling the system catalogues use (`format_type` for a column's type,
//! `pg_get_expr` for its default, `pg_get_indexdef` from `USING` on for an
//! index, `pg_get_constraintdef` for a constraint).

/// One column the events table must have (Go's `schemaColumn`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExpectedColumn {
    /// The column's name.
    pub(crate) name: &'static str,
    /// The type, as `format_type` spells it.
    pub(crate) data_type: &'static str,
    /// Whether the column is `NOT NULL`.
    pub(crate) not_null: bool,
    /// The default, as `pg_get_expr` spells it; empty for no default.
    pub(crate) default_sql: &'static str,
    /// `pg_attribute.attidentity`: `"a"` for `GENERATED ALWAYS AS IDENTITY`,
    /// empty for a column that is not an identity column.
    pub(crate) identity: &'static str,
}

/// An index or a constraint the events table must have, under the name
/// derived from the table's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExpectedDefinition {
    /// `idx_<table>_<suffix>` for an index, `<table>_<suffix>` for a
    /// constraint.
    pub(crate) name: String,
    /// For an index, `pg_get_indexdef` from `USING` on; for a constraint,
    /// `pg_get_constraintdef`.
    pub(crate) definition: &'static str,
}

/// The columns, indexes and constraints the events table named
/// `table_name` must have, each list in Go's order. Every index is
/// non-unique and must be valid; uniqueness is carried by the constraints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExpectedSchema {
    /// The columns (Go's `eventColumnsSchema`).
    pub(crate) columns: &'static [ExpectedColumn],
    /// Columns GoToES once declared and no longer does (Go's
    /// `retiredColumns`). A table that still has one is refused.
    pub(crate) retired_columns: &'static [&'static str],
    /// The indexes (Go's `eventIndexesSchema`).
    pub(crate) indexes: Vec<ExpectedDefinition>,
    /// The constraints (Go's `eventConstraintsSchema`).
    pub(crate) constraints: Vec<ExpectedDefinition>,
}

/// `attidentity` of a `GENERATED ALWAYS AS IDENTITY` column.
pub(super) const IDENTITY_ALWAYS: &str = "a";

const fn column(name: &'static str, data_type: &'static str) -> ExpectedColumn {
    ExpectedColumn {
        name,
        data_type,
        not_null: true,
        default_sql: "",
        identity: "",
    }
}

const EVENT_COLUMNS: [ExpectedColumn; 12] = [
    ExpectedColumn {
        identity: IDENTITY_ALWAYS,
        ..column("seq", "bigint")
    },
    column("id", "text"),
    ExpectedColumn {
        default_sql: "'default'::text",
        ..column("owner", "text")
    },
    column("created", "timestamp with time zone"),
    column("schema_type", "text"),
    column("aggregate_type", "text"),
    column("aggregate_id", "text"),
    column("namespace", "text"),
    column("data", "jsonb"),
    ExpectedColumn {
        not_null: false,
        ..column("erasure_expires_at", "timestamp with time zone")
    },
    ExpectedColumn {
        default_sql: "''::text",
        ..column("origin_actor", "text")
    },
    ExpectedColumn {
        default_sql: "''::text",
        ..column("origin_agent", "text")
    },
];

/// `erasure_on_newer_aggregate_event` was the erase-on-newer feature,
/// removed from Go on 2026-10-12.
const RETIRED_COLUMNS: [&str; 1] = ["erasure_on_newer_aggregate_event"];

/// Each index's suffix and definition.
const EVENT_INDEXES: [(&str, &str); 8] = [
    ("owner", "btree (owner)"),
    ("owner_namespace", "btree (owner, namespace)"),
    ("namespace", "btree (namespace)"),
    (
        "aggregate",
        "btree (owner, namespace, aggregate_type, aggregate_id)",
    ),
    ("created", "btree (created)"),
    ("schema_type", "btree (schema_type)"),
    (
        "owner_schema_type_seq_desc",
        "btree (owner, schema_type, seq DESC)",
    ),
    (
        "erasure_expires",
        "btree (erasure_expires_at) WHERE (erasure_expires_at IS NOT NULL)",
    ),
];

/// Each constraint's suffix and definition.
const EVENT_CONSTRAINTS: [(&str, &str); 2] = [
    ("pkey", "PRIMARY KEY (seq)"),
    (
        "unique_event",
        "UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)",
    ),
];

impl ExpectedSchema {
    /// The description for the table named `table_name`. The name is used
    /// as given: Go's `indexName` and `constraintName` do not check it.
    pub(crate) fn for_table(table_name: &str) -> Self {
        let named =
            |prefix: &str, &(suffix, definition): &(&str, &'static str)| ExpectedDefinition {
                name: format!("{prefix}{table_name}_{suffix}"),
                definition,
            };
        Self {
            columns: &EVENT_COLUMNS,
            retired_columns: &RETIRED_COLUMNS,
            indexes: EVENT_INDEXES
                .iter()
                .map(|index| named("idx_", index))
                .collect(),
            constraints: EVENT_CONSTRAINTS
                .iter()
                .map(|constraint| named("", constraint))
                .collect(),
        }
    }
}
