//! A closure as a filter/map: Go's `EventFilterMapFunc`.

use std::fmt;
use std::future::Future;

use gotoes::EventMetadata;
use serde_json::value::RawValue;

use crate::EventFilterMap;

/// A closure as an [`EventFilterMap`]; made by [`filter_map_fn`].
#[derive(Clone, Copy)]
pub struct FilterMapFn<F>(F);

/// The closure `f` as an [`EventFilterMap`]. Its bound gives the closure
/// its argument types. The closure's future cannot borrow the arguments:
/// the closure reads what it needs before making the future.
///
/// # Examples
///
/// A carrier reads only its own quotes; each quote of another carrier is
/// left out:
///
/// ```
/// use std::convert::Infallible;
///
/// use gotoes_authorise::{EventFilterMap, filter_map_fn};
///
/// fn takes(filter_map: impl EventFilterMap<String>) {}
///
/// takes(filter_map_fn(|carrier: &String, metadata, data| {
///     let own = metadata.owner == *carrier;
///     std::future::ready(Ok::<_, Infallible>(own.then_some(data)))
/// }));
/// ```
pub fn filter_map_fn<C, F, Fut, E>(f: F) -> FilterMapFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C, &EventMetadata, Box<RawValue>) -> Fut + Send + Sync,
    Fut: Future<Output = Result<Option<Box<RawValue>>, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    FilterMapFn(f)
}

impl<C, F, Fut, E> EventFilterMap<C> for FilterMapFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C, &EventMetadata, Box<RawValue>) -> Fut + Send + Sync,
    Fut: Future<Output = Result<Option<Box<RawValue>>, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    type Error = E;

    fn filter_map(
        &self,
        subscriber: &C,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> impl Future<Output = Result<Option<Box<RawValue>>, E>> + Send {
        (self.0)(subscriber, metadata, data)
    }
}

/// Writes the type's name only: a closure has no `Debug`.
impl<F> fmt::Debug for FilterMapFn<F> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("FilterMapFn").finish_non_exhaustive()
    }
}
