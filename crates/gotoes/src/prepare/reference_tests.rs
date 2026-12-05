//! Tests of the references in a payload: each written reference gets its
//! own marker, located in the data, and the refusals. Ported from Go's
//! `internal/store/prepare_batch_event_test.go`; Go's `ResolveSeqRefs`
//! tests are `resolve_tests.rs`.

use std::cell::Cell;
use std::collections::BTreeMap;

use serde::{Serialize, Serializer};
use time::OffsetDateTime;
use time::macros::datetime;

use crate::error::{StoreError, StoreErrorKind};
use crate::{
    DrawMarkerError, EventParams, EventSeqRef, Payload, PrepareCause, PrepareError, PreparedEvent,
    SeqRefError, SeqRefMarker, SeqRefMarkers,
};

const NOW: OffsetDateTime = datetime!(2026-12-04 09:30:00 UTC);
pub(super) const MARKER_A: i64 = 1_234_567_890_123_456;
pub(super) const MARKER_B: i64 = 6_543_210_987_654_321;

/// A source handing out `values` in order, counting its draws, and failing
/// once they are spent.
fn spent_markers<'a>(
    values: &'a [i64],
    draws: &'a Cell<usize>,
) -> impl FnMut() -> Result<i64, DrawMarkerError> + 'a {
    move || {
        let index = draws.get();
        draws.set(index + 1);
        values
            .get(index)
            .copied()
            .ok_or(DrawMarkerError::MarkerSourceRepeats)
    }
}

pub(super) fn prepare_with<P: Payload>(
    position: usize,
    payload: P,
    values: &[i64],
    draws: &Cell<usize>,
) -> Result<PreparedEvent, PrepareError> {
    let params = EventParams::new("a", "1", payload);
    PreparedEvent::prepare(
        position,
        params,
        "default",
        NOW,
        &mut SeqRefMarkers::new(spent_markers(values, draws)),
    )
}

/// The markers without their spans.
pub(super) fn without_spans(markers: &[SeqRefMarker]) -> Vec<(i64, usize)> {
    markers
        .iter()
        .map(|marker| (marker.marker, marker.batch_index))
        .collect()
}

#[derive(Debug, Default, Serialize)]
pub(super) struct Inner {
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    reference: Option<EventSeqRef>,
}

/// Go's `markerNested`: every reference is drawn a marker, a default one
/// included, so the nested one is an `Option` that the tests without it
/// leave empty.
#[derive(Debug, Default, Serialize)]
pub(super) struct MarkerNested {
    pub(super) inner: Inner,
    pub(super) refs: Vec<EventSeqRef>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) note: String,
}

impl Payload for MarkerNested {
    const SCHEMA_TYPE: &'static str = "marker_nested_v1";
}

// Go: TestPrepareBatchEvent_GivenNestedAndSliceReferences_WhenPrepared_ThenEachOccurrenceHasItsOwnMarkerLocatedInTheData.
#[test]
fn given_nested_and_list_references_when_prepared_then_each_has_its_own_marker_located_in_the_data()
{
    // Given
    let payload = MarkerNested {
        inner: Inner {
            reference: Some(EventSeqRef::new(2)),
        },
        refs: vec![EventSeqRef::new(0), EventSeqRef::new(1)],
        note: String::new(),
    };
    let draws = Cell::new(0);

    // When
    let prepared =
        prepare_with(3, payload, &[MARKER_A, MARKER_B, MARKER_A + 1], &draws).expect("prepare");

    // Then
    assert_eq!(
        prepared.data,
        r#"{"inner":{"ref":{"batch_index":1234567890123456}},"refs":[{"batch_index":6543210987654321},{"batch_index":1234567890123457}]}"#
    );
    assert_eq!(
        without_spans(&prepared.markers),
        [(MARKER_A, 2), (MARKER_B, 0), (MARKER_A + 1, 1)]
    );
    for marker in &prepared.markers {
        assert_eq!(
            &prepared.data[marker.start..marker.end],
            marker.marker.to_string()
        );
    }
}

// Go: TestPrepareBatchEvent_GivenAReferenceToTheEventsOwnPositionOrLater_WhenPrepared_ThenRefusesBeforeDrawingAMarker.
#[test]
fn given_a_reference_to_the_events_own_position_or_later_when_prepared_then_refuses_before_drawing_a_marker()
 {
    for named in [2, 3] {
        // Given
        let payload = MarkerNested {
            refs: vec![EventSeqRef::new(named)],
            ..MarkerNested::default()
        };
        let draws = Cell::new(0);

        // When
        let error = prepare_with(2, payload, &[MARKER_A], &draws).expect_err("refused");

        // Then
        assert_eq!(
            error.to_string(),
            format!(
                "prepare event 2: failed to resolve sequence references: batch index {named} out of bounds (have 2 sequences)"
            )
        );
        assert_eq!(
            error.cause(),
            &PrepareCause::BatchIndexOutOfBounds {
                batch_index: i64::try_from(named).expect("small"),
                sequences: 2
            }
        );
        assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
        assert_eq!(draws.get(), 0);
    }
}

// Go: TestPrepareBatchEvent_GivenAPayloadCarryingAMarkersDigits_WhenPrepared_ThenRefusesAsRepeated.
#[test]
fn given_a_payload_carrying_a_markers_digits_when_prepared_then_refuses_as_repeated() {
    // Given: the note holds the digits the source will hand out
    let payload = MarkerNested {
        refs: vec![EventSeqRef::new(0)],
        note: "1234567890123456".to_owned(),
        ..MarkerNested::default()
    };

    // When
    let error = prepare_with(1, payload, &[MARKER_A], &Cell::new(0)).expect_err("refused");

    // Then
    assert_eq!(
        error.to_string(),
        "prepare event 1: reference to batch position 0: its marker 1234567890123456 occurs 2 times in the encoded data"
    );
    assert_eq!(
        error.cause(),
        &PrepareCause::Markers(SeqRefError::MarkerRepeated {
            batch_index: 0,
            marker: MARKER_A,
            count: 2
        })
    );
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
}

#[derive(Debug)]
struct EntropyUnavailable;

impl std::fmt::Display for EntropyUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("entropy unavailable")
    }
}

impl std::error::Error for EntropyUnavailable {}

/// A marker source's own error type, as a store may give one.
#[derive(Debug)]
enum SourceError {
    Entropy(EntropyUnavailable),
    Markers(DrawMarkerError),
}

impl From<DrawMarkerError> for SourceError {
    fn from(error: DrawMarkerError) -> Self {
        Self::Markers(error)
    }
}

impl From<SourceError> for Box<dyn std::error::Error + Send + Sync> {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::Entropy(error) => Box::new(error),
            SourceError::Markers(error) => Box::new(error),
        }
    }
}

// Go: TestPrepareBatchEvent_GivenAMarkerSourceThatFails_WhenPrepared_ThenRefusesNamingTheEvent.
#[test]
fn given_a_marker_source_that_fails_when_prepared_then_refuses_naming_the_event() {
    // Given
    let payload = MarkerNested {
        refs: vec![EventSeqRef::new(0)],
        ..MarkerNested::default()
    };
    let mut markers = SeqRefMarkers::new(|| Err(SourceError::Entropy(EntropyUnavailable)));

    // When
    let error = PreparedEvent::prepare(
        1,
        EventParams::new("a", "1", payload),
        "default",
        NOW,
        &mut markers,
    )
    .expect_err("refused");

    // Then
    assert_eq!(
        error.to_string(),
        "prepare event 1: failed to resolve sequence references: entropy unavailable"
    );
    let PrepareCause::MarkerSource(cause) = error.cause() else {
        panic!("want the source's error, got {error:?}");
    };
    assert!(cause.is::<EntropyUnavailable>());
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert_eq!(
        std::error::Error::source(&error).map(ToString::to_string),
        Some("entropy unavailable".to_owned())
    );
}

// No Go test: a valid reference before an invalid one is drawn its marker
// first, as Go's walk draws in order.
#[test]
fn given_a_valid_reference_before_one_out_of_bounds_when_prepared_then_one_marker_is_drawn() {
    let payload = MarkerNested {
        refs: vec![EventSeqRef::new(0), EventSeqRef::new(1)],
        ..MarkerNested::default()
    };
    let draws = Cell::new(0);
    let error = prepare_with(1, payload, &[MARKER_A, MARKER_B], &draws).expect_err("refused");
    assert_eq!(
        error.cause(),
        &PrepareCause::BatchIndexOutOfBounds {
            batch_index: 1,
            sequences: 1
        }
    );
    assert_eq!(draws.get(), 1);
}

// No Go test: Go's walk reaches map values too, in the map's order; here
// in the order the encoding writes them, which for a BTreeMap is by key.
#[test]
fn given_references_in_a_map_when_prepared_then_each_is_drawn_in_the_order_written() {
    #[derive(Debug, Serialize)]
    struct ByCarrier(BTreeMap<String, EventSeqRef>);
    impl Payload for ByCarrier {
        const SCHEMA_TYPE: &'static str = "by_carrier_v1";
    }
    let payload = ByCarrier(BTreeMap::from([
        ("zoom".to_owned(), EventSeqRef::new(0)),
        ("acme".to_owned(), EventSeqRef::new(1)),
    ]));
    let prepared = prepare_with(2, payload, &[MARKER_A, MARKER_B], &Cell::new(0)).expect("prepare");
    assert_eq!(
        prepared.data,
        r#"{"acme":{"batch_index":1234567890123456},"zoom":{"batch_index":6543210987654321}}"#
    );
    assert_eq!(
        without_spans(&prepared.markers),
        [(MARKER_A, 1), (MARKER_B, 0)]
    );
}

/// A payload whose encoding writes a reference only from its second
/// encoding on.
#[derive(Debug, Default)]
struct Unsteady {
    encodings: Cell<usize>,
    fewer_later: bool,
}

impl Serialize for Unsteady {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let count = self.encodings.get();
        self.encodings.set(count + 1);
        let references = match (count, self.fewer_later) {
            (0, false) | (1.., true) => vec![],
            _ => vec![EventSeqRef::new(0)],
        };
        references.serialize(serializer)
    }
}

impl Payload for Unsteady {
    const SCHEMA_TYPE: &'static str = "unsteady_v1";
}

// No Go test: Go walks the payload once and encodes the walked copy;
// here a payload is encoded twice and must write the same references.
#[test]
fn given_a_payload_that_writes_more_references_the_second_time_when_prepared_then_it_is_refused() {
    let error =
        prepare_with(1, Unsteady::default(), &[MARKER_A], &Cell::new(0)).expect_err("refused");
    assert_eq!(
        error.to_string(),
        "prepare event 1: failed to marshal payload: the payload wrote more sequence references than when it was first encoded"
    );
}

#[test]
fn given_a_payload_that_writes_fewer_references_the_second_time_when_prepared_then_the_marker_is_missing()
 {
    let payload = Unsteady {
        fewer_later: true,
        ..Unsteady::default()
    };
    let error = prepare_with(1, payload, &[MARKER_A], &Cell::new(0)).expect_err("refused");
    assert_eq!(
        error.cause(),
        &PrepareCause::Markers(SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: MARKER_A
        })
    );
}

// No Go test: a reference is written as its own number outside a
// preparation, after one that failed included.
#[test]
fn given_a_failed_preparation_when_a_reference_is_then_encoded_then_it_writes_its_own_number() {
    let payload = MarkerNested {
        refs: vec![EventSeqRef::new(4)],
        ..MarkerNested::default()
    };
    let failed = prepare_with(1, payload, &[MARKER_A], &Cell::new(0));
    assert!(failed.is_err());
    assert_eq!(
        serde_json::to_string(&EventSeqRef::new(4)).expect("encode"),
        r#"{"batch_index":4}"#
    );
    let unsteady = prepare_with(1, Unsteady::default(), &[MARKER_A], &Cell::new(0));
    assert!(unsteady.is_err());
    assert_eq!(
        serde_json::to_string(&[EventSeqRef::new(1)]).expect("encode"),
        r#"[{"batch_index":1}]"#
    );
}

#[derive(Debug, Serialize)]
struct Hidden {
    #[expect(
        dead_code,
        reason = "the field is there to be left out of the encoding"
    )]
    #[serde(skip)]
    reference: EventSeqRef,
    carrier: String,
}

impl Payload for Hidden {
    const SCHEMA_TYPE: &'static str = "hidden_v1";
}

// No Go test, and a difference from Go (MAPPING.md, slice A2c): Go's walk
// draws a marker for a reference its encoding leaves out, and the marker
// is then missing from the data; here only the references written are
// seen, so nothing is drawn and the event is prepared.
#[test]
fn given_a_reference_the_encoding_leaves_out_when_prepared_then_it_is_not_seen() {
    let draws = Cell::new(0);
    let payload = Hidden {
        reference: EventSeqRef::new(9),
        carrier: "acme".to_owned(),
    };
    let prepared = prepare_with(1, payload, &[MARKER_A], &draws).expect("prepare");
    assert_eq!(prepared.data, r#"{"carrier":"acme"}"#);
    assert_eq!(draws.get(), 0);
}

#[derive(Debug, Serialize)]
struct ReferenceThenTable {
    reference: EventSeqRef,
    prices: std::collections::HashMap<(u32, u32), String>,
}

impl Payload for ReferenceThenTable {
    const SCHEMA_TYPE: &'static str = "reference_then_table_v1";
}

// Go: copyAndResolvePayload encodes the payload before it walks it, so a
// payload that does not encode is refused as such, whatever its
// references, and no marker is drawn.
#[test]
fn given_a_payload_that_fails_to_encode_after_a_reference_when_prepared_then_it_is_refused_as_an_encoding_error()
 {
    for (position, named) in [(0, 0), (1, 0), (2, 5)] {
        // Given
        let payload = ReferenceThenTable {
            reference: EventSeqRef::new(named),
            prices: std::collections::HashMap::from([((1, 2), "12.50".to_owned())]),
        };
        let draws = Cell::new(0);

        // When
        let error = prepare_with(position, payload, &[MARKER_A], &draws).expect_err("refused");

        // Then
        assert!(
            matches!(error.cause(), PrepareCause::Encode(_)),
            "{position}, {named}: {error:?}"
        );
        assert_eq!(draws.get(), 0, "{position}, {named}");
    }
}

/// A payload whose encoding prepares another event first, as a payload's
/// own `Serialize` may.
#[derive(Debug)]
struct PreparesInside {
    refs: Vec<EventSeqRef>,
}

impl Serialize for PreparesInside {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let inner = MarkerNested {
            refs: vec![EventSeqRef::new(0)],
            ..MarkerNested::default()
        };
        let inner_draws = Cell::new(0);
        let prepared =
            prepare_with(1, inner, &[MARKER_B], &inner_draws).map_err(serde::ser::Error::custom)?;
        assert_eq!(
            prepared.markers.len(),
            1,
            "the inner event has its own reference"
        );
        self.refs.serialize(serializer)
    }
}

impl Payload for PreparesInside {
    const SCHEMA_TYPE: &'static str = "prepares_inside_v1";
}

// No Go test: Go's walk holds no state between calls. A preparation made
// inside a payload's encoding gives the outer one its references back.
#[test]
fn given_a_payload_that_prepares_an_event_while_encoded_when_prepared_then_its_own_references_are_kept()
 {
    let payload = PreparesInside {
        refs: vec![EventSeqRef::new(0), EventSeqRef::new(1)],
    };
    let draws = Cell::new(0);
    let prepared = prepare_with(2, payload, &[MARKER_A, MARKER_A + 1], &draws).expect("prepare");
    assert_eq!(
        without_spans(&prepared.markers),
        [(MARKER_A, 0), (MARKER_A + 1, 1)]
    );
    assert_eq!(draws.get(), 2);
}
