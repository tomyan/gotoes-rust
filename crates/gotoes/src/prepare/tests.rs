//! Tests of preparation without references: the key, the defaults, the
//! ULID, the encoding and the expiry. The references are
//! `reference_tests.rs`.

use std::collections::HashMap;
use std::error::Error as _;

use serde::Serialize;
use time::macros::datetime;
use time::{Duration, OffsetDateTime, UtcOffset};

use crate::error::{StoreError, StoreErrorKind};
use crate::{
    DrawMarkerError, ErasureConfig, EventKey, EventParams, Origin, Payload, PrepareCause,
    PrepareError, PreparedEvent, SeqRefMarkers,
};

const NOW: OffsetDateTime = datetime!(2026-12-04 09:30:00.123456789 UTC);

#[derive(Debug, Clone, PartialEq, Serialize)]
struct QuoteRequested {
    carrier: String,
    weight_grams: u32,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

fn quote() -> QuoteRequested {
    QuoteRequested {
        carrier: "acme".to_owned(),
        weight_grams: 1200,
    }
}

fn params() -> EventParams<QuoteRequested> {
    EventParams::new("delivery", "delivery-1", quote())
}

/// A marker source that must not be drawn from: no marker is drawn for a
/// payload without references.
fn no_draws() -> Result<i64, DrawMarkerError> {
    Err(DrawMarkerError::MarkerSourceRepeats)
}

fn prepare<P: Payload>(
    position: usize,
    params: EventParams<P>,
) -> Result<PreparedEvent, PrepareError> {
    prepare_using(position, params, &mut SeqRefMarkers::new(no_draws))
}

/// The one way these tests prepare an event: at `position`, for the
/// default owner `shipper-1`, at `NOW`, with markers from `markers`.
pub(super) fn prepare_using<P, S, E>(
    position: usize,
    params: EventParams<P>,
    markers: &mut SeqRefMarkers<S>,
) -> Result<PreparedEvent, PrepareError>
where
    P: Payload,
    S: FnMut() -> Result<i64, E>,
    E: From<DrawMarkerError> + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    PreparedEvent::prepare(position, params, "shipper-1", NOW, markers)
}

fn refusal<P: Payload>(position: usize, params: EventParams<P>) -> PrepareError {
    match prepare(position, params) {
        Ok(prepared) => panic!("want a refusal, got {prepared:?}"),
        Err(error) => error,
    }
}

// Go: the defaults of PrepareEvent (internal/store/append.go), which Go
// tests through the stores.
#[test]
fn given_parameters_with_only_the_required_values_when_prepared_then_the_defaults_are_applied() {
    // When
    let prepared = prepare(0, params()).expect("prepare");

    // Then: the id is a ULID, which the tests below check
    assert_eq!(prepared.key.id.len(), 26, "{}", prepared.key.id);
    let id = prepared.key.id.clone();
    assert_eq!(
        prepared,
        PreparedEvent {
            key: EventKey {
                owner: "shipper-1".to_owned(),
                namespace: "default".to_owned(),
                aggregate_type: "delivery".to_owned(),
                aggregate_id: "delivery-1".to_owned(),
                id,
            },
            schema_type: "quote_requested_v1".to_owned(),
            data: r#"{"carrier":"acme","weight_grams":1200}"#.to_owned(),
            erasure_expires_at: None,
            origin: Origin::default(),
            markers: Vec::new(),
        }
    );
}

// Go: the same; an empty string is Go's absent value.
#[test]
fn given_empty_optional_values_when_prepared_then_they_take_the_defaults() {
    // Given
    let params = params().with_owner("").with_namespace("").with_id("");

    // When
    let prepared = prepare(0, params).expect("prepare");

    // Then
    assert_eq!(prepared.key.owner, "shipper-1");
    assert_eq!(prepared.key.namespace, "default");
    assert_eq!(prepared.key.id.len(), 26, "{}", prepared.key.id);
}

#[test]
fn given_every_value_when_prepared_then_each_is_kept_and_the_expiry_is_in_utc() {
    // Given
    let expires_at = datetime!(2027-01-01 12:00:00 +02:00);
    let origin = Origin::new("user:dispatcher").with_agent("agent:portal");
    let params = params()
        .with_owner("team:demo")
        .with_namespace("quotes")
        .with_id("quote-event-1")
        .with_erasure(ErasureConfig {
            expires_at: Some(expires_at),
        })
        .with_origin(origin.clone());

    // When
    let prepared = prepare(4, params).expect("prepare");

    // Then
    assert_eq!(
        prepared,
        PreparedEvent {
            key: EventKey {
                owner: "team:demo".to_owned(),
                namespace: "quotes".to_owned(),
                aggregate_type: "delivery".to_owned(),
                aggregate_id: "delivery-1".to_owned(),
                id: "quote-event-1".to_owned(),
            },
            schema_type: "quote_requested_v1".to_owned(),
            data: r#"{"carrier":"acme","weight_grams":1200}"#.to_owned(),
            erasure_expires_at: Some(datetime!(2027-01-01 10:00:00 UTC)),
            origin,
            markers: Vec::new(),
        }
    );
    assert_eq!(
        prepared.erasure_expires_at.map(OffsetDateTime::offset),
        Some(UtcOffset::UTC)
    );
}

// Go: PrepareEvent keeps an erasure configuration without a time as no
// expiry.
#[test]
fn given_an_erasure_without_a_time_when_prepared_then_there_is_no_expiry() {
    let params = params().with_erasure(ErasureConfig { expires_at: None });
    assert_eq!(
        prepare(0, params).expect("prepare").erasure_expires_at,
        None
    );
}

// No Go test: Go's time.Time converts any time to UTC.
#[test]
fn given_an_expiry_whose_utc_form_is_past_the_years_held_when_prepared_then_it_is_refused() {
    // Given
    let expires_at = datetime!(9999-12-31 23:30:00 -01:00);

    // When
    let error = refusal(
        2,
        params().with_erasure(ErasureConfig {
            expires_at: Some(expires_at),
        }),
    );

    // Then
    assert_eq!(error.cause(), &PrepareCause::ExpiryOutOfRange(expires_at));
    assert_eq!(
        error.to_string(),
        format!("prepare event 2: erasure time {expires_at} has no UTC form")
    );
}

// Go: TestPostgresAddEventBatch_GivenALaterValidationFailure_* (postgresstore)
// and TestAddEventBatch_GivenALaterValidationFailure_* (memorystore), which
// refuse a batch whose second event has no aggregate ID.
#[test]
fn given_no_aggregate_id_when_prepared_then_it_is_refused_naming_the_position() {
    // When
    let error = refusal(1, EventParams::new("delivery", "", quote()));

    // Then
    assert_eq!(error.position(), 1);
    assert_eq!(error.cause(), &PrepareCause::AggregateIdRequired);
    assert_eq!(
        error.to_string(),
        "prepare event 1: aggregate ID is required"
    );
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(error.source().is_none());
}

// Go: PrepareEvent checks the aggregate type before the aggregate ID.
#[test]
fn given_no_aggregate_type_when_prepared_then_it_is_refused_before_the_aggregate_id() {
    // When
    let error = refusal(0, EventParams::new("", "", quote()));

    // Then
    assert_eq!(error.cause(), &PrepareCause::AggregateTypeRequired);
    assert_eq!(
        error.to_string(),
        "prepare event 0: aggregate type is required"
    );
}

// Go: PrepareBatchEvent refuses a reserved key before PrepareEvent's
// checks, with "event N" and not "prepare event N".
#[test]
fn given_a_reserved_key_when_prepared_then_it_is_refused_before_any_other_check() {
    // Given: the aggregate ID is also missing
    let params = EventParams::new("watermark", "", quote()).with_namespace("system");

    // When
    let error = refusal(3, params);

    // Then
    let PrepareCause::ReservedKey(reserved) = error.cause() else {
        panic!("want a reserved key, got {error:?}");
    };
    assert_eq!(reserved.aggregate_type(), "watermark");
    assert_eq!(
        error.to_string(),
        "event 3: event key namespace \"system\", aggregate type \"watermark\" is reserved for the store's gap markers and watermark checkpoints"
    );
    assert_eq!(error.kind(), StoreErrorKind::ReservedKey);
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(reserved.to_string())
    );
}

// Go: RefuseReservedKey reads the parameters as given, so a key whose
// namespace takes the default is not reserved.
#[test]
fn given_the_reserved_aggregate_type_in_the_default_namespace_when_prepared_then_it_is_accepted() {
    let prepared = prepare(0, EventParams::new("system", "gap-1", quote())).expect("prepare");
    assert_eq!(prepared.key.namespace, "default");
}

/// The milliseconds of a ULID's time part.
fn ulid_millis(id: &str) -> u64 {
    ulid::Ulid::from_string(id).expect("a ULID").timestamp_ms()
}

// Go: ulid.Make() in PrepareEvent, from the time the store reads.
#[test]
fn given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given() {
    // When
    let first = prepare(0, params()).expect("prepare").key.id;
    let second = prepare(0, params()).expect("prepare").key.id;

    // Then
    let millis = u64::try_from(NOW.unix_timestamp_nanos() / 1_000_000).expect("after 1970");
    assert_eq!(ulid_millis(&first), millis);
    assert_eq!(ulid_millis(&second), millis);
    assert_ne!(
        first, second,
        "each id is new; id/tests.rs checks the steps"
    );
}

#[test]
fn given_times_at_the_ends_of_a_ulids_range_when_prepared_then_each_is_its_time_part() {
    for (now, millis) in [
        (OffsetDateTime::UNIX_EPOCH, 0),
        (
            datetime!(9999-12-31 23:59:59.999999999 UTC),
            253_402_300_799_999,
        ),
    ] {
        let prepared = PreparedEvent::prepare(
            0,
            params(),
            "shipper-1",
            now,
            &mut SeqRefMarkers::new(no_draws),
        )
        .expect("prepare");
        assert_eq!(ulid_millis(&prepared.key.id), millis, "{now}");
    }
}

// No Go test: Go's clock gives no such time, and ulid.Make would panic.
#[test]
fn given_a_time_outside_a_ulids_range_when_prepared_without_an_id_then_it_is_refused() {
    for now in [
        OffsetDateTime::UNIX_EPOCH - Duration::nanoseconds(1),
        datetime!(-9999-01-01 00:00:00 UTC),
    ] {
        let error = PreparedEvent::prepare(
            1,
            params(),
            "shipper-1",
            now,
            &mut SeqRefMarkers::new(no_draws),
        )
        .expect_err("refused");
        assert_eq!(error.cause(), &PrepareCause::IdTimeOutOfRange(now));
        assert_eq!(
            error.to_string(),
            format!("prepare event 1: time {now} cannot be written in a ULID")
        );
        let given = PreparedEvent::prepare(
            1,
            params().with_id("quote-event-1"),
            "shipper-1",
            now,
            &mut SeqRefMarkers::new(no_draws),
        );
        assert!(given.is_ok(), "{now}: an event with an ID needs no ULID");
    }
}

#[derive(Debug, Serialize)]
struct QuoteTable {
    prices: HashMap<(u32, u32), String>,
}

impl Payload for QuoteTable {
    const SCHEMA_TYPE: &'static str = "quote_table_v1";
}

// Go: PrepareEvent's "failed to marshal payload", with serde_json's text
// for Go's.
#[test]
fn given_a_payload_that_does_not_encode_when_prepared_then_it_is_refused_with_the_encoders_error() {
    // Given: a map whose keys are not strings
    let payload = QuoteTable {
        prices: HashMap::from([((1, 2), "12.50".to_owned())]),
    };

    // When
    let error = refusal(0, EventParams::new("delivery", "delivery-1", payload));

    // Then
    let PrepareCause::Encode(cause) = error.cause() else {
        panic!("want an encoding error, got {error:?}");
    };
    assert_eq!(cause.to_string(), "key must be a string");
    assert_eq!(
        error.to_string(),
        "prepare event 0: failed to marshal payload: key must be a string"
    );
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(cause.to_string())
    );
    assert_eq!(error.kind(), StoreErrorKind::Other);
}

// Go: PrepareEvent checks the aggregate type and ID before it makes the
// ULID, so an event that could get no ULID is refused for its key first.
#[test]
fn given_no_aggregate_type_and_no_id_at_a_time_without_a_ulid_when_prepared_then_the_aggregate_type_is_refused()
 {
    let before_1970 = OffsetDateTime::UNIX_EPOCH - Duration::nanoseconds(1);
    for (params, cause) in [
        (
            EventParams::new("", "delivery-1", quote()),
            PrepareCause::AggregateTypeRequired,
        ),
        (
            EventParams::new("delivery", "", quote()),
            PrepareCause::AggregateIdRequired,
        ),
    ] {
        let error = PreparedEvent::prepare(
            0,
            params,
            "shipper-1",
            before_1970,
            &mut SeqRefMarkers::new(no_draws),
        )
        .expect_err("refused");
        assert_eq!(error.cause(), &cause);
    }
}
