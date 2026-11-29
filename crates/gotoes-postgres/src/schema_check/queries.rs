//! The four catalogue queries of Go's `schema_check.go`, as text, and the
//! rows the three that describe a table return. Each query takes the
//! table's name as its one argument. The text is Go's byte for byte,
//! including the line breaks and tabs of the Go source. Running the queries
//! is the store's work.

/// Returns one row holding one boolean: whether the table exists.
pub(crate) const TABLE_EXISTS_QUERY: &str = "SELECT to_regclass($1) IS NOT NULL";

/// Returns one row for each column of the table: the fields of
/// [`ColumnRow`], in its order.
pub(crate) const COLUMNS_QUERY: &str = "
\t\tSELECT a.attname::text, format_type(a.atttypid, a.atttypmod), a.attnotnull, a.attidentity::text,
\t\t       COALESCE(pg_get_expr(d.adbin, d.adrelid), '')
\t\tFROM pg_attribute a
\t\tLEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
\t\tWHERE a.attrelid = $1::regclass AND a.attnum > 0 AND NOT a.attisdropped";

/// Returns one row for each index of the table that backs no constraint:
/// the fields of [`IndexRow`], in its order.
pub(crate) const INDEXES_QUERY: &str = "
\t\tSELECT c.relname::text, substring(pg_get_indexdef(i.indexrelid) from ' USING (.*)$'), i.indisunique, i.indisvalid
\t\tFROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
\t\tWHERE i.indrelid = $1::regclass
\t\tAND NOT EXISTS (SELECT 1 FROM pg_constraint k WHERE k.conindid = i.indexrelid)";

/// Returns one row for each constraint of the table: the fields of
/// [`ConstraintRow`], in its order.
pub(crate) const CONSTRAINTS_QUERY: &str = "
\t\tSELECT conname::text, pg_get_constraintdef(oid) FROM pg_constraint WHERE conrelid = $1::regclass";

/// One row of [`COLUMNS_QUERY`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ColumnRow {
    /// The column's name.
    pub(crate) name: String,
    /// The type, as `format_type` spells it.
    pub(crate) data_type: String,
    /// Whether the column is `NOT NULL`.
    pub(crate) not_null: bool,
    /// `pg_attribute.attidentity`: `"a"` for `GENERATED ALWAYS AS IDENTITY`,
    /// `"d"` for `BY DEFAULT`, empty for none.
    pub(crate) identity: String,
    /// The default, as `pg_get_expr` spells it; empty for no default.
    pub(crate) default_sql: String,
}

/// One row of [`INDEXES_QUERY`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IndexRow {
    /// The index's name.
    pub(crate) name: String,
    /// `pg_get_indexdef` from `USING` on.
    pub(crate) definition: String,
    /// Whether the index is unique.
    pub(crate) unique: bool,
    /// False after a failed `CREATE INDEX CONCURRENTLY`.
    pub(crate) valid: bool,
}

/// One row of [`CONSTRAINTS_QUERY`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConstraintRow {
    /// The constraint's name.
    pub(crate) name: String,
    /// `pg_get_constraintdef`.
    pub(crate) definition: String,
}
