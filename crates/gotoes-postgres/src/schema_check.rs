//! Deciding whether a table has the schema the store requires: the port of
//! the part of Go's `schema_check.go` that needs no connection. The store
//! runs the four queries of [`queries`] with the table's name as their one argument
//! and gives the rows to [`TableCatalogue::from_rows`]; [`check_schema`]
//! compares them with the table definition of [`crate::schema`] and changes
//! nothing.
//!
//! A missing table, a missing column or a retired one, a column of another
//! type, nullability, default or identity, a missing index or one with
//! another definition, a unique or invalid index where a plain one is
//! defined, and a missing or different constraint are differences. A column,
//! index or constraint the definition does not name is not: operators may
//! add their own (Go founder decision of 2026-10-12).

#[cfg(test)]
mod catalogue_tests;
pub(crate) mod database;
#[cfg(test)]
mod golden_tests;
pub(crate) mod queries;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;

use crate::go_quote::quote;
use crate::schema::{
    EVENT_COLUMNS, EVENT_CONSTRAINTS, EVENT_INDEXES, IDENTITY_ALWAYS, RETIRED_COLUMNS,
    SchemaColumn, SchemaIndex, constraint_name, index_name,
};
use queries::{ColumnRow, ConstraintRow, IndexRow};

/// A table's shape as the system catalogues report it, by name (Go's
/// `tableCatalogue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TableCatalogue {
    columns: HashMap<String, ColumnRow>,
    indexes: HashMap<String, IndexRow>,
    constraints: HashMap<String, String>,
}

/// Why a table was refused. `Display` gives Go's text word for word,
/// including the prefix that names the Go package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SchemaCheckError {
    /// The table does not exist.
    TableMissing {
        /// The table's name.
        table_name: String,
    },
    /// The table exists and differs from the definition in [`crate::schema`].
    Differs {
        /// The table's name.
        table_name: String,
        /// One sentence for each difference, in the definition's order:
        /// columns, retired columns, indexes, constraints. Never empty.
        differences: Vec<String>,
    },
}

impl fmt::Display for SchemaCheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TableMissing { table_name } => {
                write!(
                    formatter,
                    "postgresstore: table {table_name} does not exist; run ApplySchema"
                )
            }
            Self::Differs {
                table_name,
                differences,
            } => write!(
                formatter,
                "postgresstore: table {table_name} does not match the schema ApplySchema produces \
                 (run ApplySchema): {}",
                differences.join("; ")
            ),
        }
    }
}

impl std::error::Error for SchemaCheckError {}

/// Compares a table with the schema the store requires (Go's `checkSchema`
/// after its queries). `catalogue` is `None` when [`queries::TABLE_EXISTS_QUERY`]
/// answered false, and otherwise what the other three queries returned.
pub(crate) fn check_schema(
    table_name: &str,
    catalogue: Option<&TableCatalogue>,
) -> Result<(), SchemaCheckError> {
    let table_name = table_name.to_owned();
    let Some(catalogue) = catalogue else {
        return Err(SchemaCheckError::TableMissing { table_name });
    };
    let differences = catalogue.differences_from(&table_name);
    if differences.is_empty() {
        return Ok(());
    }
    Err(SchemaCheckError::Differs {
        table_name,
        differences,
    })
}

impl TableCatalogue {
    /// The catalogue holding the rows of [`queries::COLUMNS_QUERY`],
    /// [`queries::INDEXES_QUERY`] and [`queries::CONSTRAINTS_QUERY`], in any order. Where two
    /// rows of one kind have the same name the later one is kept, as Go's
    /// maps keep it.
    pub(crate) fn from_rows(
        columns: impl IntoIterator<Item = ColumnRow>,
        indexes: impl IntoIterator<Item = IndexRow>,
        constraints: impl IntoIterator<Item = ConstraintRow>,
    ) -> Self {
        Self {
            columns: columns
                .into_iter()
                .map(|row| (row.name.clone(), row))
                .collect(),
            indexes: indexes
                .into_iter()
                .map(|row| (row.name.clone(), row))
                .collect(),
            constraints: constraints
                .into_iter()
                .map(|row| (row.name, row.definition))
                .collect(),
        }
    }

    /// How the catalogue differs from the schema required of the table
    /// named `table_name`, one sentence each, in the definition's order
    /// (Go's `differencesFrom`). Empty when they agree.
    /// The table name is used as given: Go's `indexName` and
    /// `constraintName` do not check it.
    pub(crate) fn differences_from(&self, table_name: &str) -> Vec<String> {
        let mut differences = Vec::new();
        for want in &EVENT_COLUMNS {
            self.column_differences(want, &mut differences);
        }
        for name in RETIRED_COLUMNS {
            if self.columns.contains_key(name) {
                differences.push(format!(
                    "column {name} was retired and the table is outdated"
                ));
            }
        }
        for want in &EVENT_INDEXES {
            let name = index_name(table_name, want.suffix);
            self.index_differences(&name, want, &mut differences);
        }
        for want in &EVENT_CONSTRAINTS {
            let name = constraint_name(table_name, want.suffix);
            self.constraint_difference(&name, want.definition, &mut differences);
        }
        differences
    }

    fn column_differences(&self, want: &SchemaColumn, differences: &mut Vec<String>) {
        let name = want.name;
        let Some(got) = self.columns.get(name) else {
            differences.push(format!("missing column {name}"));
            return;
        };
        if got.data_type != want.data_type {
            differences.push(format!(
                "column {name} has type {}, want {}",
                got.data_type, want.data_type
            ));
        }
        if got.not_null != want.not_null {
            let (got, want) = (nullability(got.not_null), nullability(want.not_null));
            differences.push(format!("column {name} is {got}, want {want}"));
        }
        if got.default_sql != want.default_sql {
            let (got, want) = (quote(&got.default_sql), quote(want.default_sql));
            differences.push(format!("column {name} has default {got}, want {want}"));
        }
        if got.identity != want.identity {
            let (got, want) = (identity(&got.identity), identity(want.identity));
            differences.push(format!("column {name} is {got}, want {want}"));
        }
    }

    fn index_differences(&self, name: &str, want: &SchemaIndex, differences: &mut Vec<String>) {
        let Some(got) = self.indexes.get(name) else {
            differences.push(format!("missing index {name}"));
            return;
        };
        if got.definition != want.definition {
            differences.push(format!(
                "index {name} is {}, want {}",
                got.definition, want.definition
            ));
        }
        if got.unique {
            differences.push(format!("index {name} is UNIQUE, want non-unique"));
        }
        if !got.valid {
            differences.push(format!("index {name} is INVALID"));
        }
    }

    fn constraint_difference(&self, name: &str, want: &str, differences: &mut Vec<String>) {
        match self.constraints.get(name) {
            None => differences.push(format!("missing constraint {name}")),
            Some(got) if got != want => {
                differences.push(format!("constraint {name} is {got}, want {want}"));
            }
            Some(_) => {}
        }
    }
}

fn nullability(not_null: bool) -> &'static str {
    if not_null { "NOT NULL" } else { "nullable" }
}

/// What `attidentity` says of a column. Any value other than `"a"` and
/// `"d"` reads as not an identity column, as in Go.
fn identity(attidentity: &str) -> &'static str {
    match attidentity {
        IDENTITY_ALWAYS => "GENERATED ALWAYS AS IDENTITY",
        "d" => "GENERATED BY DEFAULT AS IDENTITY",
        _ => "not an identity column",
    }
}
