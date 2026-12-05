//! What the store reports about its shared reader and buffer.

use std::ops::RangeInclusive;

use gotoes::Seq;

/// The state of the store's shared reader and buffer, read as one.
///
/// The default is an empty buffer whose reader covers no sequence.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::BufferStats;
///
/// fn describe(stats: &BufferStats) -> String {
///     let held = match &stats.held {
///         Some(held) => format!("quotes {} to {}", held.start(), held.end()),
///         None => "no quotes".to_owned(),
///     };
///     format!("{held} in {} bytes", stats.bytes)
/// }
///
/// assert_eq!(describe(&BufferStats::default()), "no quotes in 0 bytes");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BufferStats {
    /// The number of rows the buffer holds.
    pub entries: usize,
    /// The sum of the lengths of the stored payloads the buffer holds: the
    /// quantity the buffer's bound limits.
    pub bytes: usize,
    /// The lowest to the highest sequence the buffer holds; `None` when it
    /// holds none. Go's `OldestSeq` and `NewestSeq`, both zero when it
    /// holds none.
    pub held: Option<RangeInclusive<Seq>>,
    /// The contiguous watermark the reader has proven and read into the
    /// buffer; `None` while it covers no sequence, where Go's is zero.
    /// Every live stream reads at or below it.
    pub watermark: Option<Seq>,
}
