//! The crate's error enum (founder decision 4): its text, source and kind
//! are those of the error it holds (founder decision 43). Go has no such
//! type.

use std::error::Error as _;

use gotoes::{StoreError, StoreErrorKind};

use super::Error;
use crate::ZeroDurationError;

#[test]
fn given_each_variant_then_its_text_and_source_are_the_held_error_s() {
    let error = Error::from(ZeroDurationError);
    assert_eq!(error.to_string(), "duration must be greater than zero");
    assert!(error.source().is_none(), "{error:?}");
    assert_eq!(error.kind(), StoreErrorKind::Other);
}

// The formatter is passed on to the held error.
#[test]
fn given_a_width_then_the_error_is_written_as_the_held_error_is() {
    let error = Error::from(ZeroDurationError);
    let Error::ZeroDuration(held) = &error;
    let held = format!("{held:>200.3}");
    assert_eq!(format!("{error:>200.3}"), held, "{error:?}");
    assert_eq!(error.to_string(), held, "{error:?}");
}

#[test]
fn given_a_refusal_then_from_keeps_it_in_its_own_variant() {
    assert!(matches!(
        Error::from(ZeroDurationError),
        Error::ZeroDuration(ZeroDurationError)
    ));
}
