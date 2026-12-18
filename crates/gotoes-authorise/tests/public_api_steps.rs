//! Uses the per-event step of a filter/map and the write intent of an
//! append as the server crate and the authorised client do: only through
//! the crate's public items (founder decision 85, slice C4).

use std::fmt;

use gotoes::{EncodedPayload, Event, EventMetadata, EventParams};
use gotoes_authorise::{FilterMapError, WriteIntent, filter_map_event, filter_map_fn};
use serde_json::value::RawValue;

#[cfg(test)]
#[path = "support/ready.rs"]
mod ready;

use ready::ready;

/// A redaction service's failure, with the standard traits a caller's
/// error may have.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Unavailable(&'static str);

impl fmt::Display for Unavailable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "redaction service unavailable: {}", self.0)
    }
}

impl std::error::Error for Unavailable {}

fn quote(owner: &str, data: &str) -> Result<Event, serde_json::Error> {
    let stored = format!(
        r#"{{"metadata":{{"seq":3,"id":"quote-3","owner":"{owner}",
        "created":"2026-07-19T12:00:00Z","schema_type":"quote_received_v1",
        "aggregate_type":"delivery","aggregate_id":"delivery-1","namespace":"quotes",
        "origin":{{"actor":"carrier:north","agent":"quote-feed"}}}},"data":{data}}}"#
    );
    serde_json::from_str(&stored)
}

fn sendable<T: Send>(value: T) -> T {
    value
}

// Go: filterMapStream.apply (authorise/filter_map.go:83-98), through the
// public step: the data is the callback's, the metadata the event's.
#[test]
fn given_only_public_items_then_the_step_delivers_the_callbacks_data_with_the_events_metadata() {
    let redact = filter_map_fn(
        |carrier: &str, metadata: &EventMetadata, data: Box<RawValue>| {
            let own = metadata.owner == carrier;
            let shown = if own {
                Ok(Some(data))
            } else if metadata.owner == "carrier:east" {
                Ok(None)
            } else {
                RawValue::from_string(r#"{"price":null}"#.to_owned())
                    .map(Some)
                    .map_err(|_| Unavailable("unreachable"))
            };
            std::future::ready(shown)
        },
    );
    let own = quote("carrier:north", r#"{"price":"12.50"}"#).expect("a valid quote");
    let got = ready(sendable(filter_map_event(
        &redact,
        "carrier:north",
        own.clone(),
    )));
    let got = got.expect("the callback does not fail").expect("kept");
    assert_eq!(
        (got.metadata, got.data.get()),
        (own.metadata, r#"{"price":"12.50"}"#)
    );
    let other = quote("carrier:south", r#"{"price":"9.99"}"#).expect("a valid quote");
    let got = ready(filter_map_event(&redact, "carrier:north", other.clone()));
    let got = got.expect("the callback does not fail").expect("kept");
    assert_eq!(
        (got.metadata, got.data.get()),
        (other.metadata, r#"{"price":null}"#)
    );
    let left_out = ready(filter_map_event(
        &redact,
        "carrier:north",
        quote("carrier:east", "{}").expect("a valid quote"),
    ));
    assert_eq!(left_out.map(|event| event.is_none()), Ok(true));
}

// Go: filterMapStream.apply's `event filter/map failed: %w`
// (authorise/filter_map.go:89), through the public error.
#[test]
fn given_only_public_items_then_a_callbacks_failure_is_wrapped_and_can_be_taken_back() {
    let failing = filter_map_fn(|_: &str, _: &EventMetadata, _: Box<RawValue>| {
        std::future::ready(Err::<Option<Box<RawValue>>, _>(Unavailable("timed out")))
    });
    let failure: FilterMapError<Unavailable> = ready(filter_map_event(
        &failing,
        "carrier:north",
        quote("carrier:north", "{}").expect("a valid quote"),
    ))
    .expect_err("the callback fails");
    assert_eq!(
        failure.to_string(),
        "event filter/map failed: redaction service unavailable: timed out"
    );
    let source = std::error::Error::source(&failure).expect("the callback's error");
    assert_eq!(
        source.downcast_ref::<Unavailable>(),
        Some(&Unavailable("timed out"))
    );
    assert_eq!(
        format!("{failure:?}"),
        r#"FilterMapError(Unavailable("timed out"))"#
    );
    let copy = failure.clone();
    assert_eq!(copy, failure);
    assert_eq!(failure.into_inner(), Unavailable("timed out"));
}

/// What `filter_map_event` gives for `event` when its callback fails with
/// `error`.
fn outcome(error: Unavailable, event: Event) -> Result<Option<Event>, FilterMapError<Unavailable>> {
    let failing = filter_map_fn(move |_: &str, _: &EventMetadata, _: Box<RawValue>| {
        std::future::ready(Err::<Option<Box<RawValue>>, _>(error.clone()))
    });
    ready(filter_map_event(&failing, "carrier:north", event))
}

// No Go test: Go's error has no equality. Two failures are equal when
// their callbacks' errors are (adversary, slice C4, attempt 11).
#[test]
fn given_only_public_items_then_failures_with_different_callback_errors_are_not_equal() {
    let event = quote("carrier:north", "{}").expect("a valid quote");
    let failure = |error| outcome(error, event.clone()).expect_err("the callback fails");
    let timed_out = failure(Unavailable("timed out"));
    assert_eq!(timed_out, failure(Unavailable("timed out")));
    assert_ne!(timed_out, failure(Unavailable("refused")));
}

// Go: Client.AddEvent's intent (authorise/client.go:96-100), through the
// public constructor.
#[test]
fn given_only_public_items_then_an_intent_is_built_from_the_parameters() {
    let data = RawValue::from_string(r#"{"price":"12.50"}"#.to_owned()).expect("valid JSON");
    let params = EventParams::new(
        "delivery",
        "delivery-1",
        EncodedPayload::new("quote_received_v1", data, Vec::new()),
    )
    .with_owner("carrier:spoofed")
    .with_id("quote-1");
    let quotes = params.clone().with_namespace("quotes");
    let intent: WriteIntent = WriteIntent::from_params(&quotes);
    assert_eq!(
        intent,
        WriteIntent::new("delivery", "delivery-1").with_namespace("quotes")
    );
    assert_eq!(intent.schema_type, None);
    let mut empty = params.clone();
    empty.namespace = Some(String::new());
    assert_eq!(WriteIntent::from_params(&empty).namespace, None);
    assert_eq!(WriteIntent::from_params(&params).namespace, None);
}
