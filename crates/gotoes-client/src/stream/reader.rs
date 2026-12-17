//! What a stream reads its items from.

use std::collections::VecDeque;

use gotoes::StreamEvent;

use super::Item;
use super::historical::Historical;
use super::live::Live;
use crate::Error;

/// What a stream reads its items from.
#[derive(Debug)]
pub(super) enum Reader {
    Historical(Box<Historical>),
    Live(Box<Live>),
    /// Events already read.
    Read(VecDeque<StreamEvent>),
    /// An error, the stream's one item.
    Failed(Error),
    Ended,
}

impl Reader {
    /// The next item, and the reader for the items after it.
    pub(super) async fn step(self) -> (Option<Item>, Self) {
        match self {
            Self::Historical(mut historical) => {
                let item = historical.next().await;
                (item, Self::Historical(historical))
            }
            Self::Live(mut live) => {
                let item = live.next().await;
                (item, Self::Live(live))
            }
            Self::Read(mut events) => (events.pop_front().map(Ok), Self::Read(events)),
            Self::Failed(error) => (Some(Err(error)), Self::Ended),
            Self::Ended => (None, Self::Ended),
        }
    }

    /// What the reader reads, for [`QueryStream`]'s `Debug`.
    pub(super) const fn reads(&self) -> &'static str {
        match self {
            Self::Historical(_) => "a historical response",
            Self::Live(_) => "a live stream",
            Self::Read(_) | Self::Ended => "events already read",
            Self::Failed(_) => "no response: the query was refused or not sent",
        }
    }
}
