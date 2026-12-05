//! The values bound to the append statement's parameters.
//!
//! Go passes each value to lib/pq, which sends every parameter as text and
//! lets the server give each its type: `$1::timestamptz` makes the creation
//! time a `timestamptz`, which the server reads from lib/pq's text. Here
//! every parameter is declared `text` and sent as that same text; where the
//! statement casts it (`::timestamptz`, `::text`), the server reads it with
//! the same input function. Each value is an `Option<String>`: `None` is
//! NULL.

use gotoes::PreparedEvent;
use time::OffsetDateTime;

use super::prepared::PreparedBatchEvent;
use crate::append_statement_sql::{AppendColumn, AppendParameter};
// The tests of `pq_timestamp` are in `append::tests` and import it from
// here.
pub(super) use crate::pq_text::pq_timestamp;

/// The value of each of `parameters`, in order: the statement's
/// parameters as
/// [`append_statement_text`](crate::append_statement_sql::append_statement_text)
/// describes them for `batch`, so
/// that each value is the one its description names. Go: the `args`
/// `buildAppendStatement` collects. A marker is its decimal digits; the
/// data is its text; an absent erasure time is NULL and an absent origin
/// agent the empty string, as in Go.
///
/// A parameter names an event and a marker by position, and
/// `append_statement_text` makes them from this batch, so every position
/// is in it; one that is not panics.
pub(crate) fn parameter_values(
    parameters: &[AppendParameter],
    batch: &[PreparedBatchEvent<'_>],
    created: OffsetDateTime,
) -> Vec<Option<String>> {
    parameters
        .iter()
        .map(|parameter| match *parameter {
            AppendParameter::Created => Some(pq_timestamp(created)),
            AppendParameter::Column { column, event } => column_value(batch[event].event, column),
            AppendParameter::Marker { event, marker } => {
                Some(batch[event].event.markers[marker].marker.to_string())
            }
        })
        .collect()
}

/// The value of `column` for `event`.
fn column_value(event: &PreparedEvent, column: AppendColumn) -> Option<String> {
    let key = &event.key;
    match column {
        AppendColumn::Id => Some(key.id.clone()),
        AppendColumn::Owner => Some(key.owner.clone()),
        AppendColumn::SchemaType => Some(event.schema_type.clone()),
        AppendColumn::AggregateType => Some(key.aggregate_type.clone()),
        AppendColumn::AggregateId => Some(key.aggregate_id.clone()),
        AppendColumn::Namespace => Some(key.namespace.clone()),
        AppendColumn::Data => Some(event.data.clone()),
        AppendColumn::ErasureExpiresAt => event.erasure_expires_at.map(pq_timestamp),
        AppendColumn::OriginActor => Some(event.origin.actor.clone()),
        AppendColumn::OriginAgent => Some(event.origin.agent.clone().unwrap_or_default()),
    }
}
