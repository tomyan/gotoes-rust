//! An event's metadata kept in columns reads back exactly as it was
//! written: empty text and an empty agent, an erasure without a time, and
//! the earliest and latest times `OffsetDateTime` holds in any offset
//! (`TIDY.md`, "2026-12-30, slice SQ1", items 9 and 10; the memory store
//! keeps the metadata it is given). Not in Go, whose stores keep the
//! metadata as JSON.

use gotoes::{ErasureConfig, Event, EventKey, EventMetadata, Origin, Seq};
use rusqlite::Connection;
use serde_json::value::RawValue;
use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use crate::Error;
use crate::common::prepare;
use crate::common::sql::{event, insert};

fn database() -> Connection {
    let mut connection = Connection::open_in_memory().expect("a database");
    prepare(&mut connection, None).expect("the tables and the counter");
    connection
}

fn offset(hours: i8, minutes: i8, seconds: i8) -> UtcOffset {
    UtcOffset::from_hms(hours, minutes, seconds).expect("an offset")
}

/// An event at sequence 1, every text of its key empty, created at
/// `created`.
fn blank(created: OffsetDateTime) -> Event {
    let key = EventKey {
        owner: String::new(),
        namespace: String::new(),
        aggregate_type: String::new(),
        aggregate_id: String::new(),
        id: String::new(),
    };
    let seq = Seq::try_from(1).expect("a sequence");
    Event {
        metadata: EventMetadata::new(seq, key, created, ""),
        data: RawValue::from_string("{}".to_owned()).expect("JSON"),
    }
}

/// `written` stored and read back by its sequence.
fn round_trip(written: &Event) -> Event {
    let connection = database();
    insert(&connection, std::slice::from_ref(written)).expect("inserted");
    event(&connection, written.metadata.seq)
        .expect("a read")
        .expect("the event")
}

/// Whether `read` is `written` to the nanosecond, in the same offset:
/// `OffsetDateTime`'s `==` compares instants only.
fn same_time(read: OffsetDateTime, written: OffsetDateTime) -> bool {
    read == written && read.offset() == written.offset()
}

#[test]
fn given_empty_text_in_every_field_and_an_empty_agent_then_each_reads_back_as_written() {
    let mut written = blank(OffsetDateTime::UNIX_EPOCH);
    written.metadata.origin = Origin {
        actor: String::new(),
        agent: Some(String::new()),
    };

    let read = round_trip(&written);

    assert_eq!(read.metadata, written.metadata);
    assert_eq!(read.data.get(), written.data.get());
    assert_eq!(read.metadata.origin.agent.as_deref(), Some(""));
}

#[test]
fn given_no_agent_then_it_reads_back_as_none_and_not_empty() {
    let mut written = blank(OffsetDateTime::UNIX_EPOCH);
    written.metadata.origin = Origin::new("carrier:acme");

    assert_eq!(round_trip(&written).metadata.origin.agent, None);
}

#[test]
fn given_an_erasure_without_a_time_then_it_reads_back_apart_from_no_erasure() {
    let without = blank(OffsetDateTime::UNIX_EPOCH);
    let mut with = blank(OffsetDateTime::UNIX_EPOCH);
    with.metadata.erasure = Some(ErasureConfig::default());

    assert_eq!(round_trip(&without).metadata.erasure, None);
    assert_eq!(
        round_trip(&with).metadata.erasure,
        Some(ErasureConfig::default())
    );
}

#[test]
fn given_the_extreme_times_in_the_extreme_offsets_then_each_reads_back_as_written() {
    let latest = offset(-25, -59, -59);
    let earliest = offset(25, 59, 59);
    let cases = [
        (
            PrimitiveDateTime::MIN.assume_offset(earliest),
            PrimitiveDateTime::MAX.assume_offset(latest),
        ),
        (
            PrimitiveDateTime::MAX.assume_offset(latest),
            PrimitiveDateTime::MIN.assume_offset(earliest),
        ),
        (
            PrimitiveDateTime::MIN.assume_utc(),
            PrimitiveDateTime::MAX.assume_utc(),
        ),
        (
            OffsetDateTime::UNIX_EPOCH.to_offset(offset(5, 30, 15)),
            OffsetDateTime::UNIX_EPOCH
                .replace_nanosecond(999_999_999)
                .expect("a time")
                .to_offset(offset(-9, -45, -1)),
        ),
    ];
    for (created, expires_at) in cases {
        let mut written = blank(created);
        written.metadata.erasure = Some(ErasureConfig::at(expires_at));

        let read = round_trip(&written).metadata;

        assert!(
            same_time(read.created, created),
            "{:?} for {created:?}",
            read.created
        );
        let read_expiry = read.erasure.and_then(|erasure| erasure.expires_at);
        assert!(
            read_expiry.is_some_and(|read| same_time(read, expires_at)),
            "{read_expiry:?} for {expires_at:?}"
        );
    }
}

/// The read of the event at sequence 1 after `change` is made to its row.
fn read_after(change: &str) -> Result<Option<Event>, Error> {
    let connection = database();
    let mut written = blank(OffsetDateTime::UNIX_EPOCH);
    written.metadata.erasure = Some(ErasureConfig::at(OffsetDateTime::UNIX_EPOCH));
    insert(&connection, &[written]).expect("inserted");
    connection.execute_batch(change).expect("changed");
    event(&connection, Seq::try_from(1).expect("a sequence"))
}

/// A change to a row the store wrote, and a part of the `Storage` detail its
/// read gives.
const NOT_WRITTEN_BY_THE_STORE: [(&str, &str); 14] = [
    ("UPDATE events SET created_offset = 93600", "out of range"),
    ("UPDATE events SET created_offset = -93600", "out of range"),
    (
        "UPDATE events SET created_nanos = 1000000000",
        "out of range",
    ),
    ("UPDATE events SET created_nanos = -1", "out of range"),
    (
        "UPDATE events SET created_seconds = 9223372036854775807",
        "out of range",
    ),
    ("UPDATE events SET expires_offset = 93600", "out of range"),
    (
        "UPDATE events SET expires_nanos = NULL",
        "an expiry stored in part",
    ),
    (
        "UPDATE events SET expires_offset = NULL",
        "an expiry stored in part",
    ),
    (
        "UPDATE events SET expires_seconds = NULL",
        "an expiry stored in part",
    ),
    (
        "UPDATE events SET erasure = 0",
        "an expiry stored without an erasure",
    ),
    (
        "UPDATE events SET erasure = 0, expires_seconds = NULL",
        "an expiry stored without an erasure",
    ),
    (
        "UPDATE events SET erasure = 0, expires_seconds = NULL, expires_nanos = NULL",
        "an expiry stored without an erasure",
    ),
    ("UPDATE events SET data = 'not json'", "expected"),
    ("UPDATE events SET erasure = 'yes'", "Invalid column type"),
];

#[test]
fn given_a_row_the_store_did_not_write_then_its_read_is_storage() {
    for (change, detail) in NOT_WRITTEN_BY_THE_STORE {
        let read = read_after(change);

        assert!(
            matches!(&read, Err(Error::Storage { detail: got }) if got.contains(detail)),
            "{change}: {read:?}"
        );
    }
}

/// A change that writes a value of the wrong type into one column, and
/// the `Storage` detail its read gives: rusqlite's text.
const WRONG_TYPE: [(&str, &str); 8] = [
    (
        "UPDATE events SET erasure = 'yes'",
        "Invalid column type Text at index: 10, name: erasure",
    ),
    (
        "UPDATE events SET erasure = 1.5",
        "Invalid column type Real at index: 10, name: erasure",
    ),
    (
        "UPDATE events SET expires_seconds = 'soon'",
        "Invalid column type Text at index: 11, name: expires_seconds",
    ),
    (
        "UPDATE events SET erasure = CAST(X'FF' AS TEXT)",
        "Invalid column type Text at index: 10, name: erasure",
    ),
    (
        "UPDATE events SET erasure = 'yes', actor = X'00'",
        "Invalid column type Text at index: 10, name: erasure",
    ),
    (
        "UPDATE events SET actor = X'00'",
        "Invalid column type Blob at index: 14, name: actor",
    ),
    (
        "UPDATE events SET expires_seconds = CAST(X'FF' AS TEXT)",
        "Invalid column type Text at index: 11, name: expires_seconds",
    ),
    (
        "UPDATE events SET owner = CAST(X'FF' AS TEXT)",
        "invalid utf-8 sequence of 1 bytes from index 0 at index 1",
    ),
];

// A column of the wrong type gives rusqlite's text, with the column's name,
// as the store gave it when it read its rows with rusqlite's `Row::get`,
// for the first column read in order, whatever a later column holds (slice
// DO2's cold review, finding 1).
#[test]
fn given_a_column_of_the_wrong_type_then_its_read_names_the_column() {
    for (change, detail) in WRONG_TYPE {
        let read = read_after(change);

        assert!(
            matches!(&read, Err(Error::Storage { detail: got }) if got == detail),
            "{change}: {read:?}"
        );
    }
}
