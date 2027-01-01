//! The named checks, and the answer each gives: `200` with what it saw, or
//! `500` with the first thing that was not as expected. Each check is run
//! on an object of its own, which the runner names, unless its name says
//! it reads what an earlier check stored.

use std::future::Future;
use std::pin::Pin;

use gotoes_durableobject::{DurableObjectStore, OpenError};
use worker::{Request, Response, Result, State, Url};

pub(crate) mod alarm;
mod append;
mod clock;
mod columns;
mod faults;
mod limits;
mod live;
mod queries;
mod reopen;
mod seed;
mod support;

use support::Outcome;

/// What a check is given: the object's state and store, and the request's
/// URL.
pub(crate) struct Call<'a> {
    /// The object's state, for its storage.
    pub(crate) state: &'a State,
    /// The store the object's constructor opened.
    pub(crate) store: &'a DurableObjectStore,
    /// The request's URL, for its query.
    pub(crate) url: &'a Url,
}

/// A check's run.
type Check = for<'a> fn(&'a Call<'a>) -> Pin<Box<dyn Future<Output = Outcome> + 'a>>;

/// Every check, by name.
const CHECKS: [(&str, Check); 24] = [
    ("append", |call| Box::pin(append::append(call.store))),
    ("duplicates", |call| {
        Box::pin(append::duplicates(call.store))
    }),
    ("erase", |call| Box::pin(append::erase(call.store))),
    ("snapshot", |call| Box::pin(append::snapshot(call.store))),
    ("queries", |call| Box::pin(queries::starts(call.store))),
    ("filters", |call| Box::pin(queries::filters(call.store))),
    ("live", |call| Box::pin(live::live(call.store))),
    ("reopen-write", |call| Box::pin(reopen::write(call))),
    ("reopen-read", |call| Box::pin(reopen::read_back(call))),
    ("seed", |call| Box::pin(seed::seeded(call))),
    ("size", |call| Box::pin(limits::size(call))),
    ("cap", |call| Box::pin(limits::cap(call.store))),
    ("integers", |call| Box::pin(limits::integers(call))),
    ("alarm-set", |call| Box::pin(alarm::set(call))),
    ("alarm-own", |call| Box::pin(alarm::own(call))),
    ("alarm-arm", |call| Box::pin(alarm::arm(call))),
    ("alarm-record", |call| Box::pin(alarm::record(call.state))),
    ("columns", |call| Box::pin(columns::wrong_types(call))),
    ("rollback", |call| Box::pin(faults::rollback(call))),
    ("retry", |call| Box::pin(faults::retry(call))),
    ("rows", |call| Box::pin(columns::not_written(call))),
    ("clock", |_| Box::pin(clock::workers())),
    ("system-clock", |_| Box::pin(async { clock::system() })),
    ("nothing", |_| {
        Box::pin(async { Ok("the object answered".to_owned()) })
    }),
];

/// Runs the check the last segment of `request`'s path names, on `store`,
/// the object's store, and `state`, the object's state.
pub(crate) async fn answer(
    state: &State,
    store: &std::result::Result<DurableObjectStore, OpenError>,
    request: &Request,
) -> Result<Response> {
    let url = request.url()?;
    let name = url.path_segments().and_then(Iterator::last).unwrap_or("");
    let outcome = match (store, CHECKS.iter().find(|(check, _)| *check == name)) {
        (Err(error), _) => Err(format!("the store did not open: {error:?}")),
        (Ok(_), None) => Err(format!("no check is named {name:?}")),
        (Ok(store), Some((_, check))) => {
            let call = Call {
                state,
                store,
                url: &url,
            };
            check(&call).await
        }
    };
    match outcome {
        Ok(seen) => Response::ok(seen),
        Err(failure) => Response::error(failure, 500),
    }
}
