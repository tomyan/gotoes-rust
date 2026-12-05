//! Uses payload typing as an application and a store do: only through the
//! crate's public items, naming every field of the parameters, the key and
//! the prepared event, every variant of `PrepareCause` and `Decoded`, and
//! the crate error's three new variants. Every other test is inside the
//! crate and would still pass if an item here stopped being public.

use std::error::Error as _;

use gotoes::{
    BatchContext, DecodeError, Decoded, DrawMarkerError, ErasureConfig, Error, Event, EventKey,
    EventParams, EventSeqRef, Origin, Payload, PrepareCause, PrepareError, PreparedEvent,
    RegisterError, Registry, SeqRefMarker, StoreError, StoreErrorKind,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-12-04 09:30:00 UTC);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct QuoteRequested {
    carrier: String,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct QuoteReceived {
    request: EventSeqRef,
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct QuoteReceivedAgain {
    price: String,
}

impl Payload for QuoteReceivedAgain {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

#[derive(Debug, Clone, PartialEq)]
enum Quotes {
    Requested(QuoteRequested),
    Received(QuoteReceived),
    Again(QuoteReceivedAgain),
}

impl From<QuoteRequested> for Quotes {
    fn from(quote: QuoteRequested) -> Self {
        Self::Requested(quote)
    }
}

impl From<QuoteReceived> for Quotes {
    fn from(quote: QuoteReceived) -> Self {
        Self::Received(quote)
    }
}

impl From<QuoteReceivedAgain> for Quotes {
    fn from(quote: QuoteReceivedAgain) -> Self {
        Self::Again(quote)
    }
}

const MARKER: i64 = 1_234_567_890_123_456;

fn one_marker() -> impl FnMut() -> Result<i64, DrawMarkerError> {
    let mut drawn = false;
    move || {
        if drawn {
            return Err(DrawMarkerError::MarkerSourceRepeats);
        }
        drawn = true;
        Ok(MARKER)
    }
}

fn every_field() -> EventParams<QuoteReceived> {
    let payload = QuoteReceived {
        request: EventSeqRef::new(0),
        price: "12.50".to_owned(),
    };
    let mut params = EventParams::new("delivery", "delivery-1", payload)
        .with_owner("team:demo")
        .with_namespace("quotes")
        .with_id("quote-event-2")
        .with_erasure(ErasureConfig::at(datetime!(2027-01-01 00:00:00 UTC)))
        .with_origin(Origin {
            actor: "carrier:acme".to_owned(),
            agent: Some("agent:portal".to_owned()),
        });
    "delivery-2".clone_into(&mut params.aggregate_id);
    params
}

#[test]
fn given_parameters_built_with_every_setter_then_every_field_holds_its_value() {
    let EventParams {
        owner,
        namespace,
        aggregate_type,
        aggregate_id,
        payload,
        id,
        erasure,
        origin,
        ..
    } = every_field();
    assert_eq!(
        [owner, namespace, id],
        [
            Some("team:demo".to_owned()),
            Some("quotes".to_owned()),
            Some("quote-event-2".to_owned())
        ]
    );
    assert_eq!([aggregate_type, aggregate_id], ["delivery", "delivery-2"]);
    assert_eq!(payload.request.get(), 0);
    assert_eq!(
        erasure.and_then(|erasure| erasure.expires_at),
        Some(datetime!(2027-01-01 00:00:00 UTC))
    );
    assert_eq!(origin.actor, "carrier:acme");
}

#[test]
fn given_typed_parameters_with_every_field_when_prepared_then_every_field_of_the_event_is_set() {
    // When
    let prepared = PreparedEvent::prepare(
        1,
        every_field(),
        &mut BatchContext::new("default", NOW, one_marker()),
    )
    .expect("prepare");

    // Then: a struct literal names every field
    assert_eq!(
        prepared,
        PreparedEvent {
            key: EventKey {
                owner: "team:demo".to_owned(),
                namespace: "quotes".to_owned(),
                aggregate_type: "delivery".to_owned(),
                aggregate_id: "delivery-2".to_owned(),
                id: "quote-event-2".to_owned(),
            },
            schema_type: "quote_received_v1".to_owned(),
            data: r#"{"request":{"batch_index":1234567890123456},"price":"12.50"}"#.to_owned(),
            erasure_expires_at: Some(datetime!(2027-01-01 00:00:00 UTC)),
            origin: Origin {
                actor: "carrier:acme".to_owned(),
                agent: Some("agent:portal".to_owned()),
            },
            markers: vec![SeqRefMarker {
                marker: MARKER,
                batch_index: 0,
                start: 26,
                end: 42,
            }],
        }
    );
}

/// A description of each cause, reached by naming every variant.
fn cause_name(cause: &PrepareCause) -> &'static str {
    match cause {
        PrepareCause::ReservedKey(_) => "reserved key",
        PrepareCause::AggregateTypeRequired => "aggregate type",
        PrepareCause::AggregateIdRequired => "aggregate id",
        PrepareCause::IdTimeOutOfRange(_) => "id time",
        PrepareCause::IdRandom(_) => "id random",
        PrepareCause::Encode(_) => "encode",
        PrepareCause::BatchIndexOutOfBounds {
            batch_index: _,
            sequences: _,
        } => "out of bounds",
        PrepareCause::MarkerSource(_) => "marker source",
        PrepareCause::Markers(_) => "markers",
        PrepareCause::ExpiryOutOfRange(_) => "expiry",
        PrepareCause::MarkerRepeated { marker: _ } => "marker repeated",
        _ => "a cause this test does not name",
    }
}

fn prepare(
    position: usize,
    params: EventParams<QuoteRequested>,
    now: OffsetDateTime,
) -> Result<PreparedEvent, PrepareError> {
    PreparedEvent::prepare(
        position,
        params,
        &mut BatchContext::new("default", now, one_marker()),
    )
}

fn quote() -> QuoteRequested {
    QuoteRequested {
        carrier: "acme".to_owned(),
    }
}

type Refusal = (
    Result<PreparedEvent, PrepareError>,
    &'static str,
    StoreErrorKind,
);

/// A refusal at each of the positions 0 to 3, its cause's name and kind.
fn refusals() -> [Refusal; 4] {
    let reserved = EventParams::new("system", "x", quote()).with_namespace("system");
    let before_1970 = datetime!(1969-12-31 23:59:59 UTC);
    [
        (
            prepare(0, reserved, NOW),
            "reserved key",
            StoreErrorKind::ReservedKey,
        ),
        (
            prepare(1, EventParams::new("", "x", quote()), NOW),
            "aggregate type",
            StoreErrorKind::Other,
        ),
        (
            prepare(2, EventParams::new("delivery", "", quote()), NOW),
            "aggregate id",
            StoreErrorKind::Other,
        ),
        (
            prepare(3, EventParams::new("delivery", "x", quote()), before_1970),
            "id time",
            StoreErrorKind::Other,
        ),
    ]
}

#[test]
fn given_refused_parameters_when_prepared_then_each_refusal_is_a_store_error_with_its_position() {
    for (position, (refused, name, kind)) in refusals().into_iter().enumerate() {
        let error = refused.expect_err("refused");
        assert_eq!(
            (error.position(), cause_name(error.cause()), error.kind()),
            (position, name, kind)
        );
        let wrapped = Error::from(error.clone());
        assert_eq!(wrapped, Error::Prepare(error.clone()));
        assert_eq!(
            (wrapped.to_string(), wrapped.kind()),
            (error.to_string(), kind)
        );
    }
}

fn stored(seq: i64, schema_type: &str, data: &str) -> Result<Event, serde_json::Error> {
    serde_json::from_str(&format!(
        r#"{{"metadata":{{"seq":{seq},"id":"e","owner":"o","created":"2026-12-04T09:30:00Z","schema_type":"{schema_type}","aggregate_type":"delivery","aggregate_id":"d","namespace":"quotes","origin":{{"actor":"a"}}}},"data":{data}}}"#
    ))
}

/// What an application does with each event of a mixed stream.
fn describe(decoded: Decoded<Quotes>) -> String {
    match decoded {
        Decoded::Known(Event {
            metadata,
            data: Quotes::Requested(quote),
        }) => format!("{} requested from {}", metadata.seq, quote.carrier),
        Decoded::Known(Event {
            metadata,
            data: Quotes::Received(quote),
        }) => format!(
            "{} answers {:?} at {}",
            metadata.seq,
            quote.request.seq(),
            quote.price
        ),
        Decoded::Known(Event {
            data: Quotes::Again(_),
            ..
        }) => "refused type".to_owned(),
        Decoded::Unknown(event) => format!("{} kept as {}", event.metadata.seq, event.data.get()),
    }
}

#[test]
fn given_a_mixed_stream_when_decoded_then_each_event_is_its_type_or_as_stored() {
    // Given
    let mut registry = Registry::<Quotes>::new();
    registry.register::<QuoteRequested>().expect("register");
    registry.register::<QuoteReceived>().expect("register");
    let refused: RegisterError = registry
        .register::<QuoteReceivedAgain>()
        .expect_err("refused");
    assert_eq!(refused.schema_type(), "quote_received_v1");
    assert_eq!(Error::from(refused.clone()), Error::Register(refused));
    let stream = [
        stored(1, "quote_requested_v1", r#"{"carrier":"acme"}"#).expect("stored"),
        stored(
            2,
            "quote_received_v1",
            r#"{"request":{"batch_index":1},"price":"12.50"}"#,
        )
        .expect("stored"),
        stored(3, "quote_withdrawn_v1", r#"{"reason":"late"}"#).expect("stored"),
    ];

    // When
    let decoded: Vec<String> = stream
        .into_iter()
        .map(|event| describe(registry.decode(event).expect("decode")))
        .collect();

    // Then
    assert_eq!(
        decoded,
        [
            "1 requested from acme".to_owned(),
            format!("2 answers {:?} at 12.50", gotoes::Seq::try_from(1).ok()),
            r#"3 kept as {"reason":"late"}"#.to_owned(),
        ]
    );
}

#[test]
fn given_a_kept_payload_that_does_not_decode_when_decoded_borrowed_then_the_error_is_a_store_error()
{
    let mut registry = Registry::<Quotes>::new();
    registry.register::<QuoteRequested>().expect("register");
    let kept = stored(4, "quote_requested_v1", "{}").expect("stored");
    let error: DecodeError = registry
        .decode_borrowed(&kept.metadata, &kept.data)
        .expect_err("refused");
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(error.source().is_some());
    let wrapped = Error::from(error.clone());
    assert_eq!(wrapped, Error::Decode(error.clone()));
    assert_eq!(
        (wrapped.to_string(), error.seq().get(), error.schema_type()),
        (error.to_string(), 4, "quote_requested_v1")
    );
}

#[test]
fn given_a_registry_when_cloned_printed_and_defaulted_then_each_is_as_registered() {
    let mut registry = Registry::<Quotes>::new();
    registry.register::<QuoteRequested>().expect("register");
    assert_eq!(
        format!("{registry:?}"),
        r#"Registry { schema_types: ["quote_requested_v1"] }"#
    );
    assert!(registry.clone().contains("quote_requested_v1"));
    assert!(!Registry::<Quotes>::default().contains("quote_requested_v1"));
}
