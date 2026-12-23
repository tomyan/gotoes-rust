//! The fields of a frame of `PROTOCOL.md` section 7, and its form.

use super::{Fields, Frame, parse_id};

/// The frames `text`'s lines make, with a limit of 1000 bytes a frame.
fn frames(text: &str) -> Vec<Frame> {
    let mut fields = Fields::default();
    text.split('\n')
        .filter_map(|line| fields.line(line.as_bytes(), 1000))
        .collect()
}

fn malformed(text: &str) -> Frame {
    Frame::Malformed(text.to_owned())
}

#[test]
fn given_each_form_of_section_7_then_it_is_read() {
    assert_eq!(
        frames(
            "id: 0\n\n: heartbeat\n\nid:3\nevent:quote_received_v1\ndata: {\"a\":\ndata:  1}\n\n\
             event: gotoes.stream_end\ndata: {}\n\nevent: gotoes.error\ndata: {}\n\n\
             event: gotoes.error\n\nevent: gotoes.progress\n\nretry: 5\n\n"
        ),
        [
            Frame::Start(Some(0), None),
            Frame::Event {
                id: "3".to_owned(),
                event: "quote_received_v1".to_owned(),
                data: "{\"a\":\n 1}".to_owned(),
            },
            Frame::End,
            Frame::Error("{}".to_owned()),
            Frame::Error(String::new()),
            Frame::OtherControl,
        ]
    );
}

#[test]
fn given_a_field_written_twice_in_a_frame_then_its_last_value_is_read() {
    assert_eq!(
        frames("id: 1\nid: 2\n\nid: 3\nevent: a\nevent: b\ndata: {}\n\n"),
        [
            Frame::Start(Some(2), None),
            Frame::Event {
                id: "3".to_owned(),
                event: "b".to_owned(),
                data: "{}".to_owned(),
            },
        ]
    );
}

#[test]
fn given_frames_each_within_the_limit_then_the_limit_starts_again_at_each() {
    let mut fields = Fields::default();
    for _ in 0..3 {
        assert_eq!(fields.line(b"id: 12345678", 12), None);
        assert_eq!(
            fields.line(b"", 12),
            Some(Frame::Start(Some(12_345_678), None))
        );
    }
}

#[test]
fn given_frames_of_no_form_then_each_is_malformed() {
    assert_eq!(
        frames("data: {}\n\nid: 1\nevent: e\n\nid: x\n\nid:  \n\n"),
        [
            malformed("a frame with data and neither an id nor an event"),
            malformed("a frame with an id and an event but no data"),
            malformed("a start frame whose id \"x\" is not an integer from 0 to 9007199254740991"),
            malformed("a start frame whose id \" \" is not an integer from 0 to 9007199254740991"),
        ]
    );
}

// New (founder decision 78): a start frame whose id is empty, however the
// Server-Sent Events format writes it, is a start at no sequence.
#[test]
fn given_a_start_frame_with_an_empty_id_then_it_is_a_start_at_no_sequence() {
    assert_eq!(
        frames("id:\n\nid: \n\nid\n\nid: 4\nid:\n\nid:\nid: 0\n\n"),
        [
            Frame::Start(None, None),
            Frame::Start(None, None),
            Frame::Start(None, None),
            Frame::Start(None, None),
            Frame::Start(Some(0), None),
        ]
    );
}

// New (slice Q2): a start frame may carry a `data:` line, the window of
// a `latest_n` query, which the frame hands over as it is.
#[test]
fn given_a_start_frame_with_a_data_line_then_its_data_is_kept() {
    assert_eq!(
        frames("id: 3\ndata: {\"window\":{\"count\":0}}\n\nid:\ndata: x\n\n"),
        [
            Frame::Start(Some(3), Some(r#"{"window":{"count":0}}"#.to_owned())),
            Frame::Start(None, Some("x".to_owned())),
        ]
    );
}

#[test]
fn given_a_line_that_is_not_utf_8_or_a_frame_over_the_limit_then_it_is_malformed() {
    let mut fields = Fields::default();
    assert_eq!(
        fields.line(b"data: \xff", 100),
        Some(malformed("a line that is not UTF-8"))
    );
    assert_eq!(fields.line(b"", 100), None);

    let mut fields = Fields::default();
    assert_eq!(fields.line(b"data: 1234", 20), None);
    assert_eq!(fields.line(b"data: 1234", 20), None);
    assert_eq!(
        fields.line(b"x", 20),
        Some(malformed(
            "a frame longer than the client reads (Settings::max_response_bytes)"
        ))
    );
    assert_eq!(fields.line(b"", 20), None);
}

#[test]
fn given_ids_then_only_decimal_integers_from_0_to_2_to_the_53_less_1_are_read() {
    let table = [
        ("0", Some(0)),
        ("7", Some(7)),
        ("007", Some(7)),
        ("9007199254740991", Some(9_007_199_254_740_991)),
        ("9007199254740992", None),
        ("99999999999999999999", None),
        ("", None),
        ("-1", None),
        ("+1", None),
        ("1.0", None),
        (" 1", None),
        ("1e0", None),
    ];
    for (id, expected) in table {
        assert_eq!(parse_id(id), expected, "{id:?}");
    }
}
