//! The sequence-reference encoding contract. Go:
//! `RunSeqRefEncodingContract`
//! (`internal/testutil/seq_ref_encoding_contract.go`); its random case is
//! in `seq_ref_random.rs`.

use gotoes::{
    EventBatch, EventParams, EventSeqRef, EventStore, IdempotencyConflictReason, Payload,
    QueryOptions, StoreError, StoreErrorDetail, StoreErrorKind,
};
use serde::Serialize;

use super::seq_ref_random::random_batch;
use super::support::{append, named, read_ids, same, same_ids, tail};
use crate::{ManualClock, StoreFactory};

/// Runs Go's sequence-reference encoding contract on stores from
/// `factory`: a reference the encoding shows is stored with the sequence
/// of the event it names, and an event repeated within a batch is compared
/// as written. Go: `testutil.RunSeqRefEncodingContract`.
///
/// Go's case of a marker's digits written in another field is not here: it
/// needs a store whose markers the test chooses, which no trait gives. Go
/// refuses a reference its encoding hides; here such a reference is not
/// one (founder decision 34), so those two cases are not here either.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error.
pub async fn assert_seq_ref_encoding<F: StoreFactory>(factory: &F) {
    shown(factory).await;
    embedded(factory).await;
    batch_retried(factory).await;
    repeat_kinds(factory).await;
    random_batch(factory).await;
}

/// Go's `SeqRefTarget`: the first event of each batch, the one referred to.
#[derive(Debug, Clone, Serialize)]
struct Target {
    note: String,
}

impl Payload for Target {
    const SCHEMA_TYPE: &'static str = "seq_ref_target_v1";
}

/// Go's `SeqRefShown`, `SeqRefNoted` and `SeqRefAny`: a reference, with a
/// note when there is one, or any JSON value in the reference's place.
#[derive(Debug, Clone, Serialize)]
struct Noted {
    #[serde(rename = "ref")]
    reference: Reference,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

impl Payload for Noted {
    const SCHEMA_TYPE: &'static str = "seq_ref_noted_v1";
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum Reference {
    To(EventSeqRef),
    Literal(serde_json::Value),
}

/// Go's `SeqRefEmbedded`: the reference's field beside the others.
#[derive(Debug, Clone, Serialize)]
struct Embedded {
    #[serde(flatten)]
    reference: EventSeqRef,
    note: String,
}

impl Payload for Embedded {
    const SCHEMA_TYPE: &'static str = "seq_ref_embedded_v1";
}

fn params<P: Payload>(payload: P) -> EventParams<P> {
    EventParams::new("item", "one", payload)
        .with_owner("seqref")
        .with_namespace("seqref")
}

fn to_first(note: Option<&str>) -> Noted {
    Noted {
        reference: Reference::To(EventSeqRef::new(0)),
        note: note.map(str::to_owned),
    }
}

/// Go's `seqRefBatch`: a target, then `second`.
fn batch<P: Payload + Send + 'static>(second: EventParams<P>) -> EventBatch {
    let mut batch = EventBatch::from(params(Target {
        note: "first".to_owned(),
    }));
    batch.push(second);
    batch
}

/// The data stored for the second event of `batch`, decoded, as Go
/// compares it (a store may write its JSON in another form), and the first
/// event's sequence. An earlier event is appended first, so that the sequence is
/// not the position.
async fn second_stored<S: EventStore>(store: &S, batch: EventBatch) -> (serde_json::Value, i64) {
    append(store, tail("earlier")).await;
    let seqs = store
        .add_event_batch(batch)
        .await
        .unwrap_or_else(|error| panic!("appending the batch: {error}"));
    same(&seqs.len(), &2, "the sequences of a batch of two");
    let stored = store
        .event_by_seq(seqs[1])
        .await
        .unwrap_or_else(|error| panic!("reading the second: {error}"));
    let data = serde_json::from_str(stored.data.get()).expect("the stored data is JSON");
    (data, seqs[0].get())
}

pub(super) async fn shown<F: StoreFactory>(factory: &F) {
    let name = "Given a batch whose second event shows its reference to the first when appended then it reads back with the first's sequence";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;

        let (stored, first) = second_stored(&store, batch(params(to_first(None)))).await;

        let want = serde_json::json!({"ref": {"batch_index": first}});
        same(&stored, &want, "the second event's data");
    })
    .await;
}

pub(super) async fn embedded<F: StoreFactory>(factory: &F) {
    let name = "Given a batch whose second event embeds its reference beside other fields when appended then it reads back with the first's sequence";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let second = Embedded {
            reference: EventSeqRef::new(0),
            note: "second".to_owned(),
        };

        let (stored, first) = second_stored(&store, batch(params(second))).await;

        let want = serde_json::json!({"batch_index": first, "note": "second"});
        same(&stored, &want, "the second event's data");
    })
    .await;
}

pub(super) async fn batch_retried<F: StoreFactory>(factory: &F) {
    let name = "Given a batch with a shown reference appended twice when the second append is classified then it is an identical retry, not a conflict";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let twice = || {
            let mut batch = EventBatch::from(
                params(Target {
                    note: "first".to_owned(),
                })
                .with_id("first"),
            );
            batch.push(params(to_first(None)).with_id("second"));
            batch
        };
        let seqs = store
            .add_event_batch(twice())
            .await
            .unwrap_or_else(|error| panic!("the first append: {error}"));

        let retry = store.add_event_batch(twice()).await;

        let refusal = retry
            .err()
            .unwrap_or_else(|| panic!("the retry was appended"));
        same(
            &refusal.kind(),
            &StoreErrorKind::EventAlreadyExists,
            "the retry's refusal",
        );
        same(
            &refusal.existing_seq(),
            &seqs.first().copied(),
            "the sequence the retry already exists at",
        );
    })
    .await;
}

/// What a batch repeating the referring event's key is refused as.
struct Repeat {
    name: &'static str,
    second: Noted,
    third: Noted,
    kind: StoreErrorKind,
    reason: Option<IdempotencyConflictReason>,
}

pub(super) async fn repeat_kinds<F: StoreFactory>(factory: &F) {
    let literal = |value| Noted {
        reference: Reference::Literal(value),
        note: None,
    };
    let repeats = [
        Repeat {
            name: "Given a batch that repeats a referencing event's key with the same payload when appended then it is a duplicate at sequence 0 on both stores, not a conflict",
            second: to_first(Some("same")),
            third: to_first(Some("same")),
            kind: StoreErrorKind::EventAlreadyExists,
            reason: None,
        },
        Repeat {
            name: "Given a batch that repeats a referencing event's key with a different payload when appended then it is a conflict on both stores",
            second: to_first(Some("one")),
            third: to_first(Some("two")),
            kind: StoreErrorKind::IdempotencyConflict,
            reason: Some(IdempotencyConflictReason::PayloadDiffers),
        },
        Repeat {
            name: "Given a batch that repeats a referencing event's key with a literal equal to the reference as written when appended then it is a duplicate at sequence 0 on both stores",
            second: to_first(None),
            third: literal(serde_json::json!({"batch_index": 0})),
            kind: StoreErrorKind::EventAlreadyExists,
            reason: None,
        },
        Repeat {
            name: "Given a batch that repeats a referencing event's key with a literal equal to the sequence it would take when appended then it is a conflict on both stores",
            second: to_first(None),
            third: literal(serde_json::json!({"batch_index": 1})),
            kind: StoreErrorKind::IdempotencyConflict,
            reason: Some(IdempotencyConflictReason::PayloadDiffers),
        },
    ];
    for repeat in repeats {
        repeated(factory, repeat).await;
    }
}

/// Go's `seqRefBatchWithRepeat`: a target, a second event that refers to
/// it (`repeat.second`), and `repeat.third` under the second's key.
async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
    named(repeat.name, async {
        let store = factory.store(ManualClock::default()).await;
        let mut batch = batch(params(repeat.second).with_id("repeated"));
        batch.push(params(repeat.third).with_id("repeated"));

        let refusal = store
            .add_event_batch(batch)
            .await
            .err()
            .unwrap_or_else(|| panic!("the batch was appended"));

        same(&refusal.kind(), &repeat.kind, "the refusal");
        same(
            &refusal.existing_seq(),
            &None,
            "the sequence of an event repeated within its batch",
        );
        let carried = match (refusal.detail(), repeat.reason) {
            (Some(StoreErrorDetail::EventAlreadyExists(error)), None) => Some((error.seq, None)),
            (Some(StoreErrorDetail::IdempotencyConflict(error)), Some(_)) => {
                Some((error.seq, Some(error.reason)))
            }
            _ => None,
        };
        same(
            &carried,
            &Some((None, repeat.reason)),
            "the refusal's detail",
        );
        same(
            &refusal.conflict_reason(),
            &repeat.reason,
            "the conflict's reason",
        );
        let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
        same_ids(&all, &[], "the events of the refused batch");
    })
    .await;
}
