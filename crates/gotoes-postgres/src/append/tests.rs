//! Tests of the append's parts that need no database. The tests that run
//! the statement are in `crate::database_tests::append_tests`.

mod parameter_tests;
mod prepare_tests;
mod result_tests;
mod text_tests;

use gotoes::{EventKey, Origin, PreparedEvent, SeqRefMarker, find_seq_ref_markers};

/// An event of the quote domain with `data` and the markers given, each
/// located in `data` and naming its position. Built by hand, not with
/// `PreparedEvent::prepare`: these tests need data `prepare` does not
/// write (a marker inside a string, a marker the payload's encoding would
/// not hold, data that is not a payload's encoding at all).
fn quote_event(id: &str, data: &str, references: &[(i64, usize)]) -> PreparedEvent {
    let markers: Vec<SeqRefMarker> = references
        .iter()
        .map(|&(marker, batch_index)| SeqRefMarker {
            marker,
            batch_index,
            ..SeqRefMarker::default()
        })
        .collect();
    PreparedEvent {
        key: EventKey {
            owner: "shipper-1".to_owned(),
            namespace: "quotes".to_owned(),
            aggregate_type: "quote".to_owned(),
            aggregate_id: "quote-1".to_owned(),
            id: id.to_owned(),
        },
        schema_type: "quote_requested_v1".to_owned(),
        data: data.to_owned(),
        erasure_expires_at: None,
        origin: Origin::default(),
        markers: find_seq_ref_markers(data.as_bytes(), &markers).expect("locate the markers"),
    }
}
