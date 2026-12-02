//! The values bound to the append statement's parameters.
//!
//! Go passes each value to lib/pq, which sends every parameter as text and
//! lets the server give each its type: `$1::timestamptz` makes the creation
//! time a `timestamptz`, which the server reads from lib/pq's text. Here
//! every parameter is declared `text` and sent as that same text; where the
//! statement casts it (`::timestamptz`, `::text`), the server reads it with
//! the same input function. Each value is an `Option<String>`: `None` is
//! NULL.

use std::fmt::Write as _;

use time::{Month, OffsetDateTime};

use super::prepared::PreparedBatchEvent;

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
            Some(event.origin.agent.clone()),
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

/// `time` as lib/pq v1.10.9 writes a `time.Time` parameter
/// (`FormatTimestamp`, `encode.go`): the layout
/// `2006-01-02 15:04:05.999999999Z07:00` in the time's own offset, the
/// fraction without trailing zeros and with no point when it is zero, then
/// `:` and the offset's seconds when it has any. A year of 0 or before is
/// written as the year `1 - year` with ` BC` after it, the date moved by
/// Go's `AddDate`, which takes 29 February to 1 March because the year it
/// lands in is never a leap year.
pub(crate) fn pq_timestamp(time: OffsetDateTime) -> String {
    let (year, month, day, bc) = pq_date(time);
    let mut text = format!(
        "{year:04}-{:02}-{day:02} {:02}:{:02}:{:02}",
        u8::from(month),
        time.hour(),
        time.minute(),
        time.second()
    );
    let nanoseconds = time.nanosecond();
    if nanoseconds != 0 {
        let fraction = format!("{nanoseconds:09}");
        let _ = write!(text, ".{}", fraction.trim_end_matches('0'));
    }
    text.push_str(&pq_offset(time.offset().whole_seconds()));
    if bc {
        text.push_str(" BC");
    }
    text
}

/// The year, month and day lib/pq writes, and whether it adds ` BC`.
fn pq_date(time: OffsetDateTime) -> (i32, Month, u8, bool) {
    let year = time.year();
    if year > 0 {
        return (year, time.month(), time.day(), false);
    }
    // Go: t.AddDate(-year*2+1, 0, 0), which lands in the year 1 - year,
    // one more than a multiple of four, so never a leap year: Go's
    // normalisation takes 29 February to 1 March.
    if time.month() == Month::February && time.day() == 29 {
        return (1 - year, Month::March, 1, true);
    }
    (1 - year, time.month(), time.day(), true)
}

/// The offset as Go's `Z07:00` writes it, then lib/pq's seconds. Go takes
/// the sign from the offset in whole minutes, truncated towards zero, so an
/// offset of less than a minute west of UTC is written with `+`; lib/pq
/// writes the seconds without a sign.
fn pq_offset(seconds: i32) -> String {
    if seconds == 0 {
        return "Z".to_owned();
    }
    let minutes = seconds / 60;
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.abs();
    let mut text = format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60);
    let remainder = (seconds % 60).abs();
    if remainder != 0 {
        let _ = write!(text, ":{remainder:02}");
    }
    text
}
