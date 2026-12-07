//! The warnings of the store's `LISTEN` connection. Go: the `slog.Warn`
//! of `sharedReader.startup` (`shared_reader.go`) and of
//! `notificationListener` (`notification_listener.go`) at commit d9c89c7.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use crate::TableName;
use crate::driver_error::cause_text;

/// The store's `LISTEN` connection could not be opened, or was lost, or
/// could not be opened again: what Go's warning names. Live streams go on
/// reading: the reader looks at the table every 100 ms meanwhile.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ListenFailure {
    /// The store's events table, whose name is also the channel.
    pub table: TableName,
    /// When it failed.
    pub stage: ListenStage,
    /// Why.
    pub error: Arc<dyn StdError + Send + Sync>,
}

/// When the store's `LISTEN` connection failed, as a [`ListenFailure`]
/// names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListenStage {
    /// It could not be opened at `start`; the store tries again 1 s later,
    /// doubling to a minute.
    AtStart,
    /// An open connection was lost; the store opens it again 10 s after it
    /// was opened, or at once when it lasted longer.
    Lost,
    /// An attempt to open it again failed; the store tries again 10 s
    /// later, doubling to a minute.
    Reconnecting,
}

/// The error as Go's `error` attribute writes it: a driver's error as
/// `lib/pq` writes it, any other followed by each cause in its chain.
fn error_text(error: &(dyn StdError + Send + Sync + 'static)) -> String {
    if let Some(driver) = error.downcast_ref::<tokio_postgres::Error>() {
        return cause_text(driver);
    }
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        text.push_str(": ");
        text.push_str(&next.to_string());
        cause = next.source();
    }
    text
}

impl fmt::Display for ListenFailure {
    /// Go's message for the stage, then its attributes, then the error.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let table = &self.table;
        let error = error_text(&*self.error);
        match self.stage {
            ListenStage::AtStart => write!(
                formatter,
                "postgresstore: the store's LISTEN connection could not be opened at Start; the reader wakes on its 100 ms poll until it opens, and tries again 1 s later, doubling to a minute: table {table}, endpoint primary: failed to listen on channel \"{table}\": {error}"
            ),
            ListenStage::Lost => write!(
                formatter,
                "listener connection lost; live reads continue by polling until it reconnects: table {table}, channel {table}: {error}"
            ),
            ListenStage::Reconnecting => write!(
                formatter,
                "listener connection attempt failed; live reads continue by polling until it reconnects: table {table}, channel {table}: {error}"
            ),
        }
    }
}
