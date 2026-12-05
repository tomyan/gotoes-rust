//! Tests for the crate's error (founder decision 4).

use gotoes::{StoreError, StoreErrorKind};
use http::StatusCode;

use crate::{BatchSeqRefError, Error, ErrorBody, SeqRefProblem};

fn decode_error() -> crate::ErrorDecodeError {
    ErrorBody::decode(StatusCode::BAD_GATEWAY, b"bad gateway").expect_err("it is refused")
}

#[test]
fn given_a_body_that_is_not_an_error_body_then_the_error_holds_it_with_its_text_and_kind() {
    let refused = decode_error();
    let error = Error::from(refused.clone());
    assert_eq!(error, Error::MalformedErrorBody(refused.clone()));
    assert_eq!(error.to_string(), refused.to_string());
    assert!(error.to_string().starts_with("not an error body: "));
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert_eq!(refused.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&error).is_none());
    assert!(!error.is_idempotency_conflict());
}

#[test]
fn given_a_refused_reference_then_the_error_holds_it_with_its_text_and_kind() {
    let refused = BatchSeqRefError {
        position: 3,
        problem: SeqRefProblem::NotEarlier { batch_index: 7 },
    };
    let error = Error::from(refused);
    assert_eq!(error, Error::SeqRef(refused));
    assert_eq!(
        error.to_string(),
        "event 3: batch_index 7 does not name an earlier event"
    );
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    assert_eq!(refused.kind(), StoreErrorKind::InvalidSeqRef);
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(format!("{:?}", error.clone()), format!("{error:?}"));
}
