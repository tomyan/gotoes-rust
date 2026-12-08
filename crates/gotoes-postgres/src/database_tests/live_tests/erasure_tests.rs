//! Tests of the store's erasure: `erase_aggregate_events`, the expired
//! erasure and its runs, the erasure loop, its failures and their health,
//! and the removal from the buffer. The comment above each test names the
//! Go test it was ported from, or says that it has none. Go's
//! `ErasureRuns` and `EraseExpiredRun` (`export_test.go`) are the store's
//! crate-private `erase_expired_and_report` and `erase_expired_run`.

mod aggregate_tests;
mod buffer_tests;
mod expired_tests;
mod failure_tests;
mod health_tests;
mod loop_tests;
mod overdue_tests;
mod run_failure_tests;

use std::time::Duration;

use gotoes::{Clock, EraseScope, ErasureConfig, EventParams, Filter, Owners, QueryOptions, Seq};
use time::OffsetDateTime;

use super::{LiveTable, Quote};
use crate::{ConnectionSource, Store, TableName};

/// How long before a run's clock reading an expired event expired: past
/// the five-minute margin. Go: `appendExpired`, "expired ten minutes ago".
const EXPIRED_AGO: Duration = Duration::from_mins(10);

/// A quote of aggregate `aggregate_id` with event id `id`, owned by
/// `default`.
fn quote_of(aggregate_id: &str, id: &str) -> EventParams<Quote> {
    let carrier = "parcel_co".to_owned();
    EventParams::new("delivery", aggregate_id, Quote { carrier })
        .with_namespace("quotes")
        .with_id(id)
}

/// Appends quote `id`, which expires at `expires`.
async fn append_expiring<S, C>(store: &Store<S, C>, id: &str, expires: OffsetDateTime) -> Seq
where
    S: ConnectionSource,
    C: Clock,
{
    let params = quote_of("expiring", id).with_erasure(ErasureConfig::at(expires));
    store.add_event(params).await.expect("append")
}

/// Appends quote `id`, which expired [`EXPIRED_AGO`] before `store`'s
/// clock's now. Go: `appendExpired`.
async fn append_expired<S, C>(store: &Store<S, C>, id: &str) -> Seq
where
    S: ConnectionSource,
    C: Clock,
{
    let expires = store.timestamp().wall - EXPIRED_AGO;
    append_expiring(store, id, expires).await
}

/// Records a checkpoint of `watermark` through `store`, as the started
/// store of Go's tests records one once a checkpoint interval of events
/// has passed (`appendCheckpointInterval`).
async fn checkpoint_at<S, C>(store: &Store<S, C>, watermark: Seq)
where
    S: ConnectionSource,
    C: Clock,
{
    store
        .record_watermark(watermark, &|| store.timestamp())
        .await
        .expect("record the checkpoint");
}

/// The scope of the quotes of aggregate `aggregate_id`.
fn scope_of(aggregate_id: &str) -> EraseScope {
    EraseScope::new("default", "quotes", "delivery", aggregate_id).expect("a scope")
}

/// The ids of `table`'s rows, by sequence, without gap markers and
/// checkpoints, read past the store's expiry filter. Go: `physicalEvents`,
/// which leaves out gap markers; its tests that record a checkpoint check
/// the ids they name, not the whole list.
async fn physical_ids(table: &LiveTable) -> Vec<String> {
    let sql = format!(
        "SELECT id FROM {} WHERE NOT (owner = 'system' AND schema_type IN ('gap_marker_v1', 'gap_filled_checkpoint_v1')) ORDER BY seq",
        table.table
    );
    let rows = table.client.query(&sql, &[]).await.expect("read the rows");
    rows.iter().map(|row| row.get(0)).collect()
}

/// Checks that every row at `seq`, if any, is a gap marker. Go:
/// `assertOnlyGapMarkersAt`.
async fn only_gap_markers_at(table: &LiveTable, seq: Seq) {
    let sql = format!(
        "SELECT owner, schema_type FROM {} WHERE seq = $1",
        table.table
    );
    let rows = table
        .client
        .query(&sql, &[&seq.get()])
        .await
        .expect("read the rows");
    for row in rows {
        let kind: (String, String) = (row.get(0), row.get(1));
        assert_eq!(kind, ("system".to_owned(), "gap_marker_v1".to_owned()));
    }
}

/// Whether `table` holds a row with `id`. Go: `isStored`.
async fn is_stored(table: &LiveTable, id: &str) -> bool {
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM {} WHERE id = $1)",
        table.table
    );
    table
        .client
        .query_one(&sql, &[&id])
        .await
        .expect("look for the row")
        .get(0)
}

/// Grants `role` DELETE on `table`. Go: `deleteGrant`'s grant.
async fn grant_delete(table: &LiveTable, role: &TableName) {
    table
        .execute(&format!("GRANT DELETE ON {{table}} TO {role}"))
        .await;
}

/// Revokes `role`'s DELETE on `table`. Go: `deleteGrant`'s revoke.
async fn revoke_delete(table: &LiveTable, role: &TableName) {
    table
        .execute(&format!("REVOKE DELETE ON {{table}} FROM {role}"))
        .await;
}

/// The events of `store` that `filters` match, read historically.
async fn read_events<S, C>(store: &Store<S, C>, filters: Vec<Filter>) -> Vec<gotoes::Event>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    let mut stream =
        gotoes::EventStore::query_events(store, filters, QueryOptions::default()).await;
    let mut events = Vec::new();
    while let Some(item) = super::poll_next(&mut stream).await {
        events.push(item.expect("an event").event);
    }
    events
}

/// The count of [`read_events`].
async fn count_matching<S, C>(store: &Store<S, C>, filters: Vec<Filter>) -> usize
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    read_events(store, filters).await.len()
}

/// A filter of exactly one aggregate. Go: `countAggregateEvents`'s.
fn aggregate_filter(owner: &str, namespace: &str, aggregate_type: &str, id: &str) -> Filter {
    Filter::default()
        .with_owners(Owners::Only(vec![owner.to_owned()]))
        .with_namespace(namespace)
        .with_aggregate_type(aggregate_type)
        .with_aggregate_ids(vec![id.to_owned()])
}

/// A started store on `table`, as [`reporting`](super::reporting) makes
/// it: a manual clock, both handlers kept, connections that set `options`
/// and log in as `user`.
async fn started_reporting(
    table: &LiveTable,
    options: Option<&str>,
    user: Option<&TableName>,
) -> super::Reporting {
    let reporting = super::reporting(table, options, user.map(TableName::as_str));
    super::start(&reporting.store)
        .await
        .expect("the store starts");
    reporting
}

/// Fills `table` with a quote `expired` that expired `ago` before a
/// [`ManualClock`](gotoes_testkit::ManualClock)'s start, a checkpoint
/// above it, and a quote `expired-above` with the same expiry above the
/// checkpoint, which no run erases and the overdue age does not count. Go:
/// `tableWithExpiredAroundACheckpoint`, whose checkpoint a started store
/// writes after a checkpoint interval of events.
async fn expired_around_a_checkpoint(table: &LiveTable, ago: Duration) {
    let expires = gotoes_testkit::ManualClock::default().now() - ago;
    let below = append_expiring(&table.store, "expired", expires).await;
    checkpoint_at(&table.store, below).await;
    append_expiring(&table.store, "expired-above", expires).await;
}

/// The SQLSTATE of a failure's cause, as text.
fn sqlstate(failure: &crate::ReaderFailure) -> Option<&str> {
    failure
        .cause
        .sqlstate()
        .map(tokio_postgres::error::SqlState::code)
}
