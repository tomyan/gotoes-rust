//! GoToES event store on PostgreSQL. This crate is a port of the Go package
//! `postgresstore`; `MAPPING.md` at the repository root lists each Go item
//! and its form here.
//!
//! # Examples
//!
//! Creating the events table for carrier quotes, as a migration job does
//! before the store starts:
//!
//! ```no_run
//! use gotoes_postgres::{Error, TableName, apply_schema};
//! use tokio_postgres::NoTls;
//!
//! # async fn migrate() -> Result<(), Box<dyn std::error::Error>> {
//! let (mut client, connection) =
//!     tokio_postgres::connect("host=localhost user=quotes dbname=quotes", NoTls).await?;
//! tokio::spawn(connection);
//!
//! let table: TableName = "carrier_quotes".parse().map_err(Error::from)?;
//! apply_schema(&mut client, &table).await.map_err(Error::from)?;
//! # Ok(())
//! # }
//! ```

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store's append, which slice E2c makes public; until then only its tests reach it"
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
mod connection_source;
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
mod error;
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
#[cfg(test)]
mod fixture_tests;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod gap_marker;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod go_json_string;
mod go_quote;
mod go_quote_table;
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
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store's readers, slices E3 and E5; until then only its tests use it"
    )
)]
mod persisted_watermark;
mod pq_text;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod reader_error_log;
mod reader_failure;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod reader_problem;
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
        reason = "used by the store's append, which slice E2c makes public; until then only its tests use it"
    )
)]
mod statement_cache;
mod store;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the store, which later slices add; until then only its tests use it"
    )
)]
mod system;
mod table_name;

pub use apply_schema::{ApplySchemaError, apply_schema};
pub use buffer::stats::BufferStats;
pub use connection_source::ConnectionSource;
pub use error::Error;
pub use reader_failure::{
    ErasureOverdue, ErasureReport, Next, ReaderFailure, ReaderFailureCause, ReaderStep,
};
pub use store::PostgresStore;
pub use table_name::{TableName, TableNameError};
