//! The store's buffer of recent events: Go's `postgresstore/buffer.go`, and
//! the parts of `shared_reader_buffer.go` and `buffer_erase.go` that use no
//! database. Nothing here locks: the shared reader, a later slice, is to hold
//! one [`reader_buffer::ReaderBuffer`] under its mutex.

use std::num::NonZeroUsize;

pub(crate) mod event_buffer;
pub(crate) mod reader_buffer;
pub(crate) mod stats;

#[cfg(test)]
pub(crate) mod tests;

/// The bound of a store's buffer of recent events when
/// [`PostgresStore::with_buffer_bytes`](crate::PostgresStore::with_buffer_bytes)
/// names none: 64 MiB of stored payload. Go: `DefaultBufferBytes`, chosen,
/// not measured (founder decision of 2026-10-12 in Go).
pub const DEFAULT_BUFFER_BYTES: NonZeroUsize = NonZeroUsize::MIN.saturating_add((64 << 20) - 1);
