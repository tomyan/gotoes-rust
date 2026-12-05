//! Tests of the one-statement append (slice E2a), and what they share. Go's
//! tests append through `Store.AddEvent` and `Store.AddEventBatch` with
//! registry-typed payloads and read back through `QueryEvents` and
//! `GetEventBySeq`. None of those exists yet, so these tests append through
//! [`Appender::append_batch`], or the store's append on the same, with
//! each Go test's event prepared by [`PreparedEvent::prepare`] from Go's
//! payload types, and read the table with SQL. Each test names the Go test
//! it was ported from, or says that it has none.

mod classify_tests;
mod drop_read_tests;
mod drop_tests;
mod duplicate_tests;
mod failure_tests;
mod notify_tests;
mod order_tests;
mod retry_tests;
mod statement_cache_tests;
mod store_append_tests;
mod store_tests;
mod stored_failure_tests;
mod unnamed_tests;

use std::future::poll_fn;
use std::time::Duration;

use gotoes::{
    BatchContext, EventParams, EventSeqRef, Payload, PreparedEvent, random_seq_ref_marker,
};
use serde::Serialize;
use time::OffsetDateTime;
use time::macros::datetime;
use tokio::sync::mpsc;
use tokio_postgres::{AsyncMessage, Client, NoTls};

use super::{applied_table, cluster_config, connect};
use crate::TableName;
use crate::append::{AppendCatalogue, AppendError, Appended, Appender};
use crate::notification::listen_statement;

/// The bound on every wait in these tests for something another session
/// or the server does: a notification, a backend reaching a lock wait, a
/// spawned append returning. Chosen as Go's `channelWait`
/// (`notification_channel_test.go`): these take milliseconds locally, and
/// 5 s is below the 10 s after which nextest kills a test.
const WAIT: Duration = Duration::from_secs(5);

/// The creation time every append in these tests is given, unless a test
/// says otherwise. Go reads the clock; the stand-in takes a function.
const CREATED: OffsetDateTime = datetime!(2026-12-02 10:11:12.5 UTC);

fn fixed_now() -> OffsetDateTime {
    CREATED
}

/// A table made by `apply_schema`, a client of the run's cluster and the
/// catalogue names the append keeps: what a Go test's `CreateTestTable`
/// gives, less the store.
struct AppendTable {
    client: Client,
    catalogue: AppendCatalogue,
    table: TableName,
}

impl AppendTable {
    async fn new(prefix: &str) -> Self {
        let mut client = connect().await;
        let table = applied_table(&mut client, prefix).await;
        Self {
            client,
            catalogue: AppendCatalogue::default(),
            table,
        }
    }

    fn appender(&self) -> Appender<'_> {
        Appender {
            client: &self.client,
            catalogue: &self.catalogue,
            table_name: &self.table,
            statements: crate::append::Unprepared,
        }
    }

    async fn append(&self, batch: &[PreparedEvent]) -> Result<Appended, AppendError> {
        self.appender().append_batch(batch, &fixed_now).await
    }

    async fn append_seqs(&self, batch: &[PreparedEvent]) -> Vec<i64> {
        let appended = self.append(batch).await.expect("the append succeeds");
        assert!(
            appended.notify_failure.is_none(),
            "the notification is sent"
        );
        appended.seqs
    }

    /// Every row of the table, in sequence order.
    async fn rows(&self) -> Vec<StoredRow> {
        self.rows_where("").await
    }

    /// The rows `condition` selects, in sequence order.
    async fn rows_where(&self, condition: &str) -> Vec<StoredRow> {
        self.client
            .query(
                &format!(
                    "SELECT seq::bigint, id, owner, schema_type, aggregate_type, aggregate_id, namespace,
                        data::text, (created AT TIME ZONE 'UTC')::text,
                        (erasure_expires_at AT TIME ZONE 'UTC')::text, origin_actor, origin_agent
                     FROM {} {condition} ORDER BY seq",
                    self.table
                ),
                &[],
            )
            .await
            .expect("read the table")
            .iter()
            .map(StoredRow::from_row)
            .collect()
    }

    /// The row stored at `seq`.
    async fn row(&self, seq: i64) -> StoredRow {
        let rows = self.rows_where(&format!("WHERE seq = {seq}")).await;
        rows.into_iter()
            .next()
            .unwrap_or_else(|| panic!("no row at {seq}"))
    }

    /// The identity sequence's next value, without taking it.
    async fn next_identity_value(&self) -> i64 {
        next_identity_value(&self.client, &self.table).await
    }

    /// A gap marker row at `seq`, as a reader's gap fill writes one. Go:
    /// `postgresSequenceControl.InsertGapMarker`.
    async fn insert_gap_marker(&self, seq: i64) {
        self.client
            .execute(
                &format!(
                    "INSERT INTO {} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                     OVERRIDING SYSTEM VALUE
                     VALUES ($1, $2, 'system', NOW(), 'gap_marker_v1', 'system', $2, 'system', $3::text::jsonb)
                     ON CONFLICT (seq) DO NOTHING",
                    self.table
                ),
                &[&seq, &format!("gap-{seq}"), &format!(r#"{{"missing_sequence": {seq}}}"#)],
            )
            .await
            .expect("insert a gap marker");
    }
}

/// The next value of `table`'s identity sequence, without taking it, read
/// on `client`. Go: `postgresSequenceControl.NextIdentityValue`.
async fn next_identity_value(client: &Client, table: &TableName) -> i64 {
    let sequence = sequence_of(client, table).await;
    let row = client
        .query_one(
            &format!("SELECT last_value, is_called FROM {sequence}"),
            &[],
        )
        .await
        .expect("read the sequence");
    let (last, called): (i64, bool) = (row.get(0), row.get(1));
    if called { last + 1 } else { last }
}

/// The name of the identity sequence behind `table`'s `seq` column.
async fn sequence_of(client: &Client, table: &TableName) -> String {
    client
        .query_one(
            "SELECT pg_get_serial_sequence($1, 'seq')",
            &[&table.as_str()],
        )
        .await
        .expect("read the sequence name")
        .get(0)
}

/// One row of the table as stored.
#[derive(Debug, Clone, PartialEq)]
struct StoredRow {
    seq: i64,
    id: String,
    owner: String,
    schema_type: String,
    aggregate_type: String,
    aggregate_id: String,
    namespace: String,
    data: String,
    /// In UTC, as the server writes a `timestamp`.
    created: String,
    /// In UTC, as the server writes a `timestamp`.
    erasure_expires_at: Option<String>,
    origin_actor: String,
    origin_agent: String,
}

impl StoredRow {
    fn from_row(row: &tokio_postgres::Row) -> Self {
        Self {
            seq: row.get(0),
            id: row.get(1),
            owner: row.get(2),
            schema_type: row.get(3),
            aggregate_type: row.get(4),
            aggregate_id: row.get(5),
            namespace: row.get(6),
            data: row.get(7),
            created: row.get(8),
            erasure_expires_at: row.get(9),
            origin_actor: row.get(10),
            origin_agent: row.get(11),
        }
    }
}

/// Go's `TestEvent`, registered as `test_event_v1` by the Go tests.
#[derive(Serialize)]
struct TestEvent {
    message: String,
}

impl Payload for TestEvent {
    const SCHEMA_TYPE: &'static str = "test_event_v1";
}

/// Go's `BatchReferenceEvent`, registered as `batch_reference_event_v1`.
#[derive(Serialize)]
struct BatchReferenceEvent {
    event_seq: EventSeqRef,
}

impl Payload for BatchReferenceEvent {
    const SCHEMA_TYPE: &'static str = "batch_reference_event_v1";
}

/// `params` prepared at `position` as Go's `store.PrepareBatchEvent`
/// prepares it on a store whose default owner is `default`, with random
/// markers, as a store draws them.
fn prepared<P: Payload>(position: usize, params: EventParams<P>) -> PreparedEvent {
    let mut batch = BatchContext::new("default", CREATED, random_seq_ref_marker);
    PreparedEvent::prepare(position, params, &mut batch).expect("prepare the event")
}

/// Go's `postgresBatchParams(id, message)`, prepared.
fn test_event(id: &str, message: &str) -> PreparedEvent {
    let payload = TestEvent {
        message: message.to_owned(),
    };
    let params = EventParams::new("order", "order-1", payload)
        .with_namespace("batch-tests")
        .with_id(id);
    prepared(0, params)
}

/// A `BatchReferenceEvent` whose `EventSeq` names `position`, prepared for
/// the position after it: the data holds a drawn marker where the sequence
/// goes.
fn reference_event(id: &str, position: usize) -> PreparedEvent {
    let payload = BatchReferenceEvent {
        event_seq: EventSeqRef::new(position),
    };
    let params = EventParams::new("order", "order-1", payload)
        .with_namespace("batch-tests")
        .with_id(id);
    prepared(position + 1, params)
}

/// The sequence a stored `BatchReferenceEvent` names: its `EventSeqRef`,
/// `{"batch_index":N}`, holds the sequence once stored.
fn referenced_seq(row: &StoredRow) -> i64 {
    let data: serde_json::Value = serde_json::from_str(&row.data).expect("stored JSON");
    data["event_seq"]["batch_index"]
        .as_i64()
        .expect("an integer sequence")
}

/// The row stored at `seq`.
fn row_at(rows: &[StoredRow], seq: i64) -> &StoredRow {
    rows.iter()
        .find(|row| row.seq == seq)
        .unwrap_or_else(|| panic!("no row at {seq}"))
}

/// A listener on `channel` and the payloads of its notifications, in the
/// order they arrive. The connection is polled through
/// `Connection::poll_message`, which is how notifications reach the client
/// (`PLAN.md`, section 4, "`LISTEN` with read deadlines"). Go: `listenTo`.
async fn listen_to(channel: &str) -> (Client, mpsc::UnboundedReceiver<String>) {
    let (client, mut connection) = cluster_config()
        .connect(NoTls)
        .await
        .expect("connect the listener");
    let (sender, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(Ok(message)) = poll_fn(|context| connection.poll_message(context)).await {
            if let AsyncMessage::Notification(notification) = message {
                let _ = sender.send(notification.payload().to_owned());
            }
        }
    });
    client
        .batch_execute(&listen_statement(channel))
        .await
        .expect("listen on the channel");
    (client, receiver)
}

/// The payloads received before `sentinel`, waiting at most [`WAIT`]. Go:
/// `notificationsUntil`.
async fn notifications_until(
    receiver: &mut mpsc::UnboundedReceiver<String>,
    sentinel: &str,
) -> Vec<String> {
    let mut payloads = Vec::new();
    loop {
        let payload = tokio::time::timeout(WAIT, receiver.recv())
            .await
            .unwrap_or_else(|_| {
                panic!("no notification {sentinel} within {WAIT:?}; received {payloads:?}")
            })
            .expect("the listener is running");
        if payload == sentinel {
            return payloads;
        }
        payloads.push(payload);
    }
}
