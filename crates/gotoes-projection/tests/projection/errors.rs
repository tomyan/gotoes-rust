//! What Go's tests do not reach: each error of a write and of a fast load,
//! the loader's steps after an error and after its stream ends, and the
//! rollup event's payload when the store refuses a duplicate without its
//! sequence; the configuration's checks in Go's order, and the refusal of
//! a stored rollup without its `state`. Go's behaviour is in
//! `projection/loader.go` and `writer.go` at d9c89c7.

use std::convert::Infallible;
use std::error::Error as _;
use std::num::NonZeroU32;

use gotoes::{Event, Origin, Payload, StoreError, StoreErrorKind, StreamEvent, StreamState};
use gotoes_memorystore::MemoryStore;
use gotoes_projection::{
    FastLoadError, FoldError, Loader, Reducer, RollupState, WriteError, WriterConfig,
    WriterConfigError,
};
use serde::{Deserialize, Serialize};

use crate::counter::{CounterReducer, ROLLUP_SCHEMA, counter_event};
use crate::scripted::{ScriptedError, ScriptedStore, ending};
use crate::support::{
    append_counter_delta, counter_scope, new_counter_loader, new_counter_writer, new_rollup_store,
    next_step, seq,
};

fn event(sequence: i64, change: i64) -> StreamEvent {
    StreamEvent {
        event: counter_event(sequence, change),
        state: StreamState::default().with_online(true),
    }
}

fn closed() -> ScriptedError {
    ScriptedError {
        kind: StoreErrorKind::StreamClosed,
        seq: None,
    }
}

#[tokio::test]
async fn the_loader_returns_none_after_its_stream_ends_without_polling_it() {
    let store = ScriptedStore::new(vec![ending(vec![]), ending(vec![Ok(event(1, 2))])], None);
    let mut loader = Loader::fast_load(&store, CounterReducer, &counter_scope("scope-a", "a"))
        .await
        .expect("fast loaded");

    assert!(loader.next().await.expect("a step").is_ok());
    assert!(loader.next().await.is_none());
    assert!(loader.next().await.is_none());
    assert_eq!(loader.state().total, 2);
    assert_eq!(loader.position(), Some(seq(1)));
}

#[tokio::test]
async fn a_loader_error_leaves_the_state_and_reading_goes_on() {
    let live = ending(vec![Ok(event(1, 2)), Err(closed()), Ok(event(2, 3))]);
    let store = ScriptedStore::new(vec![ending(vec![]), live], None);
    let mut loader = Loader::fast_load(&store, CounterReducer, &counter_scope("scope-a", "a"))
        .await
        .expect("fast loaded");

    loader
        .next()
        .await
        .expect("a step")
        .expect("the first event");
    let error = loader.next().await.expect("a step").expect_err("the error");
    assert_eq!(error, FoldError::Stream(closed()));
    assert_eq!(
        error.to_string(),
        "read event stream: scripted stream_closed"
    );
    assert_eq!(error.kind(), StoreErrorKind::StreamClosed);
    assert_eq!((loader.state().total, loader.position()), (2, Some(seq(1))));
    loader
        .next()
        .await
        .expect("a step")
        .expect("the second event");
    assert_eq!((loader.state().total, loader.position()), (5, Some(seq(2))));
}

#[tokio::test]
async fn a_failed_read_of_the_latest_rollup_is_refused_with_gos_text() {
    let store = ScriptedStore::new(vec![ending(vec![Err(closed())])], None);
    let refused = Loader::fast_load(&store, CounterReducer, &counter_scope("scope-a", "a")).await;
    let Err(error) = refused else {
        panic!("loaded");
    };
    assert!(matches!(&error, FastLoadError::ReadRollup(held) if *held == closed()));
    assert_eq!(
        error.to_string(),
        "read latest rollup: scripted stream_closed"
    );
    assert_eq!(error.kind(), StoreErrorKind::StreamClosed);
    assert!(error.source().is_some());
}

/// A rollup event's payload written as the test gives it.
#[derive(Serialize)]
#[serde(transparent)]
struct StoredRollup(serde_json::Value);

impl Payload for StoredRollup {
    const SCHEMA_TYPE: &'static str = ROLLUP_SCHEMA;
}

/// A store with two counter events and then a rollup event holding
/// `payload`, at sequence 3.
async fn store_with_rollup(payload: serde_json::Value) -> gotoes_memorystore::MemoryStore {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    append_counter_delta(&store, "scope-a", "counter-a", "source-2", 3).await;
    append_rollup_payload(&store, payload).await;
    store
}

/// Appends a rollup event of scope-a's counter-a holding `payload`.
pub async fn append_rollup_payload(
    store: &gotoes_memorystore::MemoryStore,
    payload: serde_json::Value,
) {
    let params = gotoes::EventParams::new("counter", "counter-a", StoredRollup(payload))
        .with_owner("scope-a")
        .with_namespace("projection-tests");
    gotoes::EventStore::add_event(store, params)
        .await
        .expect("appended");
}

async fn fast_load_error(payload: serde_json::Value) -> FastLoadError<gotoes_memorystore::Error> {
    let store = store_with_rollup(payload).await;
    let scope = counter_scope("scope-a", "counter-a");
    let refused = Loader::fast_load(&store, CounterReducer, &scope).await;
    store.close();
    match refused {
        Ok(_) => panic!("loaded"),
        Err(error) => error,
    }
}

fn rollup(through: i64, state: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({"projection": "p", "version": 1, "through_sequence": through, "state": state})
}

fn counter(total: i64) -> serde_json::Value {
    serde_json::json!({"total": total, "applied": 1, "sequences": [1]})
}

#[tokio::test]
async fn a_rollup_through_its_own_sequence_or_below_zero_is_refused() {
    for through in [-1, 3, 4, i64::MAX] {
        let error = fast_load_error(rollup(through, &counter(2))).await;
        assert!(
            matches!(error, FastLoadError::RollupThroughSeq { through_seq, seq: at }
                if through_seq == through && at == seq(3)),
            "{through}: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            "rollup through sequence must precede its event sequence"
        );
        assert_eq!(error.kind(), StoreErrorKind::Other);
        assert!(error.source().is_none());
    }
}

#[tokio::test]
async fn a_rollup_of_another_state_type_is_refused() {
    let payloads = [
        serde_json::json!({"wrong": 1}),
        serde_json::json!(["p", 1, 1, counter(1)]),
        rollup(1, &serde_json::json!("not a counter")),
        serde_json::json!({"projection": "p", "version": 1, "through_sequence": 1}),
        serde_json::json!({"projection": "p", "version": null, "through_sequence": 1, "state": counter(1)}),
        serde_json::json!({"projection": "p", "version": 1, "through_sequence": 1.5, "state": counter(1)}),
    ];
    for payload in payloads {
        let error = fast_load_error(payload.clone()).await;
        assert!(matches!(error, FastLoadError::DecodeRollup(_)), "{payload}");
        assert_eq!(
            error.to_string(),
            "rollup event payload has the wrong projection state type"
        );
        assert!(error.source().is_some());
        assert_eq!(error.kind(), StoreErrorKind::Other);
    }
}

#[tokio::test]
async fn a_rollup_is_loaded_with_any_version_and_through_zero_or_below_its_sequence() {
    let cases = [
        (0, 0, None),
        (-5, 1, Some(seq(1))),
        (i64::MAX, 2, Some(seq(2))),
    ];
    for (version, through, want_position) in cases {
        let payload = serde_json::json!({
            "projection": "p", "version": version, "through_sequence": through, "state": counter(40),
        });
        let store = store_with_rollup(payload).await;
        let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;
        let boundary = next_step(&mut loader).await;
        assert_eq!(boundary.position.seq, want_position, "version {version}");
        assert_eq!(
            boundary,
            StreamState::default().with_position(boundary.position)
        );
        assert_eq!(
            (loader.state().total, loader.position()),
            (40, want_position)
        );
        store.close();
    }
}

#[tokio::test]
async fn a_duplicate_without_its_sequence_is_the_stores_error() {
    let duplicate = ScriptedError {
        kind: StoreErrorKind::EventAlreadyExists,
        seq: None,
    };
    let store = ScriptedStore::new(vec![ending(vec![Ok(event(1, 2))])], Some(duplicate.clone()));
    let writer = gotoes_projection::Writer::new(store, CounterReducer, writer_config());

    let error = writer.write().await.expect_err("refused");

    assert_eq!(error, WriteError::Store(duplicate));
    assert_eq!(
        error.to_string(),
        "append projection rollup: scripted event_already_exists"
    );
    assert_eq!(error.kind(), StoreErrorKind::EventAlreadyExists);
    assert_eq!(error.existing_seq(), None);
}

#[tokio::test]
async fn a_duplicate_with_its_sequence_is_a_write_at_that_sequence() {
    let duplicate = ScriptedError {
        kind: StoreErrorKind::EventAlreadyExists,
        seq: Some(seq(9)),
    };
    let store = ScriptedStore::new(vec![ending(vec![Ok(event(1, 2))])], Some(duplicate));
    let writer = gotoes_projection::Writer::new(store, CounterReducer, writer_config());

    let written = writer.write().await.expect("written");

    assert_eq!(written.seq, seq(9));
    assert_eq!(written.rollup.state.total, 2);
    assert_eq!(written.rollup.through_seq, Some(seq(1)));
}

#[tokio::test]
async fn another_refusal_and_a_fold_error_are_write_errors() {
    let conflict = ScriptedError {
        kind: StoreErrorKind::IdempotencyConflict,
        seq: Some(seq(9)),
    };
    let store = ScriptedStore::new(vec![ending(vec![])], Some(conflict.clone()));
    let writer = gotoes_projection::Writer::new(store, CounterReducer, writer_config());
    let refused = writer.write().await.expect_err("refused");
    assert_eq!(refused, WriteError::Store(conflict));
    assert_eq!(refused.existing_seq(), Some(seq(9)));
    assert!(refused.source().is_some());

    let store = ScriptedStore::new(vec![ending(vec![Err(closed())])], None);
    let writer = gotoes_projection::Writer::new(store, CounterReducer, writer_config());
    let failed = writer.write().await.expect_err("failed");
    assert_eq!(failed, WriteError::Fold(FoldError::Stream(closed())));
    assert_eq!(
        failed.to_string(),
        "append projection rollup: read event stream: scripted stream_closed"
    );
    assert_eq!(failed.kind(), StoreErrorKind::StreamClosed);
}

#[tokio::test]
async fn an_empty_scope_writes_a_rollup_through_no_sequence() {
    let store = new_rollup_store();
    let writer = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer);
    let written = writer.write().await.expect("written");
    assert_eq!(written.rollup.through_seq, None);
    assert_eq!(written.seq, seq(1));
    let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;
    assert_eq!(next_step(&mut loader).await.position.seq, None);
    store.close();
}

fn writer_config() -> gotoes_projection::WriterConfig {
    gotoes_projection::WriterConfig::new(
        "counter_projection",
        std::num::NonZeroU32::MIN,
        counter_scope("scope-a", "counter-a"),
        gotoes::Origin::new("server:projection-runner"),
    )
    .expect("a configuration")
}

/// Asked for by the first adversary review of slice D1
/// (`reviews/D1/adversary.md`, round 1).
///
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

/// Asked for by the first adversary review of slice D1
/// (`reviews/D1/adversary.md`, round 1).
///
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
