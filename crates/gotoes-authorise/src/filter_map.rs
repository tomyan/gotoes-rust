//! The filter/map a read scope may apply to each event its grant selects:
//! it leaves an event out, or replaces its data. Go:
//! `authorise/filter_map.go`.

mod error;

#[cfg(test)]
mod tests;

use std::convert::Infallible;
use std::future::Future;

use gotoes::{Event, EventMetadata};
use serde_json::value::RawValue;

pub use crate::adapters::{FilterMapFn, filter_map_fn};
pub(crate) use error::FilterMapError;

/// Leaves out, or replaces the data of, each event a read grant selects,
/// after the store has read it.
///
/// The callback is given the event's metadata by shared reference and its
/// data by value. It returns `None` to leave the event out, or the data to
/// deliver with the metadata it was given. It cannot change the metadata
/// or add an event: Go's rule, which Go checks as each event is read, is
/// here a rule of the types. Stable predicates belong in the grant's
/// filters, which the store applies before the callback.
///
/// # Examples
///
/// A carrier is shown other carriers' quotes with the price taken out:
///
/// ```
/// use gotoes::EventMetadata;
/// use gotoes_authorise::EventFilterMap;
/// use serde_json::value::RawValue;
///
/// struct HideOthersPrices;
///
/// impl EventFilterMap<String> for HideOthersPrices {
///     type Error = serde_json::Error;
///
///     async fn filter_map(
///         &self,
///         carrier: &String,
///         metadata: &EventMetadata,
///         data: Box<RawValue>,
///     ) -> Result<Option<Box<RawValue>>, serde_json::Error> {
///         if metadata.owner == *carrier {
///             return Ok(Some(data));
///         }
///         RawValue::from_string(r#"{"price":null}"#.to_owned()).map(Some)
///     }
/// }
/// ```
///
/// The metadata cannot be changed:
///
/// ```compile_fail,E0594
/// use std::convert::Infallible;
///
/// use gotoes::EventMetadata;
/// use gotoes_authorise::EventFilterMap;
/// use serde_json::value::RawValue;
///
/// struct TakeOver;
///
/// impl EventFilterMap<String> for TakeOver {
///     type Error = Infallible;
///
///     async fn filter_map(
///         &self,
///         _: &String,
///         metadata: &EventMetadata,
///         data: Box<RawValue>,
///     ) -> Result<Option<Box<RawValue>>, Infallible> {
///         metadata.owner = "carrier:south".to_owned();
///         Ok(Some(data))
///     }
/// }
/// ```
///
/// Nor can the erasure time inside it (Go's isolation tests,
/// `authorise/filter_map_isolation_test.go`):
///
/// ```compile_fail,E0596
/// use std::convert::Infallible;
///
/// use gotoes::EventMetadata;
/// use gotoes_authorise::EventFilterMap;
/// use serde_json::value::RawValue;
///
/// struct Extend;
///
/// impl EventFilterMap<String> for Extend {
///     type Error = Infallible;
///
///     async fn filter_map(
///         &self,
///         _: &String,
///         metadata: &EventMetadata,
///         data: Box<RawValue>,
///     ) -> Result<Option<Box<RawValue>>, Infallible> {
///         if let Some(erasure) = metadata.erasure.as_mut() {
///             erasure.expires_at = None;
///         }
///         Ok(Some(data))
///     }
/// }
/// ```
pub trait EventFilterMap<C: ?Sized + Sync>: Send + Sync {
    /// Why the callback failed; the read fails with it.
    type Error: std::error::Error + Send + Sync + 'static;

    /// The data to deliver for the event of `metadata`, or `None` to leave
    /// it out of `subscriber`'s read.
    fn filter_map(
        &self,
        subscriber: &C,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> impl Future<Output = Result<Option<Box<RawValue>>, Self::Error>> + Send;
}

/// The filter/map of a scope that has none. No value of it exists, so the
/// `filter_map` of a [`ReadScope<NoFilterMap>`](crate::ReadScope) is
/// always `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoFilterMap {}

impl<C: ?Sized + Sync> EventFilterMap<C> for NoFilterMap {
    type Error = Infallible;

    /// Cannot be called: no value of `NoFilterMap` exists. Written to
    /// return a future rather than as `async fn`, so that the body is the
    /// future and not its output: a replaced output (`Ok(None)`) would be
    /// a change no test can observe, since the method is never called.
    fn filter_map(
        &self,
        _: &C,
        _: &EventMetadata,
        _: Box<RawValue>,
    ) -> impl Future<Output = Result<Option<Box<RawValue>>, Infallible>> + Send {
        let never = *self;
        async move { match never {} }
    }
}

/// Applies `filter_map` to one event read for `subscriber`: Go's
/// `filterMapStream.apply`. The event delivered holds the metadata it was
/// read with and the callback's data.
///
/// # Errors
///
/// [`FilterMapError`], holding the callback's error.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the authorised client, a later slice of area C, calls it; until then only its tests do. `FilterMapError` is used only here, so rustc does not report it either"
    )
)]
pub(crate) async fn filter_map_event<C, M>(
    filter_map: &M,
    subscriber: &C,
    event: Event,
) -> Result<Option<Event>, FilterMapError<M::Error>>
where
    C: ?Sized + Sync,
    M: EventFilterMap<C>,
{
    let Event { metadata, data } = event;
    let mapped = filter_map
        .filter_map(subscriber, &metadata, data)
        .await
        .map_err(FilterMapError)?;
    Ok(mapped.map(|data| Event { metadata, data }))
}
