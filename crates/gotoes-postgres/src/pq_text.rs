//! The text lib/pq v1.10.9 sends for a parameter. lib/pq sends every
//! parameter as text and lets the server give it its type, so the store
//! sends each value as that same text.

use std::fmt::Write as _;

use time::{Month, OffsetDateTime};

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

/// A parameter value sent in the text format, as lib/pq sends every value,
/// whatever type the statement declares for its parameter: the server reads
/// the text with that type's input function, as it reads what Go sends.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the checkpoint's insert sends it, which the store's readers, slices E3 and E5, call; until then only its tests do"
    )
)]
#[derive(Debug)]
pub(crate) struct PqText<'a>(pub(crate) &'a str);

impl tokio_postgres::types::ToSql for PqText<'_> {
    fn to_sql(
        &self,
        _: &tokio_postgres::types::Type,
        out: &mut tokio_postgres::types::private::BytesMut,
    ) -> Result<tokio_postgres::types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        out.extend_from_slice(self.0.as_bytes());
        Ok(tokio_postgres::types::IsNull::No)
    }

    fn accepts(_: &tokio_postgres::types::Type) -> bool {
        true
    }

    fn encode_format(&self, _: &tokio_postgres::types::Type) -> tokio_postgres::types::Format {
        tokio_postgres::types::Format::Text
    }

    tokio_postgres::types::to_sql_checked!();
}
