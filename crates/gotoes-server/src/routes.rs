//! The handlers of the routes, private to the crate: each reads the shared
//! state and the request, and answers with a success body or an error body
//! (`PROTOCOL.md` section 10).

use std::sync::Arc;

use crate::{RequestLimits, StreamSettings};

mod append;
mod body;
mod error_body;
mod one_line;
mod query;
mod stream;

#[cfg(test)]
mod append_tests;
#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod error_body_detail_tests;
#[cfg(test)]
mod error_body_tests;
#[cfg(test)]
mod query_tests;
#[cfg(test)]
mod scripted_answer_tests;
#[cfg(test)]
mod scripted_tests;
#[cfg(test)]
mod support_tests;

pub(crate) use append::{append, append_batch};
pub(crate) use error_body::not_found;
pub(crate) use query::query;
pub(crate) use stream::stream;

/// What every route reads. Phase C adds the authorisation resolvers here,
/// so no route's signature changes.
pub(crate) struct Shared<S> {
    pub(crate) store: Arc<S>,
    pub(crate) limits: RequestLimits,
    /// The heartbeat and the maximum duration of a stream connection.
    pub(crate) stream: StreamSettings,
}
