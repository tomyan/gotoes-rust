//! How the append statement is sent: unprepared, as slice E2a sends it, or
//! prepared through the store's statement cache (slice E2b). Go:
//! `queryAppendStatement`, which runs the statement prepared when its
//! shape is cached and unprepared otherwise.

use std::future::Future;

use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Row};

use crate::ConnectionSource;
use crate::statement_cache::AppendStatementCache;

/// Why the append statement gave no rows.
#[derive(Debug)]
pub(crate) enum StatementFailure {
    /// Preparing it failed. Go: "prepare append statement: %w", returned
    /// as it is, not classified.
    Prepare(tokio_postgres::Error),
    /// Running it failed; the append classifies the error.
    Run(tokio_postgres::Error),
}

/// A way of sending the append statement.
pub(crate) trait SendStatement {
    /// Runs `sql` on `client` with `values`, every parameter declared
    /// `text`; `None` is NULL.
    fn query(
        &self,
        client: &Client,
        sql: &str,
        values: &[Option<String>],
    ) -> impl Future<Output = Result<Vec<Row>, StatementFailure>> + Send;
}

/// The statement sent unprepared, as the unnamed statement, as lib/pq
/// sends a statement it has not prepared: parse, bind, execute and sync
/// in one message (the module documentation of `append` says how this
/// differs from lib/pq). The next unnamed statement replaces it, so the
/// connection keeps nothing.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Unprepared;

impl SendStatement for Unprepared {
    async fn query(
        &self,
        client: &Client,
        sql: &str,
        values: &[Option<String>],
    ) -> Result<Vec<Row>, StatementFailure> {
        let bound: Vec<(&(dyn ToSql + Sync), Type)> = values
            .iter()
            .map(|value| (value as &(dyn ToSql + Sync), Type::TEXT))
            .collect();
        client
            .query_typed(sql, &bound)
            .await
            .map_err(StatementFailure::Run)
    }
}

/// The statement prepared on `connection` through the store's statement
/// cache, then run with its values. `client` is `connection`'s client.
#[derive(Debug)]
pub(crate) struct Cached<'a, S: ConnectionSource> {
    /// The store's connection source, which keeps the statements.
    pub(crate) source: &'a S,
    /// The connection the append runs on.
    pub(crate) connection: &'a S::Connection,
    /// The store's cache of shapes.
    pub(crate) cache: &'a AppendStatementCache,
}

impl<S: ConnectionSource> Clone for Cached<'_, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: ConnectionSource> Copy for Cached<'_, S> {}

impl<S: ConnectionSource> SendStatement for Cached<'_, S> {
    async fn query(
        &self,
        client: &Client,
        sql: &str,
        values: &[Option<String>],
    ) -> Result<Vec<Row>, StatementFailure> {
        let types = vec![Type::TEXT; values.len()];
        let statement = self
            .cache
            .statement(self.source, self.connection, sql, &types)
            .await
            .map_err(StatementFailure::Prepare)?;
        let bound: Vec<&(dyn ToSql + Sync)> = values
            .iter()
            .map(|value| value as &(dyn ToSql + Sync))
            .collect();
        client
            .query(&statement, &bound)
            .await
            .map_err(StatementFailure::Run)
    }
}
