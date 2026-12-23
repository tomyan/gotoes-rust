//! The handlers of the routes, private to the crate: each reads the shared
//! state and the request, and answers with a success body or an error body
//! (`PROTOCOL.md` section 10).

use std::sync::Arc;

use http::request::Parts;

use crate::authorisation::Authorisation;
use crate::shutdown::Shutdown;
use crate::{Observation, RequestLimits, StreamSettings};

mod append;
mod authorised;
mod body;
mod error_body;
mod filter_limits;
mod health;
mod parameter;
mod query;
mod read;
mod stream;
mod visible;
mod window;

#[cfg(test)]
mod append_tests;
#[cfg(test)]
mod authorised_read_tests;
#[cfg(test)]
mod authorised_support_tests;
#[cfg(test)]
mod authorised_write_tests;
#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod error_body_detail_tests;
#[cfg(test)]
mod error_body_tests;
#[cfg(test)]
mod health_tests;
#[cfg(test)]
mod limit_tests;
#[cfg(test)]
mod query_start_tests;
#[cfg(test)]
mod query_tests;
#[cfg(test)]
mod read_support_tests;
#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod scripted_answer_tests;
#[cfg(test)]
mod scripted_tests;
#[cfg(test)]
mod shutdown_tests;
#[cfg(test)]
mod start_time_tests;
#[cfg(test)]
mod support_tests;
#[cfg(test)]
mod wait_tests;

pub(crate) use append::{append, append_batch};
pub(crate) use error_body::not_found;
pub(crate) use health::health;
pub(crate) use query::query;
pub(crate) use read::{event, wait};
pub(crate) use stream::stream;

/// The observer the stream route reports to (`Server::with_observer`).
pub(crate) type Observer = dyn Fn(&Parts, Observation) + Send + Sync;

/// What every route reads.
pub(crate) struct Shared<S> {
    pub(crate) store: Arc<S>,
    pub(crate) limits: RequestLimits,
    /// The heartbeat, the maximum duration and the write timeout of a
    /// stream connection.
    pub(crate) stream: StreamSettings,
    /// The resolvers, when the server is authorised.
    pub(crate) authorisation: Option<Arc<dyn Authorisation>>,
    /// The observer of stream connections, when one is set.
    pub(crate) observer: Option<Arc<Observer>>,
    /// Whether the streams and waits are ended, shared with the server's
    /// clones.
    pub(crate) shutdown: Arc<Shutdown>,
}
