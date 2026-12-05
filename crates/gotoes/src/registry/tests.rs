//! Tests of the registry. Ported from Go's `internal/registry`
//! (`registry_test.go`, `registry_error_test.go`), `DecodeStored` and
//! `DecodeCopy` (`decode_stored.go`, whose Go tests are the stores'), and
//! the `AssertEventType` cases of `assert_test.go` and
//! `internal/event/event_test.go` that have a Rust form.

use std::collections::BTreeMap;
use std::error::Error as _;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::{Decoded, Registry};
use crate::error::{StoreError, StoreErrorKind};
use crate::{Event, Payload, Seq};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct OrderPlaced {
    symbol: String,
    quantity: f64,
    price: f64,
}

impl Payload for OrderPlaced {
    const SCHEMA_TYPE: &'static str = "order.placed";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct MarketDataReceived {
    symbol: String,
    bid: f64,
    ask: f64,
}

impl Payload for MarketDataReceived {
    const SCHEMA_TYPE: &'static str = "market.data";
}

/// A second type under `order.placed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct OrderPlacedAgain {
    symbol: String,
}

impl Payload for OrderPlacedAgain {
    const SCHEMA_TYPE: &'static str = "order.placed";
}

#[derive(Debug, Clone, PartialEq)]
enum Trading {
    Order(OrderPlaced),
    Market(MarketDataReceived),
    Again(OrderPlacedAgain),
}

impl From<OrderPlaced> for Trading {
    fn from(order: OrderPlaced) -> Self {
        Self::Order(order)
    }
}

impl From<MarketDataReceived> for Trading {
    fn from(data: MarketDataReceived) -> Self {
        Self::Market(data)
    }
}

impl From<OrderPlacedAgain> for Trading {
    fn from(order: OrderPlacedAgain) -> Self {
        Self::Again(order)
    }
}

fn registry() -> Registry<Trading> {
    let mut registry = Registry::new();
    registry.register::<OrderPlaced>().expect("register");
    registry.register::<MarketDataReceived>().expect("register");
    registry
}

/// A stored event of `schema_type` at sequence 7 holding `data`.
fn stored(schema_type: &str, data: &str) -> Event {
    let text = format!(
        r#"{{"metadata":{{"seq":7,"id":"event-7","owner":"team:demo","created":"2026-12-04T09:30:00Z","schema_type":"{schema_type}","aggregate_type":"order","aggregate_id":"order-123","namespace":"trading","origin":{{"actor":"user:1"}}}},"data":{data}}}"#
    );
    serde_json::from_str(&text).expect("a stored event")
}

const ORDER: &str = r#"{"symbol":"BTCUSD","quantity":1.5,"price":45000.0}"#;

fn order() -> OrderPlaced {
    OrderPlaced {
        symbol: "BTCUSD".to_owned(),
        quantity: 1.5,
        price: 45000.0,
    }
}

fn known(decoded: Decoded<Trading>) -> Event<Trading> {
    match decoded {
        Decoded::Known(event) => event,
        Decoded::Unknown(event) => panic!("want a known event, got {event:?}"),
    }
}

fn unknown(decoded: Decoded<Trading>) -> Event {
    match decoded {
        Decoded::Unknown(event) => event,
        Decoded::Known(event) => panic!("want an unknown event, got {event:?}"),
    }
}

// Go: TestTypeRegistry_Register.
#[test]
fn given_two_registered_types_when_asked_then_each_is_known_and_another_is_not() {
    let registry = registry();
    assert!(registry.contains("order.placed"));
    assert!(registry.contains("market.data"));
    assert!(!registry.contains("unknown.type"));
    assert!(!registry.contains("Order.Placed"));
}

// Go: TestTypeRegistry_CreateInstance, its unknown schema type; the rest
// has no Rust form (MAPPING.md).
#[test]
fn given_an_empty_registry_when_asked_then_nothing_is_known() {
    let registry = Registry::<Trading>::new();
    assert!(!registry.contains("order.placed"));
    assert!(!Registry::<Trading>::default().contains("order.placed"));
}

// Go: TestTypeRegistry_UnmarshalEvent, and the successful assertion of
// TestEvent_TypeSafety (internal/event/event_test.go).
#[test]
fn given_a_registered_schema_type_when_decoded_then_the_payload_is_its_type() {
    // When
    let event = known(
        registry()
            .decode(stored("order.placed", ORDER))
            .expect("decode"),
    );

    // Then
    assert_eq!(event.data, Trading::Order(order()));
    assert_eq!(event.metadata.seq, Seq::try_from(7).expect("a sequence"));
    assert_eq!(event.metadata.schema_type, "order.placed");
}

// Go: TestGetConfiguredRegistry.
#[test]
fn given_two_registries_when_one_registers_a_type_then_the_other_does_not_know_it() {
    let mut first = Registry::<Trading>::new();
    let second = Registry::<Trading>::new();
    first.register::<OrderPlaced>().expect("register");
    assert!(first.contains("order.placed"));
    assert!(!second.contains("order.placed"));
    assert!(!Registry::<Trading>::new().contains("order.placed"));
}

// Go: TestTypeRegistry_WithSchemas, and TestAssertEventType's "successful
// type assertion": the match takes the assertion's place.
#[test]
fn given_a_stored_event_when_decoded_and_matched_then_its_type_is_the_one_registered() {
    let event = known(
        registry()
            .decode(stored("order.placed", ORDER))
            .expect("decode"),
    );
    let Trading::Order(placed) = event.data else {
        panic!("want an order, got {:?}", event.data);
    };
    assert_eq!(placed.symbol, "BTCUSD");
    assert!((placed.quantity - 1.5).abs() < f64::EPSILON);
    assert_eq!(event.metadata.aggregate_id, "order-123");
}

// Go: TestAssertEventType's "failed type assertion - wrong type", and the
// failed assertion of TestEvent_TypeSafety (internal/event/event_test.go).
#[test]
fn given_an_event_of_another_type_when_matched_then_it_is_not_the_type_asked_for() {
    let event = known(
        registry()
            .decode(stored(
                "market.data",
                r#"{"symbol":"BTCUSD","bid":1.0,"ask":2.0}"#,
            ))
            .expect("decode"),
    );
    assert!(!matches!(event.data, Trading::Order(_)), "{:?}", event.data);
    assert!(matches!(event.data, Trading::Market(_)));
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct BatchOrder {
    orders: Vec<OrderPlaced>,
    bids: BTreeMap<String, f64>,
    asks: BTreeMap<String, f64>,
}

impl Payload for BatchOrder {
    const SCHEMA_TYPE: &'static str = "batch_order_v1";
}

// Go: TestAssertEventType's "slice types" and "map types".
#[test]
fn given_a_payload_holding_a_list_and_a_map_when_decoded_then_both_are_held() {
    // Given
    let mut registry = Registry::<BatchOrder>::new();
    registry.register::<BatchOrder>().expect("register");
    let data = r#"{"orders":[{"symbol":"BTCUSD","quantity":1.0,"price":1.0},{"symbol":"ETHUSD","quantity":2.0,"price":2.0}],"bids":{"45000":1.5,"44999":2.0},"asks":{"45001":1.0,"45002":1.5}}"#;

    // When
    let Decoded::Known(event) = registry
        .decode(stored("batch_order_v1", data))
        .expect("decode")
    else {
        panic!("the schema type is registered");
    };

    // Then
    let order = |symbol: &str, amount: f64| OrderPlaced {
        symbol: symbol.to_owned(),
        quantity: amount,
        price: amount,
    };
    let book =
        |entries: [(&str, f64); 2]| entries.map(|(price, size)| (price.to_owned(), size)).into();
    assert_eq!(
        event.data,
        BatchOrder {
            orders: vec![order("BTCUSD", 1.0), order("ETHUSD", 2.0)],
            bids: book([("45000", 1.5), ("44999", 2.0)]),
            asks: book([("45001", 1.0), ("45002", 1.5)]),
        }
    );
    assert_eq!((event.data.bids.len(), event.data.asks.len()), (2, 2));
}

// Go: TestRegister_Errors, "duplicate schema type with different Go type",
// and TestValidateRegistration.
#[test]
fn given_a_second_type_under_a_registered_schema_type_when_registered_then_it_is_refused() {
    // Given
    let mut registry = registry();

    // When
    let error = registry
        .register::<OrderPlacedAgain>()
        .expect_err("refused");

    // Then
    assert_eq!(error.schema_type(), "order.placed");
    assert!(
        error.registered().ends_with("::OrderPlaced"),
        "{}",
        error.registered()
    );
    assert!(
        error.refused().ends_with("::OrderPlacedAgain"),
        "{}",
        error.refused()
    );
    assert_eq!(
        error.to_string(),
        format!(
            "schema type \"order.placed\" is already registered to type {}, cannot register to {}",
            error.registered(),
            error.refused()
        )
    );
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(error.source().is_none());
    let event = known(
        registry
            .decode(stored("order.placed", ORDER))
            .expect("decode"),
    );
    assert_eq!(event.data, Trading::Order(order()), "the first type stays");
}

// Go: TestRegister_Errors, "re-registering same mapping is allowed".
#[test]
fn given_a_registered_type_when_registered_again_then_it_is_accepted() {
    let mut registry = registry();
    assert_eq!(registry.register::<OrderPlaced>(), Ok(()));
    assert!(registry.contains("order.placed"));
}

// Go: TestGetSchemaTypeFromValue_EdgeCases, a registered type: the name
// is a constant of the type.
#[test]
fn given_a_payload_type_then_its_schema_type_is_its_constant() {
    assert_eq!(OrderPlaced::SCHEMA_TYPE, "order.placed");
}

// Go: DecodeStored, an unregistered schema type: the event unchanged.
#[test]
fn given_an_unregistered_schema_type_when_decoded_then_the_event_is_as_stored() {
    let data = r#"{"price": 2.50, "b":1,"a":2}"#;
    let event = unknown(
        registry()
            .decode(stored("quote.received", data))
            .expect("decode"),
    );
    assert_eq!(event.data.get(), data);
    assert_eq!(event.metadata.schema_type, "quote.received");
}

// Go: DecodeStored, a registered schema type whose JSON does not decode.
#[test]
fn given_a_payload_that_does_not_decode_when_decoded_then_the_error_names_the_event() {
    // When
    let error = registry()
        .decode(stored("order.placed", r#"{"symbol":7}"#))
        .expect_err("refused");

    // Then
    let cause = error.source().expect("the decoder's error").to_string();
    assert!(
        cause.starts_with("invalid type: integer `7`, expected a string"),
        "{cause}"
    );
    assert_eq!(error.seq(), Seq::try_from(7).expect("a sequence"));
    assert_eq!(error.schema_type(), "order.placed");
    assert_eq!(
        error.to_string(),
        format!(
            "decoding event 7 of schema type \"order.placed\": failed to unmarshal into order.placed: {cause}"
        )
    );
    assert_eq!(error.kind(), StoreErrorKind::Other);
    let again = registry()
        .decode(stored("order.placed", r#"{"symbol":7}"#))
        .expect_err("refused");
    assert_eq!(error, again);
    let other = registry()
        .decode(stored("order.placed", "[]"))
        .expect_err("refused");
    assert_ne!(error, other);
}

// Go: DecodeCopy, the three answers, from a store's kept metadata and data.
#[test]
fn given_a_kept_event_when_decoded_borrowed_then_each_answer_is_decode_s() {
    // Given
    let registry = registry();
    let kept = stored("order.placed", ORDER);

    // When
    let event = known(
        registry
            .decode_borrowed(&kept.metadata, &kept.data)
            .expect("decode"),
    );

    // Then
    assert_eq!(event.data, Trading::Order(order()));
    assert_eq!(event.metadata, kept.metadata);

    let other = stored("quote.received", r#"{"carrier":"acme"}"#);
    let copied = unknown(
        registry
            .decode_borrowed(&other.metadata, &other.data)
            .expect("decode"),
    );
    assert_eq!(copied.data.get(), other.data.get());
    assert_eq!(copied.metadata, other.metadata);

    let broken = stored("market.data", "{}");
    let error = registry
        .decode_borrowed(&broken.metadata, &broken.data)
        .expect_err("refused");
    assert_eq!(error.schema_type(), "market.data");
    assert!(error.to_string().starts_with("decoding event 7 of schema type \"market.data\": failed to unmarshal into market.data: missing field"), "{error}");
}

#[derive(Debug, Serialize, Deserialize)]
struct Strange {
    carrier: String,
}

impl Payload for Strange {
    const SCHEMA_TYPE: &'static str = "a\"b\n\u{1}";
}

// No Go test: a schema type that Go's %q escapes is written as Go writes
// it in the error, and as it is after "unmarshal into", where Go uses %s.
#[test]
fn given_a_schema_type_with_a_quote_when_refused_then_it_is_quoted_as_go_quotes_it() {
    // Given
    let mut registry = Registry::<Strange>::new();
    registry.register::<Strange>().expect("register");
    let mut metadata = stored("order.placed", "{}").metadata;
    metadata.schema_type = "a\"b\n\u{1}".to_owned();
    let data = RawValue::from_string("7".to_owned()).expect("raw");

    // When
    let error = registry
        .decode_borrowed(&metadata, &data)
        .expect_err("refused");

    // Then
    assert!(
        error.to_string().starts_with("decoding event 7 of schema type \"a\\\"b\\n\\x01\": failed to unmarshal into a\"b\n\u{1}: invalid type"),
        "{error}"
    );
}

#[test]
fn given_a_registry_when_cloned_and_printed_then_the_clone_knows_the_same_types() {
    let registry = registry();
    let cloned = registry.clone();
    assert!(cloned.contains("order.placed") && cloned.contains("market.data"));
    assert_eq!(
        format!("{cloned:?}"),
        r#"Registry { schema_types: ["market.data", "order.placed"] }"#
    );
}

macro_rules! payload_types {
    ($($name:ident = $schema:literal),* $(,)?) => {
        $(
            #[derive(Debug, Serialize, Deserialize)]
            struct $name {}

            impl Payload for $name {
                const SCHEMA_TYPE: &'static str = $schema;
            }

            impl From<$name> for String {
                fn from(_: $name) -> Self {
                    $schema.to_owned()
                }
            }
        )*
    };
}

payload_types!(
    Control = "x\u{1}",
    ControlAgain = "x\u{1}",
    Echo = "e",
    Bravo = "b",
    Delta = "d",
    Alpha = "a",
    Foxtrot = "f",
    Charlie = "c",
);

// No Go test: a schema type that Go's %q writes with an escape.
#[test]
fn given_a_schema_type_with_a_control_character_when_refused_then_it_is_quoted_as_go_quotes_it() {
    let mut registry = Registry::<String>::new();
    registry.register::<Control>().expect("register");
    let error = registry.register::<ControlAgain>().expect_err("refused");
    assert!(
        error
            .to_string()
            .starts_with("schema type \"x\\x01\" is already registered to type "),
        "{error}"
    );
}

// No Go test: the schema types are printed in order, whatever the order
// in which they were registered.
#[test]
fn given_many_types_registered_out_of_order_when_printed_then_they_are_in_order() {
    let mut registry = Registry::<String>::new();
    registry.register::<Echo>().expect("register");
    registry.register::<Bravo>().expect("register");
    registry.register::<Delta>().expect("register");
    registry.register::<Alpha>().expect("register");
    registry.register::<Foxtrot>().expect("register");
    registry.register::<Charlie>().expect("register");
    assert_eq!(
        format!("{registry:?}"),
        r#"Registry { schema_types: ["a", "b", "c", "d", "e", "f"] }"#
    );
}
