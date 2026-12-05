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
