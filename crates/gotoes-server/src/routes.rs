//! The handlers of the routes, private to the crate: each reads the shared
//! state and the request, and answers with a success body or an error body
//! (`PROTOCOL.md` section 10).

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
