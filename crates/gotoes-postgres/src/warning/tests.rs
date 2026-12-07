//! Tests of the warnings and of the handler they are given to.

use std::sync::{Arc, Mutex};

use gotoes::Seq;

use super::{NotifyFailure, Warning, WarningHandler};
use crate::TableName;
use crate::driver_error::cause_text;

/// A driver error with no server behind it: a connection to a socket
/// directory that does not exist, refused at once.
async fn unreachable_error() -> tokio_postgres::Error {
    match tokio_postgres::Config::new()
        .host("/nonexistent-socket-directory")
        .port(1)
        .connect(tokio_postgres::NoTls)
        .await
    {
        Ok(_) => panic!("no server listens in a directory that does not exist"),
        Err(error) => error,
    }
}

fn failure(error: tokio_postgres::Error) -> NotifyFailure {
    NotifyFailure {
        table: TableName::try_from("carrier_quotes").expect("a table name"),
        channel: "carrier_quotes".to_owned(),
        seq: Seq::try_from(42).expect("a sequence"),
        batch_size: 10,
        error: Arc::new(error),
    }
}

// Go: requireNotifyWarning (notify_failure_test.go) reads Go's message
// and the attributes table, channel, sequence and the error's text from
// the log line; batch_size from the batch case.
#[tokio::test]
async fn given_a_failed_notification_then_its_text_is_go_s_message_and_attributes() {
    let error = unreachable_error().await;
    let cause = cause_text(&error);

    let warning = Warning::NotifyFailed(failure(error));

    assert_eq!(
        warning.to_string(),
        format!(
            "append committed but its notification failed; listeners will see it on their next poll: table carrier_quotes, channel carrier_quotes, sequence 42, batch size 10: {cause}"
        )
    );
}

// No Go test: decision 3's handler. One that is set is given each
// warning, in order; with none set, a warning is dropped.
#[tokio::test]
async fn given_a_handler_or_none_when_warned_then_the_handler_alone_receives_each_warning() {
    let received = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&received);
    let handler = WarningHandler::new(move |warning: Warning| {
        sink.lock().expect("not poisoned").push(warning.to_string());
    });
    let first = Warning::NotifyFailed(failure(unreachable_error().await));
    let second = {
        let mut failure = failure(unreachable_error().await);
        failure.seq = Seq::try_from(43).expect("a sequence");
        Warning::NotifyFailed(failure)
    };
    let texts = [first.to_string(), second.to_string()];

    handler.warn(first.clone());
    handler.warn(second);
    WarningHandler::default().warn(first);

    assert_eq!(*received.lock().expect("not poisoned"), texts);
    assert_eq!(format!("{handler:?}"), "set");
    assert_eq!(format!("{:?}", WarningHandler::default()), "none");
}

// Go: the listener's three `slog.Warn` calls (`shared_reader.go` at Start,
// `notification_listener.go` after), each message with its attributes: at
// start the endpoint, after it the channel, which is the table's name.
#[test]
fn given_a_listener_failure_at_each_stage_then_its_text_is_gos_message_and_attributes() {
    use crate::{ListenFailure, ListenStage};
    let failure = |stage| ListenFailure {
        table: crate::TableName::try_from("carrier_quotes").expect("a table name"),
        stage,
        error: Arc::new(std::io::Error::other("connection refused")),
    };
    assert_eq!(
        Warning::ListenFailed(failure(ListenStage::AtStart)).to_string(),
        "postgresstore: the store's LISTEN connection could not be opened at Start; the reader wakes on its 100 ms poll until it opens, and tries again 1 s later, doubling to a minute: table carrier_quotes, endpoint primary: failed to listen on channel \"carrier_quotes\": connection refused"
    );
    assert_eq!(
        failure(ListenStage::Lost).to_string(),
        "listener connection lost; live reads continue by polling until it reconnects: table carrier_quotes, channel carrier_quotes: connection refused"
    );
    assert_eq!(
        failure(ListenStage::Reconnecting).to_string(),
        "listener connection attempt failed; live reads continue by polling until it reconnects: table carrier_quotes, channel carrier_quotes: connection refused"
    );
}
