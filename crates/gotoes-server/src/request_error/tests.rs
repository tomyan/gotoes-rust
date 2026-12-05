//! The refusals of a stream request: Go's `requestError` for an invalid
//! `Last-Event-ID` (`sse/query_options.go`), and Go's store's texts for a
//! historical read on a live query (`internal/store/query_options.go`).

use std::error::Error;

use gotoes::{ParseSeqError, Seq, StoreError, StoreErrorKind};

use super::StreamRequestError;

/// Why `text` is not a sequence.
fn reason(text: &str) -> ParseSeqError {
    text.parse::<Seq>()
        .expect_err("the test's text is not a sequence")
}

#[test]
fn given_each_refusal_then_its_status_text_and_source_are_as_go_answers() {
    let invalid = StreamRequestError::InvalidLastEventId(reason("abc"));
    let cases = [
        (&invalid, 400, "invalid Last-Event-ID", true),
        (
            &StreamRequestError::LastEventIdNotText,
            400,
            "invalid Last-Event-ID",
            false,
        ),
        (
            &StreamRequestError::FromPrimaryOnLiveQuery,
            500,
            "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
            false,
        ),
        (
            &StreamRequestError::AtLeastSequenceOnLiveQuery,
            500,
            "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
            false,
        ),
    ];
    for (refusal, status, text, has_source) in cases {
        assert_eq!(refusal.status().as_u16(), status, "{refusal:?}");
        assert_eq!(refusal.to_string(), text, "{refusal:?}");
        assert_eq!(refusal.source().is_some(), has_source, "{refusal:?}");
        assert_eq!(refusal.kind(), StoreErrorKind::Other, "{refusal:?}");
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
