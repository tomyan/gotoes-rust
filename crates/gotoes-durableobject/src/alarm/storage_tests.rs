//! The store's error for a refused alarm call, which runs natively: the
//! calls themselves run only on Workers. Not in Go, whose stores have no
//! alarm.

use super::failed;
use crate::Error;

#[test]
fn given_a_refused_call_then_its_error_is_storage_with_the_exceptions_text() {
    let refused = worker::Error::RustError("setAlarm() cannot be called now".to_owned());

    assert_eq!(
        failed(&refused),
        Error::Storage {
            detail: "setAlarm() cannot be called now".to_owned(),
        }
    );
}
