//! The rows of a read's statements, one statement for each filter, merged
//! into one sequence order with each event once: an event two filters
//! accept is in both statements' rows.

use std::iter::Peekable;

use gotoes::{Event, Seq};

use super::select::Order;
use crate::Error;

/// The rows of several statements, each in `order`, merged in `order`,
/// each sequence yielded once. A failed row is yielded as soon as it is
/// the next row of its statement.
pub(super) struct Merged<I: Iterator> {
    rows: Vec<Peekable<I>>,
    order: Order,
}

impl<I: Iterator<Item = Result<Event, Error>>> Merged<I> {
    pub(super) fn new(rows: impl IntoIterator<Item = I>, order: Order) -> Self {
        Self {
            rows: rows.into_iter().map(Iterator::peekable).collect(),
            order,
        }
    }

    /// The statement whose next row comes first in the order, with that
    /// row's sequence; a statement whose next row failed comes first, with
    /// none. Of two statements whose next rows have the same sequence, the
    /// one listed first is taken.
    fn first(&mut self) -> Option<(usize, Option<Seq>)> {
        let order = self.order;
        self.rows
            .iter_mut()
            .enumerate()
            .filter_map(|(index, rows)| match rows.peek()? {
                Err(_) => Some((index, None)),
                Ok(event) => Some((index, Some(event.metadata.seq))),
            })
            .min_by_key(|&(_, seq)| seq.map_or(i64::MIN, |seq| order.rank(seq)))
    }
}

impl<I: Iterator<Item = Result<Event, Error>>> Merged<I> {
    /// Takes the event with sequence `seq` from the front of every
    /// statement's rows but those of `index`: the same event, which another
    /// filter also accepts.
    fn skip(&mut self, index: usize, seq: Seq) {
        for (other, rows) in self.rows.iter_mut().enumerate() {
            if other != index {
                rows.next_if(|row| is_seq(row, seq));
            }
        }
    }
}

impl Order {
    /// The rank of `seq` in this order: a lower rank comes first. A
    /// sequence is at least 1, so its negation is above `i64::MIN`, the
    /// rank of a failed row.
    fn rank(self, seq: Seq) -> i64 {
        match self {
            Self::Oldest => seq.get(),
            Self::Newest => -seq.get(),
        }
    }
}

impl<I: Iterator<Item = Result<Event, Error>>> Iterator for Merged<I> {
    type Item = Result<Event, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let (index, seq) = self.first()?;
        if let Some(seq) = seq {
            self.skip(index, seq);
        }
        self.rows.get_mut(index)?.next()
    }
}

/// Whether `row` is the event with sequence `seq`.
fn is_seq(row: &Result<Event, Error>, seq: Seq) -> bool {
    row.as_ref().is_ok_and(|event| event.metadata.seq == seq)
}
