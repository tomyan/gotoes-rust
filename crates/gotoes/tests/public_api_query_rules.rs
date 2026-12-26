//! Uses the shared query rules as a store outside this crate does: only
//! through the public items of `gotoes::query_rules`, `EventMetadata::is_expired`
//! and `Event`'s `AsRef<EventMetadata>`.

use std::convert::Infallible;
use std::fmt::Debug;
use std::num::NonZeroU32;

use gotoes::query_rules::{ResolvedStart, Selection};
use gotoes::{
    Delivery, ErasureConfig, Event, EventKey, EventMetadata, Filter, NotSupported, QueryOptions,
    Seq, SeqOutOfRange, Start, StartWindow,
};
use time::{Duration, OffsetDateTime};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn quote(seq: i64, delivery: &str) -> Result<Event<()>, SeqOutOfRange> {
    let key = EventKey {
        owner: "carrier:acme".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: delivery.to_owned(),
        id: format!("quote-{seq}"),
    };
    let metadata = EventMetadata::new(
        Seq::try_from(seq)?,
        key,
        OffsetDateTime::UNIX_EPOCH,
        "quote_received_v1",
    );
    Ok(Event { metadata, data: () })
}

fn assert_traits<T: Debug + Clone>() {}

#[test]
fn given_only_public_items_then_a_store_selects_and_resolves_a_latest_n_start() -> TestResult {
    assert_traits::<Selection>();
    assert_traits::<ResolvedStart<Event>>();
    let events = [
        quote(1, "delivery-1")?,
        quote(2, "delivery-2")?,
        quote(3, "delivery-1")?,
    ];
    let now = OffsetDateTime::UNIX_EPOCH;
    let options = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
    let filters = vec![Filter::default().with_aggregate_ids(["delivery-1"])];
    let newest_first = || events.iter().rev().map(Ok::<_, NotSupported>);

    let selection = Selection::new(filters, &options, now, newest_first())?;
    let start = ResolvedStart::new(&selection, Some(Seq::try_from(3)?), now, newest_first())?;

    assert!(selection.accepts(&events[0].metadata, now));
    assert!(!selection.accepts(events[1].as_ref(), now));
    assert_eq!(start.position(), Some(Seq::try_from(2)?));
    assert_eq!(start.start_after(), Some(Seq::try_from(2)?));
    assert_eq!(start.window().map(|window| window.count()), Some(1));
    let latest = start
        .into_latest()
        .ok_or("a historical LatestN keeps its events")?;
    assert_eq!(latest.len(), 1);
    Ok(())
}

#[test]
fn given_only_public_items_then_a_live_start_keeps_its_window_and_not_its_events() -> TestResult {
    let events = [quote(1, "delivery-1")?];
    let now = OffsetDateTime::UNIX_EPOCH;
    let options = QueryOptions::default()
        .with_start(Start::LatestN(NonZeroU32::MIN))
        .with_delivery(Delivery::Live);
    let selection = Selection::new(
        Vec::new(),
        &options,
        now,
        std::iter::empty::<Result<&Event<()>, NotSupported>>(),
    )?;
    let owned = events.into_iter().map(Ok::<_, Infallible>);

    let Ok(start) = ResolvedStart::new(&selection, None, now, owned);

    assert!(matches!(start.window(), Some(StartWindow::Events { .. })));
    assert!(start.into_latest().is_none());
    Ok(())
}

#[test]
fn given_only_public_items_then_a_snapshot_selection_and_an_expiry_are_read() -> TestResult {
    let now = OffsetDateTime::UNIX_EPOCH;
    let mut event = quote(1, "delivery-1")?;
    let selection = Selection::from(vec![Filter::default()]);
    assert!(selection.accepts(event.as_ref(), now));

    event.metadata = event.metadata.with_erasure(ErasureConfig::at(now));

    assert!(event.metadata.is_expired(now));
    assert!(!event.metadata.is_expired(now - Duration::nanoseconds(1)));
    assert!(!selection.accepts(event.as_ref(), now));
    Ok(())
}

#[test]
fn given_an_interval_start_then_the_selection_is_refused_as_not_supported() {
    let options = QueryOptions::default().with_start(Start::Interval(std::time::Duration::ZERO));

    let refused = Selection::new(
        Vec::new(),
        &options,
        OffsetDateTime::UNIX_EPOCH,
        std::iter::empty::<Result<&Event, NotSupported>>(),
    );

    assert!(refused.is_err());
}
