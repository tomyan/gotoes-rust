//! Uses the encoded payload and the two error details of slice B1 only
//! through the crate's public items.

use gotoes::{
    BatchContext, DrawMarkerError, EncodedPayload, EventBatch, EventParams, MIN_SEQ_REF_MARKER,
    PrepareCause, SeqRefMarker, StoreError, StoreErrorKind,
};
use serde_json::value::RawValue;
use time::OffsetDateTime;

const MARKER: i64 = MIN_SEQ_REF_MARKER + 3;

fn payload(
    data: &str,
    seq_refs: Vec<SeqRefMarker>,
) -> Result<EventParams<EncodedPayload>, serde_json::Error> {
    let data = RawValue::from_string(data.to_owned())?;
    let payload = EncodedPayload::new("quote_accepted_v1", data, seq_refs);
    Ok(EventParams::new("delivery", "delivery-1", payload))
}

fn reference(batch_index: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker: MARKER,
        batch_index,
        start: 0,
        end: 0,
    }
}

fn no_markers() -> Result<i64, DrawMarkerError> {
    Err(DrawMarkerError::MarkerSourceRepeats)
}

#[test]
fn given_only_public_items_then_an_encoded_payload_is_prepared_in_a_batch() {
    let accepted = payload(&format!(r#"{{"quote":{MARKER}}}"#), vec![reference(0)]).expect("JSON");
    assert_eq!(accepted.payload.schema_type(), "quote_accepted_v1");
    assert_eq!(accepted.payload.seq_refs(), [reference(0)]);
    assert_eq!(
        accepted.payload.data().get(),
        format!(r#"{{"quote":{MARKER}}}"#)
    );
    let mut batch = EventBatch::new();
    batch.push_encoded(payload("{}", Vec::new()).expect("JSON"));
    batch.push_encoded(accepted.clone());
    let mut context = BatchContext::new("carrier:acme", OffsetDateTime::UNIX_EPOCH, no_markers);
    let prepared: Vec<_> = batch
        .prepare(&mut context)
        .collect::<Result<_, _>>()
        .expect("prepared");
    assert_eq!(prepared[1].markers[0].start, 9);
    assert_eq!(prepared[1].schema_type, "quote_accepted_v1");
}

#[test]
fn given_only_public_items_then_a_repeated_marker_is_refused_with_its_position() {
    let mut batch = EventBatch::new();
    batch.push_encoded(payload("{}", Vec::new()).expect("JSON"));
    batch.push_encoded(
        payload(
            &format!(r#"{{"quote":{MARKER}}}"#),
            vec![reference(0), reference(0)],
        )
        .expect("JSON"),
    );
    let mut context = BatchContext::new("", OffsetDateTime::UNIX_EPOCH, no_markers);
    let refusal = batch
        .prepare(&mut context)
        .find_map(Result::err)
        .expect("refused");
    assert_eq!(
        refusal.cause(),
        &PrepareCause::MarkerRepeated { marker: MARKER }
    );
    assert_eq!(refusal.kind(), StoreErrorKind::InvalidSeqRef);
    assert_eq!(refusal.batch_position(), Some(1));
    assert_eq!(refusal.conflict_reason(), None);
}
