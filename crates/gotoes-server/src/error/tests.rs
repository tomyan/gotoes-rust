//! The crate's error enum (founder decision 4): its text, source and kind
//! are those of the error it holds (founder decision 43). Go has no such
//! type.

use std::error::Error as _;

use gotoes::{Seq, StoreError, StoreErrorKind};

use super::Error;
use crate::{StreamRequestError, ZeroDurationError};

fn held_errors() -> Vec<Error> {
    let reason = "x".parse::<Seq>().expect_err("not a sequence");
    vec![
        Error::from(StreamRequestError::InvalidLastEventId(reason)),
        Error::from(StreamRequestError::LastEventIdNotText),
        Error::from(StreamRequestError::FromPrimaryOnLiveQuery),
        Error::from(StreamRequestError::AtLeastSequenceOnLiveQuery),
        Error::from(ZeroDurationError),
    ]
}

#[test]
fn given_each_variant_then_its_text_and_source_are_the_held_error_s() {
    let reason = "x".parse::<Seq>().expect_err("not a sequence");
    let cases = [
        (
            Error::from(StreamRequestError::InvalidLastEventId(reason.clone())),
            "invalid Last-Event-ID",
            Some(reason.to_string()),
        ),
        (
            Error::from(StreamRequestError::LastEventIdNotText),
            "invalid Last-Event-ID",
            None,
        ),
        (
            Error::from(StreamRequestError::FromPrimaryOnLiveQuery),
            "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
            None,
        ),
        (
            Error::from(ZeroDurationError),
            "duration must be greater than zero",
            None,
        ),
    ];
    for (error, text, source) in cases {
        assert_eq!(error.to_string(), text);
        assert_eq!(error.source().map(ToString::to_string), source, "{error:?}");
        assert_eq!(error.kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_a_held_error_with_a_source_then_the_source_is_the_held_error_s_own() {
    let reason = "-3".parse::<Seq>().expect_err("below one");
    let error = Error::from(StreamRequestError::InvalidLastEventId(reason.clone()));
    let source = error.source().expect("the parser's reason");
    assert_eq!(
        source.downcast_ref::<gotoes::ParseSeqError>(),
        Some(&reason)
    );
}

// The formatter is passed on to the held error.
#[test]
fn given_a_width_then_the_error_is_written_as_the_held_error_is() {
    for error in held_errors() {
        let held = match &error {
            Error::StreamRequest(held) => format!("{held:>200.3}"),
            Error::ZeroDuration(held) => format!("{held:>200.3}"),
        };
        assert_eq!(format!("{error:>200.3}"), held, "{error:?}");
        assert_eq!(error.to_string(), held, "{error:?}");
    }
}

#[test]
fn given_a_refusal_then_from_keeps_it_in_its_own_variant() {
    let refusal = StreamRequestError::AtLeastSequenceOnLiveQuery;
    assert!(matches!(
        Error::from(refusal.clone()),
        Error::StreamRequest(held) if held == refusal
    ));
    assert!(matches!(
        Error::from(ZeroDurationError),
        Error::ZeroDuration(ZeroDurationError)
    ));
}
