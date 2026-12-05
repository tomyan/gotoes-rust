//! The crate's error enum (founder decision 4), shaped as
//! `gotoes_authorise::Error`. Go has no such type.

use std::error::Error as _;

use gotoes::{Seq, StoreError, StoreErrorKind};

use super::Error;
use crate::{StreamRequestError, ZeroDurationError};

#[test]
fn given_each_variant_then_its_text_says_what_failed_and_its_source_says_why() {
    let reason = "x".parse::<Seq>().expect_err("not a sequence");
    let cases = [
        (
            Error::from(StreamRequestError::InvalidLastEventId(reason)),
            "stream request refused",
            "invalid Last-Event-ID",
        ),
        (
            Error::from(StreamRequestError::FromPrimaryOnLiveQuery),
            "stream request refused",
            "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
        ),
        (
            Error::from(ZeroDurationError),
            "duration refused",
            "duration must be greater than zero",
        ),
    ];
    for (error, text, source) in cases {
        assert_eq!(error.to_string(), text);
        assert_eq!(
            error.source().map(ToString::to_string).as_deref(),
            Some(source)
        );
        assert_eq!(error.kind(), StoreErrorKind::Other);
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
