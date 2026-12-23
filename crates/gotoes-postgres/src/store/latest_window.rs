//! A `LatestN` read's start and window, read by one statement. Go:
//! `startBeforeLatestN` (`ordered_reader.go`) at commit d9c89c7, which
//! reads the start alone; the window is founder decision 90's.

use std::num::NonZeroU32;

use gotoes::{Clock, Seq, StartWindow, WindowEnd};
use tokio_postgres::Row;

use super::Store;
use crate::event_row::PgTimestamp;
use crate::query_sql::{ReadQuery, latest_n_start_query};
use crate::{ConnectionSource, ReadError};

/// What the context of the statement's errors says.
const CONTEXT: &str = "resolve LatestN start";

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// The position before the first event of a `LatestN` read's selection,
    /// 0 when nothing matches, and the window of the oldest `limit` of
    /// those events. Go: `startBeforeLatestN`.
    pub(crate) async fn start_before_latest_n(
        &self,
        query: &ReadQuery<'_>,
        limit: Option<NonZeroU32>,
    ) -> Result<(i64, StartWindow), ReadError> {
        let (read, args) = query.select(&self.parts.table_name);
        let rows = self
            .rows_in(CONTEXT, &latest_n_start_query(&read, limit), &args)
            .await?;
        let window = rows.first().map_or(Ok(StartWindow::Empty), window_of_row)?;
        let start = window.first().map_or(0, |first| first.seq.get() - 1);
        Ok((start, window))
    }
}

/// The window in `row`: the count, then the first and last sequence, then
/// the first and last creation time.
fn window_of_row(row: &Row) -> Result<StartWindow, ReadError> {
    let scan = |source: Box<dyn std::error::Error + Send + Sync>| ReadError::scan(CONTEXT, source);
    let count = row
        .try_get::<_, i64>(0)
        .map_err(|error| scan(error.into()))?;
    let Some(count) = u32::try_from(count).ok().and_then(NonZeroU32::new) else {
        return match count {
            0 => Ok(StartWindow::Empty),
            _ => Err(scan(format!("a window of {count} events").into())),
        };
    };
    let end = |seq: usize, created: usize| -> Result<WindowEnd, ReadError> {
        let seq = row
            .try_get::<_, i64>(seq)
            .map_err(|error| scan(error.into()))?;
        let created = row
            .try_get::<_, PgTimestamp>(created)
            .map_err(|error| scan(error.into()))?;
        Ok(WindowEnd {
            seq: Seq::try_from(seq).map_err(|error| scan(error.into()))?,
            created: created.0,
        })
    };
    Ok(StartWindow::Events {
        count,
        first: end(1, 3)?,
        last: end(2, 4)?,
    })
}
