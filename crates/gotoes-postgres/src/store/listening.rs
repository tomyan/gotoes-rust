//! The store's `LISTEN` connection at start: opened before the reader
//! runs, or by a reader whose start was deferred; a failure to open it is
//! a warning. Go: the listen step of `sharedReader.startup` and `listen`
//! (`shared_reader.go`) at commit d9c89c7.

use std::sync::Arc;

use gotoes::Clock;
use tokio::sync::Notify;

use super::Store;
use crate::listener::{Failure, Lapse, Listener, Target};
use crate::{ConnectionSource, ListenFailure, ListenStage, Warning};

/// What wakes the reader, and the `LISTEN` connection if it opened.
#[derive(Debug)]
pub(super) struct Waking {
    pub(super) wake: Arc<Notify>,
    pub(super) listener: Option<Listener>,
}

impl<S: ConnectionSource, C: Clock + Clone + 'static> Store<S, C> {
    /// What the listener needs to wake the reader through `wake`, to report
    /// a lapse as a warning and to wait on the store's clock.
    pub(super) fn listen_target(&self, wake: Arc<Notify>) -> Target<C> {
        let warnings = self.parts.warnings.clone();
        let table = self.parts.table_name.clone();
        Target {
            connector: self.parts.connector.clone(),
            table_name: self.parts.table_name.clone(),
            wake,
            report: Arc::new(move |lapse, error| {
                let stage = match lapse {
                    Lapse::Lost => ListenStage::Lost,
                    Lapse::Reconnecting => ListenStage::Reconnecting,
                };
                warnings.warn(listen_warning(&table, stage, error));
            }),
            clock: self.parts.clock.clone(),
        }
    }

    /// Opens the `LISTEN` connection; one that cannot be opened is handed
    /// to the warning handler, and the reader wakes on its poll alone
    /// until it opens. Go: the listen step of `startup`.
    pub(super) async fn open_listener_at_start(&self) -> Waking {
        let wake = Arc::new(Notify::new());
        let listener = self.open_listener(Arc::clone(&wake)).await;
        Waking { wake, listener }
    }

    /// Opens the `LISTEN` connection that wakes the reader through `wake`;
    /// one that cannot be opened is handed to the warning handler as a
    /// failure at start.
    pub(super) async fn open_listener(&self, wake: Arc<Notify>) -> Option<Listener> {
        match Listener::open(self.listen_target(wake)).await {
            Ok(listener) => Some(listener),
            Err(error) => {
                let warning = listen_warning(&self.parts.table_name, ListenStage::AtStart, error);
                self.parts.warnings.warn(warning);
                None
            }
        }
    }
}

/// The warning of a listener's failure.
pub(super) fn listen_warning(
    table: &crate::TableName,
    stage: ListenStage,
    error: Failure,
) -> Warning {
    Warning::ListenFailed(ListenFailure {
        table: table.clone(),
        stage,
        error,
    })
}
