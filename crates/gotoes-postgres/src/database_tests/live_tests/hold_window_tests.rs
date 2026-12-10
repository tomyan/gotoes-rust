//! The hold window of an append whose client hangs after sending its last
//! bytes, and an append dropped while its catalogue read awaits a reply
//! that never comes, through Go's freezing proxy. Go:
//! `append_hold_window_test.go` and `append_catalogue_cancel_test.go` at
//! commit d9c89c7.

use std::time::{Duration, Instant};

use super::super::proxy_tests::{Mode, parse_of};
use super::super::read_tests::hold;
use super::unreachable_tests::Proxied;
use super::{DELIVERY, LiveTable, REPORTED, quote};

/// How long a probe's fill may wait for a row lock before the server
/// refuses it: a fill that is not blocked returns in milliseconds. Go
/// waits a second (`holdProbe`); a lock timeout says the same sooner
/// (`FACTORY.md`, "Lock timeouts").
const PROBE_LOCK_TIMEOUT: &str = "100ms";

/// A reader's gap fill at `seq` on a connection of its own, under the
/// probe's lock timeout: `true` when it completed, `false` when it waited
/// on a lock, with how long it took. Go: `fillWithin`.
async fn fill(table: &LiveTable, seq: i64) -> (bool, Duration) {
    let began = Instant::now();
    let filled = table
        .client
        .batch_execute(&format!(
            "SET lock_timeout = '{PROBE_LOCK_TIMEOUT}';
             INSERT INTO {table} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             OVERRIDING SYSTEM VALUE VALUES ({seq}, 'gap-{seq}-probe', 'system', NOW(), 'gap_marker_v1', 'system', 'gap-{seq}', 'system', '{{}}')
             ON CONFLICT (seq) DO NOTHING;
             RESET lock_timeout",
            table = table.table
        ))
        .await;
    let elapsed = began.elapsed();
    if let Err(error) = &filled {
        let code = error.code().map(tokio_postgres::error::SqlState::code);
        assert_eq!(code, Some("55P03"), "the probe failed: {error}");
        table.client.batch_execute("RESET lock_timeout").await.ok();
    }
    (filled.is_ok(), elapsed)
}

/// The sequence of the row with id `id`, once it is committed.
async fn committed_seq(table: &LiveTable, id: &str) -> Option<i64> {
    let sql = format!("SELECT seq FROM {} WHERE id = $1", table.table);
    let row = table.client.query_opt(&sql, &[&id]).await;
    row.expect("look for the row").map(|row| row.get(0))
}

/// The sequence of the row with id `id`, once it has committed.
async fn await_committed(table: &LiveTable, id: &str) -> i64 {
    loop {
        if let Some(seq) = committed_seq(table, id).await {
            return seq;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The backends idle in a transaction whose last statement named `table`.
/// Go: `idleInTransaction`.
async fn idle_in_transaction(table: &LiveTable) -> i64 {
    table
        .client
        .query_one(
            "SELECT count(*) FROM pg_stat_activity
             WHERE datname = current_database() AND state = 'idle in transaction'
             AND position($1 in query) > 0",
            &[&table.table.as_str()],
        )
        .await
        .expect("count the backends idle in a transaction")
        .get(0)
}

// Go: TestHoldWindow_GivenAnOpenTransactionHoldingASequenceAndAClientThatHangs_ThenTheReaderWaits.
#[tokio::test]
async fn given_an_open_transaction_holding_a_sequence_and_a_client_that_hangs_then_the_reader_waits()
 {
    let proxied = Proxied::with(Mode::Forward, |_| {}).await;
    let held = hold(&proxied.table.table, "hung-client", "delivery-1").await;
    proxied.proxy.freeze_replies();
    let (filled, elapsed) = fill(&proxied.table, held.seq).await;
    assert!(
        !filled,
        "the fill returned after {elapsed:?} although the transaction is open"
    );
    assert_eq!(idle_in_transaction(&proxied.table).await, 1);
    let seq = held.seq;
    held.rollback().await;
    let (filled, _) = fill(&proxied.table, seq).await;
    assert!(filled, "the fill completes once the holder ends");
}

// Go: TestHoldWindow_GivenTheStatementAppendAndAClientThatNeverHearsTheReply_ThenTheRowIsCommittedAndNoReaderWaits.
#[tokio::test]
async fn given_the_statement_append_and_a_client_that_never_hears_the_reply_then_the_row_is_committed_and_no_reader_waits()
 {
    let proxied = Proxied::with(Mode::Forward, |_| {}).await;
    let store = &proxied.store;
    store
        .add_event(quote("earlier"))
        .await
        .expect("a warm append");
    proxied.proxy.freeze_after(|kind, _| kind == b'E');
    let appending = store.add_event(quote("hung-client"));
    tokio::pin!(appending);
    let table = &proxied.table;
    let committed = await_committed(table, "hung-client");
    let seq = tokio::select! {
        appended = &mut appending => panic!("the client heard a reply: {appended:?}"),
        seq = tokio::time::timeout(REPORTED, committed) => seq.expect("the row commits"),
    };
    let (filled, elapsed) = fill(table, seq).await;
    assert!(filled, "the fill at the appended sequence waited");
    assert!(elapsed < Duration::from_millis(200), "{elapsed:?}");
    assert_eq!(idle_in_transaction(table).await, 0);
    let pending = tokio::time::timeout(Duration::from_millis(50), &mut appending).await;
    assert!(
        pending.is_err(),
        "the client should still wait: {pending:?}"
    );
}

// Go: TestAddEvent_GivenAFreshStoreWhoseIdentitySequenceReadIsInFlight_WhenTheContextEnds_ThenTheErrorNamesTheReadAndWrapsTheContextError,
// the context's end a dropped future, which returns no error to name.
#[tokio::test]
async fn given_a_fresh_store_whose_identity_sequence_read_is_in_flight_when_the_append_is_dropped_then_the_next_append_succeeds()
 {
    let proxied = Proxied::with(Mode::Forward, |_| {}).await;
    let frozen = proxied
        .proxy
        .freeze_after(parse_of("pg_get_serial_sequence"));
    let store = &proxied.store;
    let mut appending = Box::pin(store.add_event(quote("first")));
    tokio::select! {
        appended = &mut appending => panic!("the append returned: {appended:?}"),
        reached = tokio::time::timeout(REPORTED, frozen) => {
            reached.expect("the read reaches the proxy").expect("the freeze");
        }
    }
    drop(appending);
    proxied.proxy.set_mode(Mode::Refuse);
    proxied.proxy.drop_connections();
    proxied.proxy.forward_again();
    let next = tokio::time::timeout(DELIVERY, store.add_event(quote("second"))).await;
    next.expect("the next append ends in time")
        .expect("the next append succeeds");
}
