//! What the store reports about its shared reader and buffer.

/// The state of the store's shared reader and buffer, read as one.
///
/// Every field is zero for a store that has not been started. Only the
/// store makes one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BufferStats {
    /// The number of rows the buffer holds.
    pub entries: usize,
    /// The sum of the lengths of the stored payloads the buffer holds: the
    /// quantity the buffer's bound limits.
    pub bytes: usize,
    /// The lowest sequence the buffer holds; zero when it holds none.
    pub oldest_seq: i64,
    /// The highest sequence the buffer holds; zero when it holds none.
    pub newest_seq: i64,
    /// The contiguous watermark the reader has proven and read into the
    /// buffer. Every live stream reads at or below it.
    pub watermark: i64,
}
