//! The events of a `latest_n` query's window, read through the read
//! scope's filter/map before the route writes the window (`MAPPING.md`,
//! slice Q2): the store's window counts the events the store sends, and
//! the caller is sent only those the filter/map passes.

use std::future::poll_fn;

use futures_core::Stream;
use gotoes::StreamEvent;

use super::{Served, Visible};

impl<St, E> Visible<St>
where
    St: Stream<Item = Result<StreamEvent, E>>,
{
    /// Reads the next `count` events of the store's stream through the
    /// filter/map, or fewer when the stream ends first, and holds those it
    /// passes, up to the limit this stream counts; the held events are
    /// yielded first. Stops reading once the limit is reached. Without a
    /// filter/map nothing is read. The first error, the store's or the
    /// filter/map's, is returned.
    pub(crate) async fn read_held(&mut self, count: u32) -> Result<(), Served<E>> {
        let Some(filter_map) = self.filter_map.clone() else {
            return Ok(());
        };
        let limit = self.remaining.unwrap_or(u32::MAX);
        for _ in 0..count {
            if self.held.len() >= usize::try_from(limit).unwrap_or(usize::MAX) {
                break;
            }
            let Some(events) = self.events.as_mut() else {
                break;
            };
            let item = match poll_fn(|context| events.as_mut().poll_next(context)).await {
                Some(Ok(item)) => item,
                Some(Err(error)) => return Err(Served::Store(error)),
                None => break,
            };
            match filter_map.apply(item.event).await {
                Ok(Some(event)) => self.held.push_back(StreamEvent {
                    event,
                    state: item.state,
                }),
                Ok(None) => {}
                Err(error) => return Err(Served::FilterMap(error)),
            }
        }
        Ok(())
    }

    /// The events held, in order.
    pub(crate) fn held(&self) -> impl Iterator<Item = &StreamEvent> {
        self.held.iter()
    }
}
