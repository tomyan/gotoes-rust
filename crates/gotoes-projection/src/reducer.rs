//! The state transition of a projection. Go: `Reducer[S]` of
//! `reducer.go`.

use gotoes::Event;

/// A deterministic state transition for an event projection.
///
/// An implementation must be pure with respect to its inputs,
/// deterministic, and independent of wall-clock time, random values and
/// network calls. It must tolerate at-least-once replay; [`Fold`] provides
/// this by applying only the sequences after the last one reduced.
///
/// A reducer must use a new application-defined version when the shape of
/// its state or its reading of an event changes. The version can be
/// exposed by a method of the reducer's own; it is not part of this trait.
///
/// The event's payload is the stored JSON; the reducer decodes it, with
/// `serde_json` or a [`gotoes::Registry`].
///
/// [`Fold`]: crate::Fold
///
/// # Examples
///
/// The lowest price quoted for a delivery, in pence:
///
/// ```
/// use gotoes::Event;
/// use gotoes_projection::Reducer;
///
/// #[derive(serde::Deserialize)]
/// struct QuoteReceived {
///     price_pence: u64,
/// }
///
/// struct LowestQuote;
///
/// impl Reducer for LowestQuote {
///     type State = Option<u64>;
///     type Error = serde_json::Error;
///
///     fn initial(&self) -> Option<u64> {
///         None
///     }
///
///     fn reduce(&self, lowest: &Option<u64>, event: &Event) -> Result<Option<u64>, Self::Error> {
///         let quote: QuoteReceived = serde_json::from_str(event.data.get())?;
///         Ok(Some(lowest.map_or(quote.price_pence, |lowest| lowest.min(quote.price_pence))))
///     }
/// }
///
/// assert_eq!(LowestQuote.initial(), None);
/// ```
pub trait Reducer {
    /// The projection's state.
    type State;
    /// The error of a reduction that fails.
    type Error;

    /// The state before any event is reduced. Go: `Initial`.
    fn initial(&self) -> Self::State;

    /// The state after `event`, from `state`, the state before it. A
    /// failure leaves `state` as it was. Go: `Reduce`.
    ///
    /// # Errors
    ///
    /// The reducer's own, when it cannot read `event`.
    fn reduce(&self, state: &Self::State, event: &Event) -> Result<Self::State, Self::Error>;
}

impl<R: Reducer + ?Sized> Reducer for &R {
    type State = R::State;
    type Error = R::Error;

    fn initial(&self) -> Self::State {
        (**self).initial()
    }

    fn reduce(&self, state: &Self::State, event: &Event) -> Result<Self::State, Self::Error> {
        (**self).reduce(state, event)
    }
}
