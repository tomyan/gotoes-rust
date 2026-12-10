//! The reader's start deferred until an endpoint down at `start` is up: a
//! refusal of writes its checks find, a failed step retried, an
//! unrecoverable one ending the reader, the bound of a stream opened while
//! it runs, and what `close` and dropping the store end. Go:
//! `reconnect` (`endpoint_reconnect.go`), `startWhenReachable` and
//! `awaitReady` (`shared_reader.go`) and `fixOpenBound` (`live_start.go`)
//! at commit d9c89c7, which Go's tests reach only in part.

use std::time::Duration;

use gotoes::{EventStore, HealthCondition, Start};

use super::super::proxy_tests::{Mode, parse_of};
use super::super::read_tests::hold;
use super::reconnect_tests::next_id;
use super::unreachable_tests::Proxied;
use super::{DELIVERY, REPORTED, await_conditions, live, next};
use crate::Error;

/// Writes a checkpoint row that does not decode, which the persisted
/// watermark's load picks first and refuses.
async fn malformed_checkpoint(proxied: &Proxied) {
    proxied
        .table
        .execute(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('contiguous-bad', 'system', NOW(), 'gap_filled_checkpoint_v1', 'watermark', 'contiguous', 'system', '{\"checkpoint_seq\":\"x\"}')",
        )
        .await;
}

// Go: `reconnect` passes the mismatch its checks found to `endpointUp`,
// which records it as at Start.
#[tokio::test]
async fn given_a_primary_that_comes_back_read_only_then_writes_refused_names_it() {
    let proxied = Proxied::with(Mode::Refuse, |config| {
        config.options("-c default_transaction_read_only=on");
    })
    .await;
    super::start(&proxied.store)
        .await
        .expect("the store starts");
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    let health = await_conditions(&proxied.store, &[HealthCondition::WritesRefused]).await;
    assert_eq!(
        health.reasons[0].detail,
        "refused at: start (primary: connection is read-only at Start)"
    );
}

// Go: `startWhenReachable` retries a failed step after the back-off.
#[tokio::test]
async fn given_a_deferred_start_whose_watermark_load_fails_then_it_is_retried_after_the_back_off() {
    let proxied = Proxied::started(Mode::Refuse).await;
    let mut stream = proxied
        .store
        .query_events(Vec::new(), live(Start::Beginning))
        .await;
    let frozen = proxied
        .proxy
        .freeze_after(parse_of("aggregate_id = 'contiguous'"));
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    tokio::time::timeout(REPORTED, frozen)
        .await
        .expect("the deferred start loads the watermark")
        .expect("the freeze");
    proxied.proxy.drop_connections();
    proxied.proxy.forward_again();
    // The reconnect's wait was the first; the failed load's back-off the
    // second.
    super::advance_back_off(&proxied.clock, 2).await;
    proxied.table.append("after-the-retry").await;
    assert_eq!(next_id(&mut stream).await, "after-the-retry");
}

// Go: `awaitReady` returns the reader's failure once it has ended.
#[tokio::test]
async fn given_a_deferred_start_that_fails_unrecoverably_then_a_waiting_stream_yields_the_readers_failure()
 {
    let proxied = Proxied::started(Mode::Refuse).await;
    let mut stream = proxied
        .store
        .query_events(Vec::new(), live(Start::Beginning))
        .await;
    malformed_checkpoint(&proxied).await;
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    let failed = next(&mut stream).await.expect_err("the reader's failure");
    assert!(
        failed.to_string().contains("stopped at sequence 0"),
        "{failed}"
    );
}

// Go: the stream gate closes a stream waiting for the reader.
#[tokio::test]
async fn given_a_stream_waiting_for_a_reader_not_ready_when_the_store_closes_then_it_ends() {
    let proxied = Proxied::started(Mode::Refuse).await;
    let mut stream = proxied
        .store
        .query_events(Vec::new(), live(Start::Beginning))
        .await;
    let waiting =
        tokio::time::timeout(Duration::from_millis(50), super::poll_next(&mut stream)).await;
    assert!(waiting.is_err(), "the stream waits");
    proxied.store.close().await;
    let closed = next(&mut stream).await.expect_err("closed");
    assert!(matches!(closed, Error::StreamClosed), "{closed:?}");
}

// Go: `fixOpenBound` returns the persisted watermark's load error, naming
// the endpoint, for a stream opened while the reader is starting.
#[tokio::test]
async fn given_the_reader_still_starting_when_the_bounds_load_fails_then_the_stream_yields_it() {
    let proxied = Proxied::started(Mode::Refuse).await;
    proxied.table.append("e1").await;
    let held = hold(&proxied.table.table, "held", "delivery-1").await;
    proxied.table.append("above-held").await;
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    await_conditions(&proxied.store, &[]).await;
    let fill_waits = tokio::time::timeout(REPORTED, fill_waiting(&proxied.table)).await;
    assert!(
        fill_waits.is_ok(),
        "the reader's start waits at the held sequence"
    );
    // Past the cache's second, so that the open reads the watermark, which
    // the endpoint then refuses: the reader's waiting fill fails too, and
    // waits for its back-off, still not ready.
    proxied.clock.advance(Duration::from_secs(2));
    proxied.proxy.set_mode(Mode::Refuse);
    proxied.proxy.drop_connections();
    let mut stream = proxied
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    let refused = next(&mut stream).await.expect_err("refused");
    assert!(
        refused.to_string().starts_with(
            "read the persisted watermark of primary for a live stream opened while the reader is starting: "
        ),
        "{refused}"
    );
    held.rollback().await;
}

/// Returns once a backend waits on a lock in a statement naming `table`:
/// the reader's fill at a held sequence.
async fn fill_waiting(table: &super::LiveTable) {
    let sql = "SELECT count(*) FROM pg_stat_activity
               WHERE wait_event_type = 'Lock' AND position($1 in query) > 0";
    loop {
        let row = table.client.query_one(sql, &[&table.table.as_str()]).await;
        if row.expect("count the waiting backends").get::<_, i64>(0) > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The backends whose application name is `name`.
async fn count_named(table: &super::LiveTable, name: &str) -> i64 {
    table
        .client
        .query_one(
            "SELECT COUNT(*) FROM pg_stat_activity WHERE application_name = $1",
            &[&name],
        )
        .await
        .expect("count the backends")
        .get(0)
}

// Go has none: dropping the store stops a check abandoned at its deadline,
// whose connection then closes with the store's pool.
#[tokio::test]
async fn given_a_check_that_gets_no_reply_when_the_store_is_dropped_then_its_connection_closes() {
    let name = format!("e8_{}", proxied_suffix());
    let named = name.clone();
    let proxied = Proxied::with(Mode::Refuse, move |config| {
        config.application_name(&named);
    })
    .await;
    super::start(&proxied.store)
        .await
        .expect("the store starts");
    let frozen = proxied.proxy.freeze_after(parse_of("pg_is_in_recovery()"));
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    tokio::time::timeout(REPORTED, frozen)
        .await
        .expect("the check reaches the proxy")
        .expect("the freeze");
    assert_eq!(count_named(&proxied.table, &name).await, 1);
    let Proxied {
        store,
        table,
        proxy,
        clock,
    } = proxied;
    drop(store);
    let closed = tokio::time::timeout(DELIVERY, none_named(&table, &name)).await;
    assert!(
        closed.is_ok(),
        "the silent check's connection is still open"
    );
    drop((proxy, clock));
}

/// Returns once no backend's application name is `name`.
async fn none_named(table: &super::LiveTable, name: &str) {
    while count_named(table, name).await > 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A suffix no other test's application name has.
fn proxied_suffix() -> String {
    let random = getrandom::u64().expect("random bits");
    format!("{random:016x}")
}
