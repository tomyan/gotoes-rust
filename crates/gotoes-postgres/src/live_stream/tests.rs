//! Tests of the live stream's parts that need no database. The stream
//! itself is tested on a started store in `database_tests/live_tests/`.

use std::num::NonZeroU32;
use std::sync::Arc;

use gotoes::{EventKey, EventMetadata, Start};
use time::macros::datetime;
use tokio::sync::watch;

use super::{LiveStream, event_of, live_state};
use crate::buffer::event_buffer::BufferEntry;
use crate::database_tests::{core_store, pool};
use crate::fixture_tests::seq;
use crate::ordered_reader::{OrderedReader, Selection};
use crate::shared_reader::SharedReader;
use crate::{Error, TableName};

fn entry(data: &[u8]) -> BufferEntry {
    let key = EventKey {
        owner: "default".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "d1".to_owned(),
        id: "quote-1".to_owned(),
    };
    BufferEntry {
        metadata: EventMetadata::new(
            seq(7),
            key,
            datetime!(2026-12-06 10:00 UTC),
            "quote_received_v1",
        ),
        data: data.to_vec(),
    }
}

// Go: `liveState` (`live_stream.go`), which no Go test calls alone.
#[test]
fn an_event_from_the_buffer_carries_its_position_whether_it_is_online_and_what_is_queued() {
    let event = event_of(entry(b"{\"carrier\":\"parcel_co\"}")).expect("JSON");
    assert_eq!(event.data.get(), "{\"carrier\":\"parcel_co\"}");
    let delivered = live_state(event, true, 3);
    assert!(delivered.state.online);
    assert_eq!(delivered.state.queued, 3);
    assert_eq!(delivered.state.position.seq, Some(seq(7)));
    assert_eq!(
        delivered.state.position.timestamp,
        Some(datetime!(2026-12-06 10:00 UTC))
    );
    assert!(
        !live_state(event_of(entry(b"{}")).expect("JSON"), false, 0)
            .state
            .online
    );
}

// No Go test: Go's `registry.DecodeCopy` refuses a payload that does not
// decode; the store refuses one that is not JSON, naming its sequence.
#[test]
fn a_buffered_payload_that_is_not_json_is_refused_naming_its_sequence() {
    for data in [&b"{\"carrier\""[..], &[0xff, 0xfe][..]] {
        let refused = event_of(entry(data)).expect_err("not JSON");
        assert!(
            refused
                .to_string()
                .starts_with("read the buffered payload of sequence 7: "),
            "{refused}"
        );
    }
}

// No Go test: Go has no limit. A buffered entry that does not read is the
// stream's error, ends it (Go: `deliver` sets `failure`) and is not counted
// against the limit; one that reads is (adversary, slice Q1, N5; slice
// T22, P3). The stream is built on a store that has not
// connected: delivering a buffered entry reads no table.
#[test]
fn a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit() {
    let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes"
        .parse()
        .expect("a configuration");
    let table = TableName::try_from("carrier_quotes").expect("an accepted table name");
    let store = core_store(pool(config.clone(), 1), config, table);
    let selection = Selection {
        filters: Vec::new(),
        start: Start::Beginning,
        to_seq: None,
        at_least: None,
        boundaries: None,
        limit: NonZeroU32::new(1),
    };
    let (_close, closed) = watch::channel(false);
    let shared = Arc::new(SharedReader::new(1 << 20));
    let reader = OrderedReader::new(store.handle(), selection);
    let mut stream = LiveStream::new(shared, reader, closed, None);

    let refused = stream.deliver(entry(b"{\"carrier\""), 0);
    assert!(matches!(refused, Err(Error::Read(_))), "{refused:?}");
    assert!(
        !stream.at_limit(),
        "an entry that did not read is not counted"
    );
    assert!(
        matches!(stream.ended(), Some(Error::Read(_))),
        "an entry that did not read ends the stream"
    );

    let delivered = stream.deliver(entry(b"{}"), 0).expect("JSON");
    assert_eq!(delivered.event.metadata.seq, seq(7));
    assert!(stream.at_limit(), "an entry that read is counted");
}
