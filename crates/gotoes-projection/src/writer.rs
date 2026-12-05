//! Rollups written for one projection scope. Go: `Writer` of `writer.go`.

mod config;
mod error;

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use futures_core::Stream;

use gotoes::{
    ConsistentSnapshotStore, EventParams, SnapshotError, StoreError, StoreErrorKind, StreamEvent,
};

use crate::{Fold, FoldError, Reducer, Rollup, RollupState, rollup_id};

pub use config::{WriterConfig, WriterConfigError};
pub use error::{WriteError, WriteResult};

/// Folds the source events of one projection scope and appends the
/// rollup. Go: `Writer`.
///
/// The store is held by value, because a writer appends at every
/// [`write`](Self::write) for as long as it lives; pass a store that is
/// cheap to clone, as `gotoes_memorystore::MemoryStore` is.
pub struct Writer<S, R> {
    store: S,
    reducer: Arc<R>,
    config: WriterConfig,
}

impl<S: ConsistentSnapshotStore, R: Reducer> Writer<S, R> {
    /// A writer of the rollups `config` describes, folded by `reducer`
    /// and appended to `store`. Go: `NewWriter`, whose checks are made
    /// when the configuration and its scope are made.
    #[must_use]
    pub fn new(store: S, reducer: R, config: WriterConfig) -> Self {
        Self {
            store,
            reducer: Arc::new(reducer),
            config,
        }
    }

    /// What the writer writes.
    #[must_use]
    pub const fn config(&self) -> &WriterConfig {
        &self.config
    }

    /// Folds the scope's source events up to the store's contiguous
    /// watermark, through the store's snapshot append, and appends the
    /// rollup with the ID [`rollup_id`] gives. Other appends may land while
    /// it folds, so the rollup records the last sequence it folded. An
    /// identical retry, which the store refuses as an existing event,
    /// returns the stored event's sequence and adds no event. Go:
    /// `Writer.Write`.
    ///
    /// # Errors
    ///
    /// [`WriteError::Fold`] when the snapshot stream or the reducer fails;
    /// [`WriteError::Store`] when the store refuses the append, including
    /// a refusal of an existing event that does not name its sequence.
    ///
    /// # Panics
    ///
    /// When the store returns a sequence without having called the
    /// builder it was given, which `ConsistentSnapshotStore` rules out.
    pub async fn write(&self) -> Result<WriteResult<R::State>, WriteError<S::Error, R::Error>>
    where
        R: Send + Sync,
        R::State: RollupState + Clone + Send + Sync + 'static,
        R::Error: Send,
    {
        let built = Arc::new(Mutex::new(None));
        let filters = vec![self.config.scope().filter().clone()];
        let builder = {
            let reducer = Arc::clone(&self.reducer);
            let config = self.config.clone();
            let built = Arc::clone(&built);
            // The builder and its future own what they use: a future that
            // borrows from `write`'s own is not proved `Send` when `write`'s
            // future is spawned.
            move |events| {
                build(
                    Arc::clone(&reducer),
                    config.clone(),
                    events,
                    Arc::clone(&built),
                )
            }
        };
        let appended = self
            .store
            .append_event_from_snapshot(filters, builder)
            .await;
        let seq = match appended {
            Ok(seq) => seq,
            Err(SnapshotError::Build(error)) => return Err(WriteError::Fold(error)),
            Err(SnapshotError::Store(error)) => existing(error)?,
        };
        let rollup = built.lock().unwrap_or_else(PoisonError::into_inner).take();
        #[expect(
            clippy::expect_used,
            reason = "the store appends only the event the builder returned, so a sequence means the builder ran"
        )]
        let rollup = rollup.expect("the store called the builder before it appended");
        Ok(WriteResult { seq, rollup })
    }
}

/// The rollup of the scope's events in `events`, kept in `built`, and the
/// parameters of its event.
async fn build<E, R>(
    reducer: Arc<R>,
    config: WriterConfig,
    events: impl Stream<Item = Result<StreamEvent, E>>,
    built: Arc<Mutex<Option<Rollup<R::State>>>>,
) -> Result<EventParams<Rollup<R::State>>, FoldError<E, R::Error>>
where
    R: Reducer,
    R::State: Clone,
{
    let mut fold = Fold::new(&*reducer);
    fold.apply_stream(events).await?;
    let scope = config.scope();
    let through_seq = fold.position();
    let rollup = Rollup {
        projection: config.projection().to_owned(),
        version: config.version(),
        through_seq,
        state: fold.into_state(),
    };
    *built.lock().unwrap_or_else(PoisonError::into_inner) = Some(rollup.clone());
    let id = rollup_id(
        config.projection(),
        config.version(),
        scope.owner(),
        through_seq,
    );
    Ok(
        EventParams::new(scope.aggregate_type(), scope.aggregate_id(), rollup)
            .with_owner(scope.owner())
            .with_namespace(scope.namespace())
            .with_id(id)
            .with_origin(config.origin().clone()),
    )
}

/// The sequence of the existing event `error` reports, or `error` itself
/// when it reports none. Go: the `IsEventAlreadyExists` branch of
/// `Writer.Write`.
fn existing<E: StoreError, R>(error: E) -> Result<gotoes::Seq, WriteError<E, R>> {
    match error.existing_seq() {
        Some(seq) if error.kind() == StoreErrorKind::EventAlreadyExists => Ok(seq),
        _ => Err(WriteError::Store(error)),
    }
}

impl<S: fmt::Debug, R: fmt::Debug> fmt::Debug for Writer<S, R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Writer")
            .field("store", &self.store)
            .field("reducer", &self.reducer)
            .field("config", &self.config)
            .finish()
    }
}
