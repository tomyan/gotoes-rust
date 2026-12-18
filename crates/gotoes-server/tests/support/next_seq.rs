//! The sequence of a client stream's next event, which the stream suite,
//! the shutdown suite and `gotoes-postgres`'s served shutdown tests read
//! (twelfth factoring review, finding 146). Each includes this file with
//! `#[path]`.

use std::time::Duration;

use futures_core::Stream;
use gotoes::StreamEvent;

/// The sequence of the next item of `stream`, which must be an event
/// within `within`.
pub(crate) async fn next_seq<St>(stream: &mut St, within: Duration) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    let item = gotoes_testkit::next_within(stream, within)
        .await
        .expect("an item within its deadline");
    item.expect("an event, not an error")
        .event
        .metadata
        .seq
        .get()
}
