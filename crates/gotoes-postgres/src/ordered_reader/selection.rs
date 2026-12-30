//! What a historical read or a live stream selects: Go's `filters`,
//! `options` and `boundary` of `orderedReader` at `8fb72a1`.

use std::num::NonZeroU32;

use gotoes::{Filter, Seq, Start};

/// What the read selects, fixed when it is made.
#[derive(Debug, Clone)]
pub(crate) struct Selection {
    /// The filters.
    pub(crate) filters: Vec<Filter>,
    /// Where the read starts, its time start resolved.
    pub(crate) start: Start,
    /// The highest sequence the read returns.
    pub(crate) to_seq: Option<Seq>,
    /// The sequence a read with `at_least` must include.
    pub(crate) at_least: Option<Seq>,
    /// The one boundary of a read that starts at the latest event of a
    /// schema type (founder decision 103); `None` until resolved.
    pub(crate) boundary: Option<Boundary>,
    /// The most events the read returns (`QueryOptions::limit`).
    pub(crate) limit: Option<NonZeroU32>,
}

impl Selection {
    /// The sequence of the read's boundary once resolved, `None` when it
    /// has none or is not yet resolved: a read with no boundary selects
    /// what its filters accept from the first event.
    pub(crate) fn resolved_boundary(&self) -> Option<Seq> {
        self.boundary.and_then(|boundary| boundary.0)
    }
}

/// The boundary of a read from the latest event of a schema type, once
/// resolved: the latest event of the type, at or below the read's
/// `to_seq`, that some filter accepts with its schema types left out (any
/// event of the type with no filters), or `None` when there is none
/// (founder decision 103). Go: `orderedReader.boundary` at `8fb72a1`,
/// whose 0 is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Boundary(pub(crate) Option<Seq>);
