//! The catalogue reads and the notification run as the unnamed statement,
//! as the append statement and the stored-event read do. No Go test: lib/pq
//! uses the unnamed statement for every query with arguments. These three
//! cannot be held while they are parsed (they read no table another
//! session can lock), so a drop cannot show a named statement left behind.
//! Each test shadows the function the statement calls with one that
//! records the session's prepared statements while the statement runs.

use super::{AppendTable, test_event};
use crate::database_tests::fresh_table_name;

/// Shadows `function` for `table.client`'s session with one that records
/// the names of the session's prepared statements, comma-separated, in a
/// log table, then does what `pg_catalog`'s does. Returns the log table.
async fn record_prepared_in(
    table: &AppendTable,
    function: &str,
    arguments: &str,
    returns: &str,
) -> String {
    let schema = fresh_table_name("unnamed_");
    let log = format!("{schema}.log");
    let parameters: Vec<String> = (1..=arguments.split(',').count())
        .map(|n| format!("${n}"))
        .collect();
    let call = format!("pg_catalog.{function}({})", parameters.join(", "));
    let call = if returns == "void" {
        format!("PERFORM {call}; RETURN;")
    } else {
        format!("RETURN {call};")
    };
    table
        .client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE TABLE {log} (names text);
             CREATE FUNCTION {schema}.{function}({arguments}) RETURNS {returns}
                 LANGUAGE plpgsql AS $$ BEGIN
                     INSERT INTO {log}
                         SELECT coalesce(string_agg(name, ','), '') FROM pg_prepared_statements;
                     {call}
                 END $$;
             SET search_path TO {schema}, public, pg_catalog"
        ))
        .await
        .expect("shadow the function");
    log
}

/// What the shadowing function recorded, one entry for each call. It is
/// read by a simple query, which prepares nothing.
async fn recorded(table: &AppendTable, log: &str) -> Vec<String> {
    table
        .client
        .simple_query(&format!("SELECT names FROM {log}"))
        .await
        .expect("read the log")
        .into_iter()
        .filter_map(|message| match message {
            tokio_postgres::SimpleQueryMessage::Row(row) => row.get(0).map(str::to_owned),
            _ => None,
        })
        .collect()
}

/// Every call was recorded with no prepared statement on the session.
fn assert_called_unnamed(recorded: &[String]) {
    assert!(!recorded.is_empty(), "the function was called");
    assert!(recorded.iter().all(String::is_empty), "{recorded:?}");
}

// No Go test. The identity sequence read is the unnamed statement.
#[tokio::test]
async fn given_a_first_append_when_it_reads_the_identity_sequence_then_no_statement_is_prepared() {
    // Given
    let table = AppendTable::new("unnamed_seq_").await;
    let log = record_prepared_in(&table, "pg_get_serial_sequence", "text, text", "text").await;

    // When
    table.append_seqs(&[test_event("quote", "x")]).await;

    // Then
    assert_called_unnamed(&recorded(&table, &log).await);
}

// No Go test. The primary key read, after a gap marker takes the next
// value, is the unnamed statement. The shadowing function is volatile, so
// it runs once for each row of `pg_constraint` the read scans.
#[tokio::test]
async fn given_a_taken_sequence_when_the_primary_key_is_read_then_no_statement_is_prepared() {
    // Given
    let table = AppendTable::new("unnamed_key_").await;
    let log = record_prepared_in(&table, "to_regclass", "text", "regclass").await;
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;

    // When
    table.append_seqs(&[test_event("quote", "x")]).await;

    // Then
    assert_called_unnamed(&recorded(&table, &log).await);
}

// No Go test. The notification is the unnamed statement.
#[tokio::test]
async fn given_an_append_when_it_notifies_then_no_statement_is_prepared() {
    // Given
    let table = AppendTable::new("unnamed_notify_").await;
    let log = record_prepared_in(&table, "pg_notify", "text, text", "void").await;

    // When
    table.append_seqs(&[test_event("quote", "x")]).await;

    // Then
    assert_called_unnamed(&recorded(&table, &log).await);
}
