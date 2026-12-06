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

mod append;
mod append_statement_sql;
mod apply_schema;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod bound_statement;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod buffer;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod checkpoint;
mod connection_source;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod connector;
#[cfg(test)]
mod database_tests;
mod default_owner;
mod driver_error;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod erasure;
mod error;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod error_class;
mod event_row;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod filter_sql;
#[cfg(test)]
mod fixture_tests;
mod gap_fill;
mod gap_marker;
mod go_json_string;
mod go_quote;
mod go_quote_table;
mod go_time;
#[cfg(test)]
mod golden_tests;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod internal_row;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod listener;
mod literal;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod notification;
mod ordered_reader;
mod persisted_watermark;
mod pq_text;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod query_match;
mod query_sql;
mod query_stream;
mod read_sql;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod reader_error_log;
mod reader_failure;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod reader_problem;
mod round_time;
mod schema;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod schema_check;
mod send;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "some of its items are used only by its tests until later slices use them"
    )
)]
mod shared_reader;
mod statement_cache;
mod store;
mod system;
mod table_name;
mod warning;

pub use apply_schema::{ApplySchemaError, apply_schema};
pub use buffer::stats::BufferStats;
pub use connection_source::ConnectionSource;
pub use default_owner::{DefaultOwner, EmptyOwner};
pub use error::{AppendError, Error, ReadError};
pub use query_stream::QueryStream;
pub use reader_failure::{
    ErasureOverdue, ErasureReport, Next, ReaderFailure, ReaderFailureCause, ReaderStep,
};
pub use store::PostgresStore;
pub use table_name::{TableName, TableNameError};
pub use warning::{CheckpointRefusal, FillRefusal, NotifyFailure, Warning};
