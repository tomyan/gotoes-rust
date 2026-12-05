//! The standard traits of the public types: `Debug` of the writer and the
//! loader, the texts of the configuration errors, and the source and
//! existing sequence the generic errors pass on.

use std::error::Error as _;

use gotoes::{Seq, StoreError, StoreErrorKind};
use gotoes_projection::{FastLoadError, Fold, FoldError, Loader, WriterConfigError};

use crate::counter::{CounterReducer, Refused, counter_event};
use crate::scripted::{ScriptedError, ScriptedStore, ending};
use crate::support::{counter_scope, new_counter_writer, new_rollup_store};

fn duplicate_at(value: i64) -> ScriptedError {
    ScriptedError {
        kind: StoreErrorKind::EventAlreadyExists,
        seq: Some(Seq::try_from(value).expect("a sequence")),
    }
}

#[test]
fn the_configuration_errors_have_gos_texts() {
    assert_eq!(
        WriterConfigError::EmptyProjection.to_string(),
        "projection is required"
    );
    assert_eq!(
        WriterConfigError::EmptyOriginActor.to_string(),
        "server projection origin actor is required"
    );
}

#[tokio::test]
async fn the_writer_and_the_loader_show_their_parts() {
    let store = new_rollup_store();
    let writer = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer);
    let shown = format!("{writer:?}");
    assert!(shown.starts_with("Writer {"), "{shown}");
    assert!(shown.contains("CounterReducer") && shown.contains("counter_projection"));
    store.close();

    let scripted = ScriptedStore::new(vec![ending(vec![]), ending(vec![])], None);
    let loader = Loader::fast_load(&scripted, CounterReducer, &counter_scope("scope-a", "a"))
        .await
        .expect("fast loaded");
    let shown = format!("{loader:?}");
    assert!(shown.starts_with("Loader {"), "{shown}");
    assert!(shown.contains("CounterReducer") && shown.contains("ended: false"));
}

#[test]
fn a_reducer_error_is_the_source_of_its_fold_error() {
    let mut fold = Fold::new(crate::fold_refusing::Refusing);
    let reduce = fold.apply(&counter_event(4, 1)).expect_err("refused");
    let source = reduce.source().expect("a source");
    assert_eq!(source.to_string(), "refused");
    let folded: FoldError<ScriptedError, Refused> = FoldError::Reduce(reduce);
    assert_eq!(folded.source().expect("a source").to_string(), "refused");
    assert_eq!(folded.existing_seq(), None);
}

#[test]
fn a_stream_error_passes_on_its_source_and_sequence() {
    let error: FoldError<ScriptedError, Refused> = FoldError::Stream(duplicate_at(7));
    assert_eq!(
        error.source().expect("a source").to_string(),
        "scripted event_already_exists"
    );
    assert_eq!(error.existing_seq(), Some(Seq::try_from(7).expect("seq")));

    let load = FastLoadError::ReadRollup(duplicate_at(8));
    assert_eq!(load.existing_seq(), Some(Seq::try_from(8).expect("seq")));
    assert_eq!(load.kind(), StoreErrorKind::EventAlreadyExists);
}
