//! The notification statements against `golden/postgres_erasure.json`, and
//! the assertions of Go's notification tests that need no database.

use serde::Deserialize;

use super::{NOTIFY_SQL, listen_statement, notify_statement};
use crate::bound_statement::Parameter;
use crate::bound_statement::tests::{GOLDEN, Sent, accepted_table, sent};
use crate::notification::notification_channel;
use crate::table_name::tests::table_name;

#[derive(Deserialize)]
struct Golden {
    notify: Vec<Notify>,
    listen: Vec<Listen>,
}

#[derive(Deserialize)]
struct Notify {
    table: String,
    seqs: Vec<i64>,
    sent: Option<Sent>,
}

#[derive(Deserialize)]
struct Listen {
    table: String,
    channel: String,
    sql: String,
}

fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("golden/postgres_erasure.json decodes")
}

#[test]
fn given_each_committed_batch_go_was_given_then_the_notification_or_its_absence_is_gos() {
    let cases = golden().notify;
    assert_eq!(cases.len(), 56, "the number of cases the generator writes");
    let mut refused = 0;
    for case in cases {
        let Some(table) = accepted_table(&case.table, &mut refused) else {
            continue;
        };
        let statement = notify_statement(&table, &case.seqs);

        assert_eq!(
            statement.as_ref().map(sent),
            case.sent,
            "seqs {:?}",
            case.seqs
        );
    }
    assert_eq!(refused, 15);
}

#[test]
fn given_each_channel_go_was_given_then_the_listen_statement_is_what_lib_pq_sends() {
    let cases = golden().listen;
    assert_eq!(cases.len(), 67, "the number of cases the generator writes");
    for case in cases {
        assert_eq!(
            listen_statement(&case.channel),
            case.sql,
            "channel {:?}",
            case.channel
        );
    }
}

#[test]
fn given_each_table_go_was_given_then_its_channel_is_gos() {
    let cases: Vec<Listen> = golden()
        .listen
        .into_iter()
        .filter(|case| !case.table.is_empty())
        .collect();
    assert_eq!(
        cases.len(),
        19,
        "the tables the generator made stores on, less the empty name"
    );
    let mut refused = 0;
    for case in cases {
        let Some(table) = accepted_table(&case.table, &mut refused) else {
            continue;
        };
        assert_eq!(notification_channel(&table), case.channel);
    }
    assert_eq!(refused, 14);
}

// Go: TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified
// and TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified
// (postgresstore/notification_channel_test.go). Go listens on the table's
// name and waits for a payload of fmt.Sprint(seq); both appends send through
// notifyCommitted. Here: the statement an append of one sequence sends.
#[test]
fn given_a_store_on_its_own_table_when_one_event_is_appended_then_the_tables_channel_is_notified_with_its_sequence()
 {
    let statement =
        notify_statement(&table_name("carrier_quotes"), &[12346]).expect("one sequence notifies");

    assert_eq!(statement.sql, NOTIFY_SQL);
    assert_eq!(
        statement.parameters,
        [
            Parameter::Text("carrier_quotes".to_owned()),
            Parameter::Text("12346".to_owned())
        ]
    );
}

// Go: TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence
// (postgresstore/notification_channel_test.go): the payloads received are
// exactly [fmt.Sprint(slices.Max(seqs))].
#[test]
fn given_ten_events_are_appended_then_one_notification_carries_the_highest_sequence() {
    let seqs: Vec<i64> = (501..=510).collect();

    let statement = notify_statement(&table_name("quotes"), &seqs).expect("ten sequences notify");

    assert_eq!(
        statement.parameters,
        [
            Parameter::Text("quotes".to_owned()),
            Parameter::Text("510".to_owned())
        ]
    );
}

// Go: requireNotifyWarning (postgresstore/notify_failure_test.go) expects
// "table=events" and "channel=events": the default table keeps the channel
// "events" (notification_channel.go).
#[test]
fn given_the_default_table_then_its_channel_is_events() {
    assert_eq!(notification_channel(&table_name("events")), "events");
}

// Go: awaitListenOn (postgresstore/notification_channel_test.go) states the
// statement as fmt.Sprintf("LISTEN %s", pq.QuoteIdentifier(channel)).
#[test]
fn given_the_default_channel_then_the_listen_statement_quotes_it() {
    assert_eq!(listen_statement("events"), "LISTEN \"events\"");
}

#[test]
fn given_the_notify_statement_then_its_text_is_gos() {
    assert_eq!(NOTIFY_SQL, "SELECT pg_notify($1, $2)");
}

// The channel is the table name as given: Go's notificationChannel returns
// it unchanged, and so does `notification_channel`. Go's functions take any
// string, and the reference file records a name with capitals and the empty
// name, which Go's table-name check refuses before a store exists; here the
// functions take a `TableName`, which cannot hold either.
#[test]
fn given_a_table_name_then_the_channel_and_the_notification_are_its_text_and_no_refused_name_reaches_them()
 {
    let table = table_name("carrier_quotes_2026");

    let statement = notify_statement(&table, &[1]).expect("one sequence notifies");

    assert_eq!(notification_channel(&table), "carrier_quotes_2026");
    assert_eq!(
        statement.parameters,
        [
            Parameter::Text("carrier_quotes_2026".to_owned()),
            Parameter::Text("1".to_owned())
        ]
    );
    assert!(crate::TableName::try_from("Quotes").is_err());
    assert!(crate::TableName::try_from("").is_err());
}
