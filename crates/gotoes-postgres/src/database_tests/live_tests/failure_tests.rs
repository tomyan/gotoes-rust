//! The shared reader when something fails: its `LISTEN` connection, or the
//! table it reads.

use std::time::Duration;

use gotoes::Start;
use tokio_postgres::error::SqlState;

use super::{LiveTable, next, quote};
use crate::{Error, ListenStage, Warning};

/// Ends the store's `LISTEN` backend, as the server would.
async fn terminate_listener(table: &LiveTable) {
    let ended: bool = table
        .client
        .query_one(
            "SELECT bool_or(pg_terminate_backend(pid)) FROM pg_stat_activity
             WHERE backend_type = 'client backend' AND query = $1",
            &[&format!("LISTEN \"{}\"", table.table)],
        )
        .await
        .expect("end the listener's backend")
        .get(0);
    assert!(ended, "the listener's backend was found");
}

// Go: TestSharedReader_GivenTheListenerConnectionIsTerminated_ThenAWarningNamesItAndTheStreamsStillDeliver
#[tokio::test]
async fn given_the_listener_connection_is_terminated_then_a_warning_names_it_and_the_streams_still_deliver()
 {
    let table = LiveTable::started().await;
    let mut streams = [
        table.stream(Vec::new(), Start::Now).await,
        table.stream(Vec::new(), Start::Now).await,
    ];
    terminate_listener(&table).await;
    let warned = tokio::time::timeout(Duration::from_secs(2), async {
        while table.warnings.lock().expect("lock").is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(warned.is_ok(), "a warning after the termination");
    table
        .store
        .add_event(quote("after-termination"))
        .await
        .expect("append");
    let warnings = table.warnings.lock().expect("lock").clone();
    assert!(
        matches!(warnings.as_slice(), [Warning::ListenFailed(failure)] if failure.stage == ListenStage::Lost),
        "{warnings:?}"
    );
    let text = &table.warned()[0];
    assert!(text.starts_with("listener connection lost"), "{text}");
    assert!(
        text.contains(&format!("table {0}, channel {0}", table.table)),
        "{text}"
    );
    for stream in &mut streams {
        let event = next(stream).await.expect("delivered by the poll");
        assert_eq!(event.event.metadata.id, "after-termination");
    }
}

// Go: TestSharedReader_GivenItsTableIsDropped_ThenEveryLiveNextAndEveryLaterLiveQueryReturnTheReadersError
#[tokio::test]
async fn given_its_table_is_dropped_then_every_live_poll_and_every_later_live_query_yield_the_readers_error()
 {
    let table = LiveTable::started().await;
    let mut waiting = table.stream(Vec::new(), Start::Now).await;
    table.execute("DROP TABLE {table}").await;
    let failed = next(&mut waiting).await.expect_err("the reader's failure");
    let again = next(&mut waiting).await.expect_err("the same failure");
    let mut later = table.stream(Vec::new(), Start::Now).await;
    let refused = next(&mut later).await.expect_err("refused");
    for error in [&failed, &again, &refused] {
        assert!(matches!(error, Error::Read(_)), "{error:?}");
        assert_eq!(sqlstate(error), Some(SqlState::UNDEFINED_TABLE), "{error}");
        assert_eq!(error.to_string(), failed.to_string());
    }
}

/// The first SQLSTATE in `error`'s chain.
fn sqlstate(error: &Error) -> Option<SqlState> {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(next) = cause {
        if let Some(code) = next
            .downcast_ref::<tokio_postgres::Error>()
            .and_then(tokio_postgres::Error::code)
        {
            return Some(code.clone());
        }
        cause = next.source();
    }
    None
}
