//! The store's buffer of recent events: Go's `postgresstore/buffer.go`, and
//! the parts of `shared_reader_buffer.go` and `buffer_erase.go` that use no
//! database. Nothing here locks: the shared reader, a later slice, is to hold
//! one [`reader_buffer::ReaderBuffer`] under its mutex.

pub(crate) mod event_buffer;
pub(crate) mod reader_buffer;
pub(crate) mod stats;

#[cfg(test)]
pub(crate) mod tests;

/// The bound a store's buffer has when its configuration names none: 64 MiB
/// of stored payload (Go's `DefaultBufferBytes`).
pub(crate) const DEFAULT_BUFFER_BYTES: usize = 64 << 20;
