//! The alarm's storage calls on the object's storage. The calls and the
//! conversion of a time to a JavaScript `Date` run only on Workers: no
//! native test reaches them (`TIDY.md`, "2026-12-31, slice DO2"). The
//! error for a refused call runs natively, and is tested.

use worker::ScheduledTime;
use worker::js_sys::Date;
use worker::send::SendFuture;
use worker::wasm_bindgen::JsValue;

use super::AlarmStorage;
use crate::Error;
use crate::binding::ObjectStorage;

impl AlarmStorage for ObjectStorage {
    async fn get(&self) -> Result<Option<i64>, Error> {
        SendFuture::new(self.get_alarm())
            .await
            .map_err(|error| failed(&error))
    }

    async fn set(&self, at: i64) -> Result<(), Error> {
        SendFuture::new(self.set_alarm(scheduled(at)))
            .await
            .map_err(|error| failed(&error))
    }
}

/// The alarm time `millis` as `set_alarm` takes it: a JavaScript `Date`.
/// Every time the store sets is within [`super::EARLIEST`] and
/// [`super::LATEST`] ([`super::settable`]), whose milliseconds a
/// JavaScript number holds exactly.
fn scheduled(millis: i64) -> ScheduledTime {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the alarm times are within 1 to 2^53 milliseconds, held exactly"
    )]
    let millis = millis as f64;
    ScheduledTime::new(Date::new(&JsValue::from_f64(millis)))
}

/// A refused storage call as the store's error.
fn failed(error: &worker::Error) -> Error {
    Error::Storage {
        detail: error.to_string(),
    }
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
