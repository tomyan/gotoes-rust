//! GoToES event store on PostgreSQL. This crate is a port of the Go package
//! `postgresstore`; `MAPPING.md` at the repository root lists each Go item
//! and its form here.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod append;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod append_statement_sql;
mod apply_schema;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod bound_statement;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod buffer;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod checkpoint;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod checkpoint_decode;
#[cfg(test)]
mod database_tests;
mod driver_error;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod erasure;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod error_class;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod filter_sql;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod gap_marker;
#[expect(dead_code, reason = "used by the store, which later slices add")]
mod go_quote;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod go_quote_table;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod go_text;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod go_time;
#[cfg(test)]
mod golden_tests;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod internal_row;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod literal;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod notification;
mod reader_error;
#[expect(dead_code, reason = "used by the store, which later slices add")]
mod reader_error_log;
#[expect(dead_code, reason = "used by the store, which later slices add")]
mod reader_failure;
mod schema;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod schema_check;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod system;
#[expect(dead_code, reason = "used by the store, which later slices add")]
mod table_name;

pub use apply_schema::{ApplySchemaError, apply_schema};
pub use buffer::stats::BufferStats;
pub use reader_error::{ReaderError, ReaderErrorCause, ReaderStep};
