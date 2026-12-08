//! `erase_aggregate_events` when a step fails: the commit, the `DELETE`,
//! and the pool. No Go test checks these; each checks Go's behaviour in
//! `eraseAggregateEvents` (`erase_aggregate.go`): the error's text, and
//! what is left in the table, the buffer and the pool.

use std::error::Error as _;

use super::super::{LiveTable, polled, select_only_role};
use super::{is_stored, quote_of, scope_of};
use crate::database_tests::{cluster_config, core_store, pool, refusing_port, relayed_config};

// A commit the server refuses (here a deferred constraint trigger that
// raises, as a serialisation failure or a failover can) erases nothing:
// the call fails with Go's `commit erase transaction: ...`, the row stays,
// and so does its buffer entry.
#[tokio::test]
async fn given_a_commit_the_server_refuses_then_the_call_fails_and_the_row_and_its_buffer_entry_stay()
 {
    let table = LiveTable::started().await;
    let seq = table
        .store
        .add_event(quote_of("erased", "op-1"))
        .await
        .expect("append");
    let buffered = polled(|| {
        table
            .store
            .buffer_stats()
            .filter(|stats| stats.entries == 1)
    });
    assert!(buffered.await.is_some(), "buffered");
    table
        .execute(
            "CREATE FUNCTION {table}_refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$;
             CREATE CONSTRAINT TRIGGER {table}_refuse AFTER DELETE ON {table}
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION {table}_refuse()",
        )
        .await;

    let failed = table
        .store
        .erase_aggregate_events(&scope_of("erased"))
        .await;

    let text = failed.expect_err("the commit is refused").to_string();
    assert!(text.starts_with("commit erase transaction: "), "{text}");
    assert!(text.contains("refused at commit"), "{text}");
    assert!(is_stored(&table, "op-1").await, "the row stays");
    let stats = table.store.buffer_stats().expect("started");
    assert_eq!(stats.held, Some(seq..=seq), "the buffer entry stays");
}

// Go's deferred `Rollback` after a refused `DELETE` leaves the connection
// usable: on a pool of one, the next call on it is not refused for an
// aborted transaction (25P02).
#[tokio::test]
async fn given_a_refused_delete_on_a_pool_of_one_then_the_next_call_on_its_connection_succeeds() {
    let table = LiveTable::new().await;
    let seq = table.append("op-1").await;
    let role = select_only_role(&table).await;
    let mut config = cluster_config();
    config.user(role.as_str());
    let store = core_store(pool(config, 1), cluster_config(), table.table.clone());
    let scope =
        gotoes::EraseScope::new("default", "quotes", "delivery", "delivery-1").expect("a scope");

    let refused = store.erase_aggregate_events(&scope).await;
    let read = store.read_event_by_seq(seq).await;

    let text = refused.expect_err("no DELETE").to_string();
    assert!(text.starts_with("erase aggregate events: "), "{text}");
    assert!(text.contains("permission denied"), "{text}");
    assert_eq!(read.expect("the read").metadata.id, "op-1");
}

// Go's `BeginTx` takes the connection, so a pool that gives none fails the
// call with `start erase transaction: <the pool's error>`.
#[tokio::test]
async fn given_a_pool_that_cannot_connect_then_the_call_fails_naming_the_start_of_the_transaction()
{
    let table = LiveTable::new().await;
    let (_refusing, port) = refusing_port();
    let store = core_store(
        pool(relayed_config(port), 1),
        cluster_config(),
        table.table.clone(),
    );

    let failed = store.erase_aggregate_events(&scope_of("erased")).await;

    let failed = failed.expect_err("no connection");
    assert!(
        failed.to_string().starts_with("start erase transaction: "),
        "{failed}"
    );
    assert!(failed.source().is_some(), "the pool's error");
}
