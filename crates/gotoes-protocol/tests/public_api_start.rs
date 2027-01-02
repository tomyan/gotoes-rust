//! Uses the start line and the start frame's data of slice SQ4 only through
//! the crate's public items, naming every field and every variant.

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, StoreError, StoreErrorKind, WindowEnd};
use gotoes_protocol::{Error, StartAt, StartData, StartDecodeError, StartExpected, StartLine};
use time::macros::datetime;

fn every_start(seq: Seq) -> [StartAt; 3] {
    [StartAt::Beginning, StartAt::After(seq), StartAt::NoSequence]
}

fn every_field(seq: Seq) -> StartData {
    let end = WindowEnd {
        seq,
        created: datetime!(2026-11-29 10:15:30 UTC),
    };
    let window = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: end,
        last: end,
    };
    StartData::default()
        .with_window(window)
        .with_from_time(datetime!(2026-11-29 10:00 UTC))
}

#[test]
fn given_only_public_items_then_a_start_line_is_written_and_read_back() {
    let expected = StartExpected::default()
        .with_window(NonZeroU32::MIN)
        .with_from_time();
    let seq = Seq::try_from(12).expect("a sequence");
    for after in every_start(seq) {
        let line = StartLine::new(after, every_field(seq));
        let text = serde_json::to_vec(&line).expect("written");
        let back = StartLine::decode(&text, expected).expect("read");
        assert_eq!(back.after, line.after);
        assert_eq!(back.data.window, line.data.window);
        assert_eq!(back.data.from_time, line.data.from_time);
        assert_eq!(back.after.after(), after.after());
    }
    let frame = serde_json::to_string(&every_field(seq)).expect("written");
    let back = StartData::decode_frame(Some(&frame), expected).expect("read");
    assert_eq!(back, every_field(seq));
    assert_eq!(StartAt::from(None), StartAt::Beginning);
}

#[test]
fn given_only_public_items_then_a_malformed_start_is_an_error_of_kind_other() {
    let refused: StartDecodeError =
        StartLine::decode(b"[]", StartExpected::default()).expect_err("refused");
    assert_eq!(
        refused.to_string(),
        "a first line that is not the start line"
    );
    assert_eq!(refused.kind(), StoreErrorKind::Other);
    let error = Error::from(refused.clone());
    assert!(matches!(&error, Error::MalformedStart(held) if *held == refused));
    assert_eq!(error.kind(), StoreErrorKind::Other);
}
