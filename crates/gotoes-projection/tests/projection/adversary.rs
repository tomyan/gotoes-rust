//! Tests the first adversary review of slice D1 asked for
//! (`reviews/D1/adversary.md`, round 1): the loader's stream is live, the
//! writer writes its configured version, the configuration's checks in
//! Go's order, and a stored rollup's `state` must be present.

use std::convert::Infallible;
use std::num::NonZeroU32;

use gotoes::{Event, EventStore, Origin, Seq};
use gotoes_memorystore::MemoryStore;
use gotoes_projection::{
    FastLoadError, Loader, Reducer, RollupState, Writer, WriterConfig, WriterConfigError, rollup_id,
};
use serde::{Deserialize, Serialize};

use crate::counter::CounterReducer;
use crate::support::{
    append_counter_delta, counter_params, counter_scope, new_counter_loader, new_rollup_store,
    next_step,
};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Go's `FastLoad` opens a live stream (`Stream: true`): an event appended
/// after the stored ones have been read is delivered.
#[tokio::test]
async fn the_loader_delivers_an_event_appended_after_it_opened() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;
    next_step(&mut loader).await;

    store
        .add_event(counter_params("scope-a", "counter-a", "later", 5))
        .await
        .expect("appended");
    let state = next_step(&mut loader).await;

    assert!(state.online);
    assert_eq!((loader.state().total, loader.position()), (7, Some(seq(2))));
    store.close();
}

/// The rollup and its ID carry the configured version (Go: `Writer.Write`
/// and `RollupID`), so a new version is a new event, not a retry.
#[tokio::test]
async fn a_write_carries_the_configured_version() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    let two = NonZeroU32::new(2).expect("a version");
    let config = WriterConfig::new(
        "counter_projection",
        two,
        counter_scope("scope-a", "counter-a"),
        Origin::new("server:projection-runner"),
    )
    .expect("a configuration");
    let first = crate::support::new_counter_writer(&store, "scope-a", "counter-a", CounterReducer)
        .write()
        .await
        .expect("version 1 written");

    let written = Writer::new(store.clone(), CounterReducer, config)
        .write()
        .await
        .expect("version 2 written");

    assert_ne!(written.seq, first.seq);
    assert_eq!(written.rollup.version, two);
    let stored = store.event_by_seq(written.seq).await.expect("the rollup");
    assert_eq!(
        stored.metadata.id,
        rollup_id("counter_projection", two, "scope-a", Some(seq(1)))
    );
    let json: serde_json::Value = serde_json::from_str(stored.data.get()).expect("JSON");
    assert_eq!(json["version"], 2);
    store.close();
}

/// Go's `NewWriter` checks the projection, then the origin's actor.
#[test]
fn the_configuration_checks_the_projection_then_the_actor() {
    let config = |projection: &str, origin: Origin| {
        WriterConfig::new(
            projection,
            NonZeroU32::MIN,
            counter_scope("scope-a", "a"),
            origin,
        )
    };
    assert_eq!(
        config("p", Origin::default()),
        Err(WriterConfigError::EmptyOriginActor)
    );
    assert_eq!(
        config("", Origin::default()),
        Err(WriterConfigError::EmptyProjection)
    );
    assert!(config("p", Origin::new("a")).is_ok());
}

/// A state that may be absent from JSON, as an `Option` may.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct MaybeTotal(Option<i64>);

impl RollupState for MaybeTotal {
    const ROLLUP_SCHEMA_TYPE: &'static str = crate::counter::ROLLUP_SCHEMA;
}

struct MaybeReducer;

impl Reducer for MaybeReducer {
    type State = MaybeTotal;
    type Error = Infallible;

    fn initial(&self) -> MaybeTotal {
        MaybeTotal(None)
    }

    fn reduce(&self, state: &MaybeTotal, _event: &Event) -> Result<MaybeTotal, Infallible> {
        Ok(state.clone())
    }
}

/// The loader row: `state` must be present, even for a state type that
/// may be absent from JSON.
#[tokio::test]
async fn a_stored_rollup_without_its_state_is_refused() {
    let store: MemoryStore = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    let payload = serde_json::json!({"projection": "p", "version": 1, "through_sequence": 1});
    crate::errors::append_rollup_payload(&store, payload).await;

    let refused =
        Loader::fast_load(&store, MaybeReducer, &counter_scope("scope-a", "counter-a")).await;

    assert!(matches!(refused, Err(FastLoadError::DecodeRollup(_))));
    store.close();
}
