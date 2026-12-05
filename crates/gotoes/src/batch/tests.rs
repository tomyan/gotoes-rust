//! Tests of a batch: its events of different payload types, kept in
//! order, and prepared as Go's stores prepare `WorkflowEventBatch.Events`,
//! one `PrepareBatchEvent` per position (`memorystore/append.go:53`,
//! `postgresstore/append_statement.go:130`).

use serde::Serialize;
use time::OffsetDateTime;
use time::macros::datetime;

use super::EventBatch;
use crate::fixture_tests::TransitionCompleted;
use crate::{
    DrawMarkerError, EventParams, EventSeqRef, MIN_SEQ_REF_MARKER, Payload, PrepareCause,
    PrepareError, PreparedEvent, SeqRefMarkers,
};

const NOW: OffsetDateTime = datetime!(2026-12-05 10:15:00.5 UTC);

#[derive(Debug, Clone, PartialEq, Serialize)]
struct QuoteRequested {
    weight_grams: u32,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

fn request(id: &str) -> EventParams<QuoteRequested> {
    EventParams::new(
        "delivery",
        "delivery-1",
        QuoteRequested { weight_grams: 1200 },
    )
    .with_id(id)
}

fn transition(id: &str, refers_to: usize) -> EventParams<TransitionCompleted> {
    EventParams::new(
        "workflow",
        "workflow-1",
        TransitionCompleted {
            TransitionID: id.to_owned(),
            DomainEventSeq: EventSeqRef::new(refers_to),
        },
    )
    .with_id(id)
}

/// A marker source that counts up from the lowest marker, and counts its
/// draws in `draws`.
fn counting(draws: &mut i64) -> impl FnMut() -> Result<i64, DrawMarkerError> + '_ {
    move || {
        *draws += 1;
        Ok(MIN_SEQ_REF_MARKER + *draws)
    }
}

fn prepare_batch(batch: EventBatch, draws: &mut i64) -> Result<Vec<PreparedEvent>, PrepareError> {
    batch.prepare("shipper-1", NOW, &mut SeqRefMarkers::new(counting(draws)))
}

#[test]
fn given_events_of_two_payload_types_when_prepared_then_each_is_prepared_at_its_position_in_order()
{
    let mut batch = EventBatch::new();
    batch.push(request("request-1"));
    batch.push(transition("transition-1", 0));
    batch.push(request("request-2"));
    let mut batch_draws = 0;

    let prepared = prepare_batch(batch, &mut batch_draws).unwrap();

    let mut draws = 0;
    let mut markers = SeqRefMarkers::new(counting(&mut draws));
    let one_by_one = vec![
        PreparedEvent::prepare(0, request("request-1"), "shipper-1", NOW, &mut markers).unwrap(),
        PreparedEvent::prepare(
            1,
            transition("transition-1", 0),
            "shipper-1",
            NOW,
            &mut markers,
        )
        .unwrap(),
        PreparedEvent::prepare(2, request("request-2"), "shipper-1", NOW, &mut markers).unwrap(),
    ];
    assert_eq!(prepared, one_by_one);
    assert_eq!(batch_draws, 1);
    assert_eq!(prepared[1].schema_type, "transition_completed_v1");
    assert_eq!(prepared[1].markers[0].batch_index, 0);
    assert_eq!(prepared[0].key.owner, "shipper-1");
}

#[test]
fn given_a_refusal_at_one_position_when_prepared_then_it_names_that_position_and_prepares_nothing_after()
 {
    let mut batch = EventBatch::new();
    batch.push(request("request-1"));
    batch.push(EventParams::new(
        "",
        "delivery-1",
        QuoteRequested { weight_grams: 1 },
    ));
    batch.push(transition("transition-1", 0));
    let mut draws = 0;

    let refused = prepare_batch(batch, &mut draws).unwrap_err();

    assert_eq!(refused.position(), 1);
    assert!(matches!(
        refused.cause(),
        PrepareCause::AggregateTypeRequired
    ));
    assert_eq!(draws, 0, "the event after the refusal drew a marker");
}

#[test]
fn given_a_reference_to_its_own_position_when_prepared_then_the_position_is_the_events_in_the_batch()
 {
    let mut batch = EventBatch::new();
    batch.push(request("request-1"));
    batch.push(transition("transition-1", 1));
    let mut draws = 0;

    let refused = prepare_batch(batch, &mut draws).unwrap_err();

    assert_eq!(refused.position(), 1);
    assert!(matches!(
        refused.cause(),
        PrepareCause::BatchIndexOutOfBounds {
            batch_index: 1,
            sequences: 1
        }
    ));
}

#[test]
fn given_an_empty_batch_then_it_holds_nothing_and_prepares_to_nothing() {
    let batch = EventBatch::new();

    assert!(batch.is_empty());
    assert_eq!(batch.len(), 0);
    assert_eq!(format!("{batch:?}"), "[]");
    assert_eq!(prepare_batch(EventBatch::default(), &mut 0), Ok(Vec::new()));
}

#[test]
fn given_events_pushed_then_the_batch_counts_them_and_shows_their_schema_types_in_order() {
    let mut batch = EventBatch::new();
    batch.push(transition("transition-1", 0));
    batch.push(request("request-1"));

    assert!(!batch.is_empty());
    assert_eq!(batch.len(), 2);
    assert_eq!(
        format!("{batch:?}"),
        r#"["transition_completed_v1", "quote_requested_v1"]"#
    );
}

fn ids(prepared: &[PreparedEvent]) -> Vec<&str> {
    prepared.iter().map(|event| event.key.id.as_str()).collect()
}

#[test]
fn given_a_batch_from_one_event_an_iterator_or_an_extension_then_the_events_keep_their_order() {
    let one = EventBatch::from(request("only"));
    let collected: EventBatch = ["a", "b", "c"].into_iter().map(request).collect();
    let mut extended = EventBatch::from(transition("first", 0));
    extended.extend(["x", "y"].map(request));

    let one = prepare_batch(one, &mut 0).unwrap();
    let collected = prepare_batch(collected, &mut 0).unwrap();
    let extended = prepare_batch(extended, &mut 0).unwrap_err();

    assert_eq!(ids(&one), ["only"]);
    assert_eq!(ids(&collected), ["a", "b", "c"]);
    assert_eq!(
        extended.position(),
        0,
        "a reference at position 0 is refused"
    );

    let mut extended = EventBatch::from(request("first"));
    extended.extend(["x", "y"].map(request));
    assert_eq!(
        ids(&prepare_batch(extended, &mut 0).unwrap()),
        ["first", "x", "y"]
    );
}

#[test]
fn given_a_batch_then_it_can_be_sent_to_another_thread() {
    let mut batch = EventBatch::new();
    batch.push(request("request-1"));

    let len = std::thread::spawn(move || batch.len()).join().unwrap();

    assert_eq!(len, 1);
}
