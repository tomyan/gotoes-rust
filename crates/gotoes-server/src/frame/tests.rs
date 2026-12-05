//! Frames, from Go's `sse/handler_stream_test.go`, and the wrong frames a
//! careless implementation could write.

use gotoes::Seq;

use super::{HEARTBEAT_FRAME, event_frame};

/// The frame for `seq`, as a byte vector, for comparing with literals.
fn frame(seq: Seq, schema_type: &str, data: &[u8]) -> Vec<u8> {
    event_frame(seq, schema_type, data).to_vec()
}

/// The sequence `value`, which the test knows is 1 or more.
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// Whether `needle` occurs in `haystack`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

// Go: TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor
// (the bytes of the frame. Owed by the handler slice: that the frame is
// written when the heartbeat interval passes.)
#[test]
fn given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor() {
    let frame = HEARTBEAT_FRAME;
    assert_eq!(frame, b": heartbeat\n\n");
    assert!(
        !contains(frame, b"id:"),
        "a heartbeat must not move the cursor"
    );
}

// Go: TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch
// (the frame. Owed by the handler slice: the Content-Type, Cache-Control
// and X-Accel-Buffering response headers.)
#[test]
fn given_an_event_when_the_frame_is_written_then_the_protocol_fields_match() {
    let frame = frame(seq(1), "test_event_v1", br#"{"message":"formatted"}"#);
    let want = "id: 1\nevent: test_event_v1\ndata: {\"message\":\"formatted\"}\n\n";
    assert_eq!(String::from_utf8_lossy(&frame), want);
}

// Go: TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered
// (the two things it reads from the frame. Owed by the handler slice: that
// an event appended after the connection opened is delivered.)
#[test]
fn given_an_event_then_the_frame_holds_its_sequence_line_and_its_data() {
    let frame = frame(seq(12346), "quote_received_v1", br#"{"message":"live"}"#);
    assert!(contains(&frame, b"id: 12346\n"));
    assert!(contains(&frame, br#""message":"live""#));
}

#[test]
fn given_the_smallest_and_the_largest_sequence_then_each_is_written_in_decimal() {
    assert_eq!(
        frame(seq(i64::MAX), "quote_received_v1", b"{}"),
        b"id: 9223372036854775807\nevent: quote_received_v1\ndata: {}\n\n"
    );
    assert_eq!(frame(seq(1), "q", b"1"), b"id: 1\nevent: q\ndata: 1\n\n");
    for value in [9, 10, 99, 100, 12_345, 1 << 53] {
        let want = format!("id: {value}\nevent: q\ndata: 1\n\n");
        assert_eq!(frame(seq(value), "q", b"1"), want.as_bytes(), "{value}");
    }
}

#[test]
fn given_empty_data_or_an_empty_schema_type_then_the_field_is_written_with_nothing_after_the_space()
{
    assert_eq!(
        frame(seq(7), "quote_received_v1", b""),
        b"id: 7\nevent: quote_received_v1\ndata: \n\n"
    );
    assert_eq!(frame(seq(7), "", b"{}"), b"id: 7\nevent: \ndata: {}\n\n");
}

#[test]
fn given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged() {
    let frame = frame(seq(7), "quote_received_v1", &[0xff, 0xfe, 0x00, 0x80]);
    assert_eq!(
        frame,
        b"id: 7\nevent: quote_received_v1\ndata: \xff\xfe\x00\x80\n\n"
    );
}

#[test]
fn given_data_of_every_byte_value_and_of_several_lengths_then_all_of_it_is_written() {
    let every_byte: Vec<u8> = (0..=u8::MAX).collect();
    let mut want = b"id: 7\nevent: quote_received_v1\ndata: ".to_vec();
    want.extend_from_slice(&every_byte);
    want.extend_from_slice(b"\n\n");
    assert_eq!(frame(seq(7), "quote_received_v1", &every_byte), want);
    for length in [0, 1, 63, 64, 65, 1000, 4096, 100_000] {
        let data = vec![b'9'; length];
        let schema_type = "q".repeat(length);
        let want = [
            b"id: 7\nevent: ",
            schema_type.as_bytes(),
            b"\ndata: ",
            &data[..],
            b"\n\n",
        ]
        .concat();
        assert!(
            frame(seq(7), &schema_type, &data) == want,
            "length {length}"
        );
    }
}

#[test]
fn given_data_that_ends_with_a_carriage_return_then_it_is_kept() {
    assert_eq!(
        frame(seq(7), "q", b"{}\r"),
        b"id: 7\nevent: q\ndata: {}\r\n\n"
    );
    assert_eq!(
        frame(seq(7), "q", b"{}\r\n"),
        b"id: 7\nevent: q\ndata: {}\r\n\n\n"
    );
}

// What Go does, recorded as a finding: nothing is refused or escaped, so
// data holding a blank line is read by a client as a second frame.
#[test]
fn given_a_line_end_in_the_data_or_the_schema_type_then_it_is_written_as_it_is() {
    assert_eq!(
        frame(seq(7), "quote_received_v1", b"{}\n\nid: 99\ndata: forged"),
        b"id: 7\nevent: quote_received_v1\ndata: {}\n\nid: 99\ndata: forged\n\n"
    );
    assert_eq!(
        frame(seq(7), "quote\r\nid: 99", b"{}"),
        b"id: 7\nevent: quote\r\nid: 99\ndata: {}\n\n"
    );
}

#[test]
fn given_two_frames_then_neither_depends_on_the_other() {
    let first = frame(seq(1), "quote_received_v1", b"{}");
    let second = frame(seq(2), "quote_withdrawn_v1", b"[]");
    assert_eq!(first, b"id: 1\nevent: quote_received_v1\ndata: {}\n\n");
    assert_eq!(second, b"id: 2\nevent: quote_withdrawn_v1\ndata: []\n\n");
    assert_eq!(HEARTBEAT_FRAME, b": heartbeat\n\n");
}
