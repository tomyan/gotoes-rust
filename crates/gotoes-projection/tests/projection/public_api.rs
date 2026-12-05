//! Uses the crate as an application does: only through its public items,
//! naming every field and every error variant, so that an item cannot stop
//! being public or change shape unseen. (Every module of this test crate
//! uses only public items; this one names them all.)

use std::convert::Infallible;
use std::num::NonZeroU32;
use std::sync::Arc;

use gotoes::{
    Event, EventKey, EventMetadata, Filter, Origin, Owners, Payload, Seq, StoreError,
    StoreErrorKind,
};
use gotoes_memorystore::MemoryStore;
use gotoes_projection::{
    Error, FastLoadError, Fold, FoldError, Loader, ProjectionScope, ReduceError, Reducer, Rollup,
    RollupState, ScopeError, WriteError, WriteResult, Writer, WriterConfig, WriterConfigError,
    rollup_id,
};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct QuoteCount(u32);

impl RollupState for QuoteCount {
    const ROLLUP_SCHEMA_TYPE: &'static str = "quote_count_rollup_v1";
}

#[derive(Debug, Clone)]
struct Counting;

impl Reducer for Counting {
    type State = QuoteCount;
    type Error = Infallible;

    fn initial(&self) -> QuoteCount {
        QuoteCount(0)
    }

    fn reduce(&self, count: &QuoteCount, _event: &Event) -> Result<QuoteCount, Infallible> {
        Ok(QuoteCount(count.0 + 1))
    }
}

fn quotes() -> Filter {
    Filter::default()
        .with_owners(Owners::Only(vec!["team:demo".to_owned()]))
        .with_namespace("quotes")
        .with_aggregate_type("delivery")
        .with_aggregate_ids(["delivery-1"])
        .with_schema_types(["quote_received_v1"])
}

#[test]
fn the_scope_type() {
    let scope = ProjectionScope::try_from(quotes()).expect("a scope");
    assert_eq!(
        (
            scope.owner(),
            scope.namespace(),
            scope.aggregate_type(),
            scope.aggregate_id()
        ),
        ("team:demo", "quotes", "delivery", "delivery-1")
    );
    assert_eq!(scope.source_schema_types(), ["quote_received_v1"]);
    assert_eq!(Filter::from(scope.clone()), *scope.filter());
}

#[test]
fn the_configuration_type() {
    let scope = ProjectionScope::try_from(quotes()).expect("a scope");
    let config = WriterConfig::new(
        "quote_count",
        NonZeroU32::MIN,
        scope.clone(),
        Origin::new("a"),
    )
    .expect("a configuration");
    assert_eq!(
        (
            config.projection(),
            config.version(),
            config.scope(),
            config.origin()
        ),
        ("quote_count", NonZeroU32::MIN, &scope, &Origin::new("a"))
    );
    assert_eq!(
        WriterConfig::new("", NonZeroU32::MIN, scope, Origin::new("a")),
        Err(WriterConfigError::EmptyProjection)
    );
}

#[test]
fn every_variant_of_the_crate_errors() {
    for error in [
        ScopeError::Owner,
        ScopeError::Namespace,
        ScopeError::AggregateType,
        ScopeError::AggregateId,
        ScopeError::NoSourceSchemaTypes,
        ScopeError::EmptySourceSchemaType,
    ] {
        let crate_error = Error::from(error);
        assert_eq!(crate_error, Error::Scope(error));
        assert_eq!(crate_error.to_string(), error.to_string());
    }
    for error in [
        WriterConfigError::EmptyProjection,
        WriterConfigError::EmptyOriginActor,
    ] {
        let crate_error = Error::from(error);
        assert_eq!(crate_error, Error::WriterConfig(error));
        assert_eq!(crate_error.to_string(), error.to_string());
        assert!(std::error::Error::source(&crate_error).is_none());
    }
}

#[test]
fn the_rollup_and_its_fields() {
    let seq = Seq::try_from(4).expect("a sequence");
    let rollup = Rollup {
        projection: "quote_count".to_owned(),
        version: NonZeroU32::MIN,
        through_seq: Some(seq),
        state: QuoteCount(3),
    };
    assert_eq!(
        <Rollup<QuoteCount> as Payload>::SCHEMA_TYPE,
        "quote_count_rollup_v1"
    );
    let result = WriteResult { seq, rollup };
    let WriteResult {
        seq: written,
        rollup:
            Rollup {
                projection,
                version,
                through_seq,
                state,
            },
    } = result;
    assert_eq!(
        (written, projection.as_str(), version, through_seq, state),
        (
            seq,
            "quote_count",
            NonZeroU32::MIN,
            Some(seq),
            QuoteCount(3)
        )
    );
    let id = rollup_id("quote_count", NonZeroU32::MIN, "team:demo", Some(seq));
    assert!(id.starts_with("rollup-"));
}

#[test]
fn every_variant_of_the_fold_errors() {
    let seq = Seq::try_from(2).expect("a sequence");
    let event = quote_event(seq);
    let reduce = Fold::new(Refusing).apply(&event).expect_err("refused");
    let ReduceError {
        seq: at, source, ..
    } = &reduce;
    assert_eq!((*at, source.kind()), (seq, StoreErrorKind::Other));

    let folds: [FoldError<gotoes::Error, gotoes::Error>; 2] = [
        FoldError::Stream(ScopeErrorless::refusal().into()),
        FoldError::Reduce(reduce.clone()),
    ];
    for fold in folds {
        let kind = match &fold {
            FoldError::Stream(error) => error.kind(),
            FoldError::Reduce(_) => StoreErrorKind::Other,
            _ => panic!("a variant this test does not name"),
        };
        assert_eq!(fold.kind(), kind);
        let write = WriteError::Fold(fold);
        assert!(matches!(write, WriteError::Fold(_) | WriteError::Store(_)));
    }
}

#[test]
fn every_variant_of_the_fast_load_error() {
    let seq = Seq::try_from(2).expect("a sequence");
    let loads: [FastLoadError<gotoes::Error>; 3] = [
        FastLoadError::ReadRollup(ScopeErrorless::refusal().into()),
        FastLoadError::DecodeRollup(Arc::new(
            serde_json::from_str::<u8>("x").expect_err("refused"),
        )),
        FastLoadError::RollupThroughSeq {
            through_seq: 2,
            seq,
        },
    ];
    for load in loads {
        match &load {
            FastLoadError::ReadRollup(_)
            | FastLoadError::DecodeRollup(_)
            | FastLoadError::RollupThroughSeq {
                through_seq: _,
                seq: _,
            } => assert_eq!(load.kind(), StoreErrorKind::Other),
            _ => panic!("a variant this test does not name"),
        }
    }
}

/// A reducer that refuses every event.
struct Refusing;

impl Reducer for Refusing {
    type State = ();
    type Error = gotoes::Error;

    fn initial(&self) {}

    fn reduce(&self, (): &(), _event: &Event) -> Result<(), gotoes::Error> {
        Err(ScopeErrorless::refusal().into())
    }
}

fn quote_event(seq: Seq) -> Event {
    let key = EventKey {
        owner: "team:demo".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: "quote-1".to_owned(),
    };
    let created = time::macros::datetime!(2026-12-05 09:30 UTC);
    let metadata =
        EventMetadata::new(seq, key, created, "quote_received_v1").with_origin(Origin::new("a"));
    let data = serde_json::value::RawValue::from_string("{}".to_owned()).expect("raw JSON");
    Event { metadata, data }
}

/// A `gotoes` error to hold in the generic errors.
struct ScopeErrorless;

impl ScopeErrorless {
    fn refusal() -> gotoes::SeqOutOfRange {
        Seq::try_from(0).expect_err("refused")
    }
}

#[tokio::test]
async fn a_fold_a_writer_and_a_loader() {
    let store = MemoryStore::new();
    store.start().expect("started");
    let scope = ProjectionScope::try_from(quotes()).expect("a scope");
    let config = WriterConfig::new(
        "quote_count",
        NonZeroU32::MIN,
        scope.clone(),
        Origin::new("a"),
    )
    .expect("a configuration");
    let writer = Writer::new(store.clone(), Counting, config.clone());
    assert_eq!(writer.config(), &config);
    let written = writer.write().await.expect("written");
    assert_eq!(written.rollup.state, QuoteCount(0));

    let mut loader: Loader<MemoryStore, Counting> = Loader::fast_load(&store, Counting, &scope)
        .await
        .expect("loaded");
    loader.next().await.expect("the rollup").expect("a state");
    assert_eq!((loader.state(), loader.position()), (&QuoteCount(0), None));

    let fold = Fold::new(Counting);
    assert_eq!((fold.state(), fold.position()), (&QuoteCount(0), None));
    assert_eq!(fold.clone().into_state(), QuoteCount(0));
    assert!(format!("{fold:?}").starts_with("Fold"));
    store.close();
}
