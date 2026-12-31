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
    BatchContext, DrawMarkerError, ErasureConfig, EventParams, EventSeqRef, MIN_SEQ_REF_MARKER,
    Payload, PrepareCause, PrepareError, PreparedEvent,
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
    let mut context = BatchContext::new("shipper-1", NOW, counting(draws));
    batch.prepare(&mut context).collect()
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
    let mut context = BatchContext::new("shipper-1", NOW, counting(&mut draws));
    let one_by_one = vec![
        PreparedEvent::prepare(0, request("request-1"), &mut context).unwrap(),
        PreparedEvent::prepare(1, transition("transition-1", 0), &mut context).unwrap(),
        PreparedEvent::prepare(2, request("request-2"), &mut context).unwrap(),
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

#[test]
fn given_a_batch_when_prepared_then_each_event_is_prepared_only_when_the_iterator_reaches_it() {
    let mut batch = EventBatch::new();
    batch.push(request("request-1"));
    batch.push(transition("transition-1", 0));
    batch.push(transition("transition-2", 0));
    let mut draws = 0;
    let mut context = BatchContext::new("shipper-1", NOW, counting(&mut draws));

    let mut prepared = batch.prepare(&mut context);
    let first = prepared.next();
    let second = prepared.next();
    drop(prepared);
    drop(context);

    assert_eq!(
        first.map(|event| event.map(|event| event.key.id)),
        Some(Ok("request-1".to_owned()))
    );
    assert_eq!(
        second.map(|event| event.map(|event| event.key.id)),
        Some(Ok("transition-1".to_owned()))
    );
    assert_eq!(
        draws, 1,
        "the third event was prepared before it was asked for"
    );
}

#[test]
fn given_a_refusal_when_the_iterator_is_advanced_past_it_then_it_has_ended() {
    let mut batch = EventBatch::new();
    batch.push(EventParams::new(
        "delivery",
        "",
        QuoteRequested { weight_grams: 1 },
    ));
    batch.push(request("request-1"));
    let mut draws = 0;
    let mut context = BatchContext::new("shipper-1", NOW, counting(&mut draws));

    let items: Vec<_> = batch.prepare(&mut context).collect();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].as_ref().map_err(PrepareError::position), Err(0));
    assert!(matches!(
        items[0].as_ref().map_err(PrepareError::cause),
        Err(PrepareCause::AggregateIdRequired)
    ));
}

/// Parameters with every optional value set to something other than its
/// default.
fn fully_given(id: &str) -> EventParams<QuoteRequested> {
    let expiry = crate::ErasureConfig {
        expires_at: Some(datetime!(2027-01-01 12:00 +1)),
    };
    request(id)
        .with_owner("team:quotes")
        .with_namespace("carriers")
        .with_erasure(expiry)
        .with_origin(crate::Origin::new("carrier:acme").with_agent("quote-bot"))
}

#[test]
fn given_events_with_every_optional_value_when_prepared_in_a_batch_then_each_value_is_kept() {
    let mut batch = EventBatch::new();
    batch.push(request("request-1"));
    batch.push(fully_given("request-2"));

    let prepared = prepare_batch(batch, &mut 0).unwrap();

    let mut draws = 0;
    let mut context = BatchContext::new("shipper-1", NOW, counting(&mut draws));
    let alone = PreparedEvent::prepare(1, fully_given("request-2"), &mut context).unwrap();
    assert_eq!(prepared[1], alone);
    assert_eq!(prepared[1].key.owner, "team:quotes");
    assert_eq!(prepared[1].key.namespace, "carriers");
    assert_eq!(
        prepared[1].erasure_expires_at,
        Some(datetime!(2027-01-01 11:00 UTC))
    );
    assert_eq!(prepared[1].origin.actor, "carrier:acme");
    assert_eq!(prepared[1].origin.agent.as_deref(), Some("quote-bot"));
}

// Not in Go: the earliest erasure time a store reads before it prepares
// the batch (the Durable Object store's alarm, slice DO2).
#[test]
fn given_events_with_and_without_erasure_times_then_the_earliest_expiry_is_the_earliest_time() {
    let mut batch = EventBatch::new();
    assert_eq!(batch.earliest_expiry(), None);
    batch.push(request("quote-1"));
    batch.push(request("quote-2").with_erasure(ErasureConfig::default()));
    assert_eq!(batch.earliest_expiry(), None);

    batch.push(request("quote-3").with_erasure(ErasureConfig::at(datetime!(2027-03-04 0:00 UTC))));
    batch.push(
        transition("transition-1", 0)
            .with_erasure(ErasureConfig::at(datetime!(2027-03-03 0:00 UTC))),
    );
    batch.push(request("quote-4").with_erasure(ErasureConfig::at(datetime!(2027-03-05 0:00 UTC))));

    assert_eq!(
        batch.earliest_expiry(),
        Some(datetime!(2027-03-03 0:00 UTC))
    );
}
