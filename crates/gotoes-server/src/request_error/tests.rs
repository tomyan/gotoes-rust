//! The refusals of a `Last-Event-ID`: Go's `requestError` for an invalid
//! header (`sse/query_options.go`).

use std::error::Error;

use gotoes::{ParseSeqError, Seq};

use super::StreamRequestError;

/// Why `text` is not a sequence.
fn reason(text: &str) -> ParseSeqError {
    text.parse::<Seq>()
        .expect_err("the test's text is not a sequence")
}

#[test]
fn given_each_refusal_then_its_text_and_source_are_as_go_answers() {
    let invalid = StreamRequestError::InvalidLastEventId(reason("abc"));
    let cases = [
        (&invalid, true),
        (&StreamRequestError::LastEventIdNotText, false),
    ];
    for (refusal, has_source) in cases {
        assert_eq!(refusal.to_string(), "invalid Last-Event-ID", "{refusal:?}");
        assert_eq!(refusal.source().is_some(), has_source, "{refusal:?}");
    }
}

#[test]
fn given_an_invalid_last_event_id_then_its_source_is_the_reason_it_carries() {
    for text in ["abc", "-1", "9223372036854775808"] {
        let refusal = StreamRequestError::InvalidLastEventId(reason(text));
        let source = refusal.source().map(ToString::to_string);
        assert_eq!(source, Some(reason(text).to_string()), "{text}");
    }
    assert_ne!(
        StreamRequestError::InvalidLastEventId(reason("-1")),
        StreamRequestError::InvalidLastEventId(reason("abc"))
    );
}

#[test]
fn given_a_width_then_the_text_is_written_as_it_is() {
    let refusal = StreamRequestError::InvalidLastEventId(reason("abc"));
    assert_eq!(format!("{refusal:>30}"), "invalid Last-Event-ID");
}
