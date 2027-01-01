//! A live stream: what is stored, then each event appended after, then
//! its end.

use std::num::NonZeroU32;

use futures_util::StreamExt;
use futures_util::stream::FusedStream;
use gotoes::{Delivery, EventStore, Filter, QueryOptions, Start};
use gotoes_durableobject::{DurableObjectStore, QueryStream};

use super::support::{Outcome, add, ensure, quote, same, seq, within};

/// The sequences of the next `count` events of `stream`, each of which must
/// come within the deadline, and online when `online`.
async fn next(stream: &mut QueryStream, count: usize, online: bool) -> Result<Vec<i64>, String> {
    let mut seqs = Vec::new();
    for _ in 0..count {
        match within(stream.next(), "a live read's next event").await? {
            Some(Ok(item)) if item.state.online == online => {
                seqs.push(item.event.metadata.seq.get());
            }
            other => {
                return Err(format!(
                    "a live read's event {} (online {online}): {other:?}",
                    seqs.len() + 1
                ));
            }
        }
    }
    Ok(seqs)
}

/// `Ok` when `stream` gives nothing within the deadline.
async fn waiting(stream: &mut QueryStream, what: &str) -> Result<(), String> {
    let item = within(stream.next(), what).await;
    ensure(item.is_err(), || format!("{what} gave {item:?}"))
}

/// Appends, for the delivery and event ID of each pair, a quote.
async fn add_quotes(store: &DurableObjectStore, quotes: &[(&str, &str)]) -> Result<(), String> {
    for (delivery, id) in quotes {
        add(store, quote(delivery, id, "acme", "12.50")).await?;
    }
    Ok(())
}

/// `stream`, a live read of `delivery-1` from the beginning with a limit
/// of four, of two stored events: those two, then nothing, then two of the
/// three appended after it began, then the end.
async fn limited(store: &DurableObjectStore, stream: &mut QueryStream) -> Result<(), String> {
    same(
        next(stream, 2, false).await?,
        vec![1, 2],
        "the stored events",
    )?;
    waiting(stream, "a live read with nothing new").await?;
    let appended = [
        ("delivery-2", "quote-3"),
        ("delivery-1", "quote-4"),
        ("delivery-1", "quote-5"),
    ];
    add_quotes(store, &appended).await?;
    same(
        next(stream, 2, true).await?,
        vec![4, 5],
        "the appended events",
    )?;
    let end = within(stream.next(), "the end after the limit").await?;
    ensure(end.is_none() && stream.is_terminated(), || {
        format!("the live read after its limit gave {end:?}")
    })
}

/// A live read of `delivery-1` from the beginning, with a limit of four:
/// the two events stored, then the two appended after it began, skipping
/// another delivery's, then the end. A second live read from
/// `AfterSeq(1)`, with no limit, gives the same events after the first and
/// then waits.
pub(crate) async fn live(store: &DurableObjectStore) -> Outcome {
    add_quotes(
        store,
        &[("delivery-1", "quote-1"), ("delivery-1", "quote-2")],
    )
    .await?;
    let filter = Filter::default().with_aggregate_ids(["delivery-1"]);
    let limit = NonZeroU32::new(4).ok_or("a limit of zero")?;
    let options = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = store
        .query_events(vec![filter.clone()], options.clone().with_limit(limit))
        .await;
    let resumed = options.with_start(Start::AfterSeq(seq(1)?));
    let mut resumed = store.query_events(vec![filter], resumed).await;
    limited(store, &mut stream).await?;
    same(
        next(&mut resumed, 1, false).await?,
        vec![2],
        "the resumed read's stored event",
    )?;
    same(
        next(&mut resumed, 2, true).await?,
        vec![4, 5],
        "the resumed read's appended events",
    )?;
    waiting(&mut resumed, "a resumed read with nothing new").await?;
    Ok("stored events, then appended events, then the end after the limit".to_owned())
}
