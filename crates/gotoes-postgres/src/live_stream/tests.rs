//! Tests of the live stream's parts that need no database. The stream
//! itself is tested on a started store in `database_tests/live_tests/`.

use gotoes::{EventKey, EventMetadata};
use time::macros::datetime;

use super::{event_of, live_state};
use crate::buffer::event_buffer::BufferEntry;
use crate::fixture_tests::seq;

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
