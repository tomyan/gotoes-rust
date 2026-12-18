//! How the client resumes a query that was cut off, chosen per query
//! (founder decisions 87 and 90; `PROTOCOL.md` section 6).

#[cfg(test)]
mod tests;

/// How a [`Client`](crate::Client) resumes a historical query that was cut
/// off, chosen per query with
/// [`Client::query_events_with`](crate::Client::query_events_with).
///
/// [`top_up_to_n`](Self::top_up_to_n) changes how a query with
/// [`Start::LatestN`](gotoes::Start::LatestN) is resumed; it changes
/// nothing for a query without it, or for a live stream.
///
/// `#[non_exhaustive]`: made with [`Default`] and the `with_*` methods.
///
/// # Examples
///
/// The latest five quotes for a delivery, topped up with quotes received
/// while the query was resumed when fewer than five were stored:
///
/// ```
/// use gotoes_client::RetryStrategy;
///
/// let retry = RetryStrategy::default().with_top_up_to_n(true);
/// assert!(retry.top_up_to_n);
/// assert!(!RetryStrategy::default().top_up_to_n);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetryStrategy {
    /// Whether a cut-off `latest_n` query is resumed with what its
    /// `latest_n` and `limit` leave, so that events appended since the
    /// query started make up the count when fewer than `n` were selected.
    /// False, the default: it is resumed to the last sequence of the
    /// window its first response reported, so that an interruption does
    /// not change the events it yields.
    pub top_up_to_n: bool,
}

impl RetryStrategy {
    /// This strategy with [`top_up_to_n`](Self::top_up_to_n) set to
    /// `top_up_to_n`.
    #[must_use]
    pub const fn with_top_up_to_n(mut self, top_up_to_n: bool) -> Self {
        self.top_up_to_n = top_up_to_n;
        self
    }
}
