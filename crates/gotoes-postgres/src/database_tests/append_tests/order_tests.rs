//! What one statement stores: sequences that increase with batch
//! position, references resolved to the sequences they name, and each
//! column as bound.

use gotoes::{ErasureConfig, EventParams, Origin, Payload, SeqRefMarker, find_seq_ref_markers};
use time::macros::datetime;

use super::{
    AppendTable, CREATED, PreparedEvent, StoredRow, reference_event, referenced_seq, row_at,
    test_event,
};
use crate::table_name::tests::table_name;

/// Go: `orderedBatchSize`, chosen there as a batch large enough for a
/// planner to evaluate `nextval` out of order.
const ORDERED_BATCH_SIZE: usize = 200;

// Go: TestAppendStatement_GivenALargeBatch_WhenAppended_ThenStoredSequencesIncreaseWithBatchPosition
// (append_statement_order_test.go). The rows are read from the table in
// sequence order where Go reads QueryEvents.
#[tokio::test]
async fn given_a_large_batch_when_appended_then_stored_sequences_increase_with_batch_position() {
    // Given
    let table = AppendTable::new("order_").await;
    let batch: Vec<PreparedEvent> = (0..ORDERED_BATCH_SIZE)
        .map(|i| test_event(&format!("ordered-{i}"), &format!("position {i}")))
        .collect();

    // When
    let seqs = table.append_seqs(&batch).await;

    // Then
    assert_eq!(seqs.len(), ORDERED_BATCH_SIZE);
    for (position, pair) in seqs.windows(2).enumerate() {
        assert!(pair[1] > pair[0], "position {}", position + 1);
    }
    let rows = table.rows().await;
    assert_eq!(rows.len(), ORDERED_BATCH_SIZE);
    for (position, row) in rows.iter().enumerate() {
        assert_eq!(row.seq, seqs[position], "position {position}");
        assert_eq!(
            row.id,
            format!("ordered-{position}"),
            "the row at seqs[{position}]"
        );
    }
}

// Go: TestAppendStatement_GivenALargeBatchWhereEachEventReferencesThePrevious_WhenAppended_ThenEveryReferenceNamesThePreviousSequence
// (append_statement_order_test.go). Go reads each event with GetEventBySeq.
#[tokio::test]
async fn given_a_large_batch_where_each_event_references_the_previous_when_appended_then_every_reference_names_the_previous_sequence()
 {
    // Given
    let table = AppendTable::new("chain_").await;
    let mut batch = vec![test_event("chain-0", "first")];
    batch.extend((1..ORDERED_BATCH_SIZE).map(|i| reference_event(&format!("chain-{i}"), i - 1)));

    // When
    let seqs = table.append_seqs(&batch).await;

    // Then
    let rows = table.rows().await;
    for position in 1..ORDERED_BATCH_SIZE {
        let row = row_at(&rows, seqs[position]);
        assert_eq!(
            referenced_seq(row),
            seqs[position - 1],
            "position {position}"
        );
    }
}

// Go: the half of TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments
// (append_statement_sql_test.go) that slice P3 could not assert: a marker
// is bound as its decimal digits and the data as its text. An event's two
// markers are each replaced, inside a JSON string as well as as a number,
// and every column is stored as given. The event key, origin and expiry columns are bound at their own
// positions: an event whose values were bound in another order would be
// stored with them swapped.
#[tokio::test]
async fn given_markers_in_a_number_and_a_string_when_appended_then_each_is_replaced_and_every_column_is_stored_as_given()
 {
    // Given
    let table = AppendTable::new("bound_").await;
    let first = quote_event(
        "quote-1",
        "carrier-a",
        Some(datetime!(2030-01-02 03:04:05.25 UTC)),
    );
    let mut second = quote_event("quote-2", "carrier-b", None);
    let (in_number, in_string) = (1_234_567_890_123_456, 2_345_678_901_234_567);
    second.data = format!(r#"{{"accepted":{in_number},"note":"{in_string}"}}"#);
    second.markers = find_seq_ref_markers(
        second.data.as_bytes(),
        &[in_number, in_string].map(|marker| SeqRefMarker {
            marker,
            batch_index: 0,
            ..SeqRefMarker::default()
        }),
    )
    .expect("locate the markers");

    // When
    let seqs = table.append_seqs(&[first, second]).await;

    // Then
    let mut first_row = quote_row(seqs[0], "quote-1", "carrier-a");
    first_row.data = r#"{"price": "12.50", "carrier": "carrier-a"}"#.to_owned();
    first_row.erasure_expires_at = Some("2030-01-02 03:04:05.25".to_owned());
    first_row.origin_agent = "agent:carrier-a".to_owned();
    let mut second_row = quote_row(seqs[1], "quote-2", "carrier-b");
    second_row.data = format!(r#"{{"note": "{0}", "accepted": {0}}}"#, seqs[0]);
    assert_eq!(table.rows().await, vec![first_row, second_row]);
}

/// The row `quote_event` stores with no expiry, no agent and no data.
fn quote_row(seq: i64, id: &str, carrier: &str) -> StoredRow {
    StoredRow {
        seq,
        id: id.to_owned(),
        owner: "shipper-1".to_owned(),
        schema_type: "quote_requested_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: carrier.to_owned(),
        namespace: "quotes".to_owned(),
        data: String::new(),
        created: "2026-12-02 10:11:12.5".to_owned(),
        erasure_expires_at: None,
        origin_actor: format!("user:{carrier}"),
        origin_agent: String::new(),
    }
}

/// A quote request whose every column differs from the other events'.
fn quote_event(id: &str, carrier: &str, expires: Option<time::OffsetDateTime>) -> PreparedEvent {
    let payload = QuoteRequested {
        carrier: carrier.to_owned(),
        price: "12.50".to_owned(),
    };
    let origin = Origin::new(format!("user:{carrier}"));
    let mut params = EventParams::new("quote", carrier, payload)
        .with_owner("shipper-1")
        .with_namespace("quotes")
        .with_id(id);
    if let Some(expires_at) = expires {
        params = params
            .with_erasure(ErasureConfig {
                expires_at: Some(expires_at),
            })
            .with_origin(origin.with_agent(format!("agent:{carrier}")));
    } else {
        params = params.with_origin(origin);
    }
    super::prepared(0, params)
}

/// A carrier's quote request.
#[derive(serde::Serialize)]
struct QuoteRequested {
    carrier: String,
    price: String,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

// No Go test: Go's time.Now() has nanoseconds, lib/pq sends them as text
// and the server rounds to its microseconds. The creation time is sent as
// lib/pq's text, so it is rounded, not cut: .1234567 is stored as .123457
// and .9999996 carries into the next second, where encoding the values in
// the driver's binary format would cut them to .123456 and .999999.
#[tokio::test]
async fn given_a_creation_time_with_nanoseconds_when_appended_then_the_server_rounds_it_to_microseconds()
 {
    // Given
    let table = AppendTable::new("created_").await;
    let created = datetime!(2026-12-02 10:11:12.1234567 UTC);
    let expires = datetime!(2031-06-07 08:09:10.9999996 UTC);
    let mut event = test_event("rounded", "rounded");
    event.erasure_expires_at = Some(expires);

    // When
    table
        .appender()
        .append_batch(&[event], &|| created)
        .await
        .expect("the append succeeds");

    // Then
    let rows = table.rows().await;
    assert_eq!(rows[0].created, "2026-12-02 10:11:12.123457");
    assert_eq!(
        rows[0].erasure_expires_at.as_deref(),
        Some("2031-06-07 08:09:11")
    );
    assert_ne!(CREATED, created);
}

// Go: TestPostgresAddEventBatch_GivenAnEmptyBatch_WhenAppended_ThenReturnsNoSequences
// (append_get_by_seq_test.go), at the append: an empty batch runs nothing,
// so it succeeds on a client whose connection is closed and reads no
// clock.
#[tokio::test]
async fn given_an_empty_batch_when_appended_then_no_sequences_and_nothing_runs() {
    // Given
    let client = super::super::closed_client().await;
    let catalogue = crate::append::AppendCatalogue::default();
    let empty_batch_store = crate::append::Appender {
        client: &client,
        catalogue: &catalogue,
        table_name: &table_name("quotes"),
        statements: crate::append::Unprepared,
    };

    // When
    let appended = empty_batch_store
        .append_batch(&[], &|| panic!("no clock is read for an empty batch"))
        .await
        .expect("an empty batch succeeds");

    // Then
    assert!(appended.seqs.is_empty());
    assert!(appended.notify_failure.is_none());
}
