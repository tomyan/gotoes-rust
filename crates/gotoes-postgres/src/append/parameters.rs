//! The values bound to the append statement's parameters.
//!
//! Go passes each value to lib/pq, which sends every parameter as text and
//! lets the server give each its type: `$1::timestamptz` makes the creation
//! time a `timestamptz`, which the server reads from lib/pq's text. Here
//! every parameter is declared `text` and sent as that same text; where the
//! statement casts it (`::timestamptz`, `::text`), the server reads it with
//! the same input function. Each value is an `Option<String>`: `None` is
//! NULL.

use time::OffsetDateTime;

use super::prepared::PreparedBatchEvent;
// The tests of `pq_timestamp` are in `append::tests` and import it from
// here.
pub(super) use crate::pq_text::pq_timestamp;

/// The values of the statement's parameters, in the order
/// [`append_statement_text`](crate::append_statement_sql::append_statement_text)
/// numbers them: the creation time, then for each event its ten column
/// values followed by its markers. Go: the `args` `buildAppendStatement`
/// collects. A marker is its decimal digits; the data is its text; an
/// absent erasure time is NULL and an absent origin agent the empty
/// string, as in Go.
pub(crate) fn parameter_values(
    batch: &[PreparedBatchEvent<'_>],
    created: OffsetDateTime,
) -> Vec<Option<String>> {
    let mut values = vec![Some(pq_timestamp(created))];
    for batch_event in batch {
        let event = batch_event.event;
        let key = &event.key;
        values.extend([
            Some(key.id.clone()),
            Some(key.owner.clone()),
            Some(event.schema_type.clone()),
            Some(key.aggregate_type.clone()),
            Some(key.aggregate_id.clone()),
            Some(key.namespace.clone()),
            Some(event.data.clone()),
            event.erasure_expires_at.map(pq_timestamp),
            Some(event.origin.actor.clone()),
            Some(event.origin.agent.clone().unwrap_or_default()),
        ]);
        values.extend(
            event
                .markers
                .iter()
                .map(|marker| Some(marker.marker.to_string())),
        );
    }
    values
}
