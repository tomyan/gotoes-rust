//! The store's cache of append statement shapes. Ported from Go's
//! `appendStatementCache` (`append_statement_cache.go`) at commit d9c89c7,
//! with founder decision 2: the cache keeps the 32 shapes used last, where
//! Go keeps the first 32 for the life of the store and runs every later
//! shape unprepared. An approved difference from Go, reported to Go
//! (`TIDY.md`, "Findings to report to Go", item 1).
//!
//! Each batch shape (the batch's size and the positions its references
//! name) is its own statement text. Go's reason for preparing it, from its
//! comment: planning the append statement cost about 0.7 ms and a prepared
//! statement's generic plan about 0.05 ms (measured by Go on 2026-10-11).
//! The statements themselves are kept on each connection by the
//! [`ConnectionSource`]; this cache holds which shapes are kept and the
//! order of their last use, and tells the source to stop keeping a shape it
//! evicts.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use tokio_postgres::Statement;
use tokio_postgres::types::Type;

use crate::ConnectionSource;

/// How many statement shapes the store keeps prepared. Go:
/// `maxPreparedAppendShapes`, which Go says is chosen, not measured:
/// workflow step batches have a handful of shapes.
pub(crate) const MAX_PREPARED_APPEND_SHAPES: usize = 32;

/// A statement shape: its text and the types of its parameters, the key
/// under which a connection keeps its statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shape {
    /// The statement's text.
    pub(crate) text: String,
    /// The types its parameters are declared with.
    pub(crate) types: Vec<Type>,
}

/// The shapes kept, the least recently used first. Go: `appendStatementCache`.
#[derive(Debug, Default)]
pub(crate) struct AppendStatementCache {
    /// At most [`MAX_PREPARED_APPEND_SHAPES`], each once. The lock is held
    /// only to reorder the list, never across an `await`.
    shapes: Mutex<VecDeque<Shape>>,
}

impl AppendStatementCache {
    /// The statement for `text`, with parameters of `types`, on
    /// `connection`, which `source` prepares there unless it keeps one.
    /// Once the source has answered, the shape is the most recently used;
    /// the shape this pushes past [`MAX_PREPARED_APPEND_SHAPES`], the least
    /// recently used, is evicted and `source` stops keeping it on every
    /// connection. Go: `appendStatementCache.prepared`.
    ///
    /// A shape whose preparing fails is not recorded and evicts nothing,
    /// as Go caches nothing then.
    pub(crate) async fn statement<S: ConnectionSource>(
        &self,
        source: &S,
        connection: &S::Connection,
        text: &str,
        types: &[Type],
    ) -> Result<Statement, tokio_postgres::Error> {
        let statement = source.prepare_cached(connection, text, types).await?;
        if let Some(evicted) = self.record_use(text, types) {
            source.remove_cached(&evicted.text, &evicted.types);
        }
        Ok(statement)
    }

    /// Makes the shape the most recently used, and returns the shape
    /// evicted to keep the bound, if one is.
    fn record_use(&self, text: &str, types: &[Type]) -> Option<Shape> {
        let mut shapes = self.shapes.lock().unwrap_or_else(PoisonError::into_inner);
        let used = match shapes
            .iter()
            .position(|shape| shape.text == text && shape.types == types)
        {
            Some(index) => shapes.remove(index),
            None => None,
        };
        shapes.push_back(used.unwrap_or_else(|| Shape {
            text: text.to_owned(),
            types: types.to_vec(),
        }));
        if shapes.len() > MAX_PREPARED_APPEND_SHAPES {
            shapes.pop_front()
        } else {
            None
        }
    }
}
