//! Helpers the tests of this crate share.

use std::fmt::Debug;

use gotoes::Seq;
use serde::de::DeserializeOwned;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// The sequence `value`, which the test knows is 1 or more.
pub(crate) fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// The sentence `T`'s decoder refuses `json` with, without the line and
/// column `serde_json` adds. Panics when `json` decodes.
pub(crate) fn refusal<T: DeserializeOwned + Debug>(json: &str) -> String {
    let error = serde_json::from_str::<T>(json).expect_err(json).to_string();
    match error.rfind(" at line ") {
        Some(end) => error[..end].to_owned(),
        None => error,
    }
}

/// The time `text` names, parsed by the `time` crate and not by this one.
pub(crate) fn time(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).expect("the test's time is RFC 3339")
}

/// `base` with the member `name` set to the JSON `value`, or removed when
/// `value` is `None`. `base` must be a JSON object.
pub(crate) fn with(base: &str, name: &str, value: Option<&str>) -> String {
    let mut object: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(base).expect("the base is a JSON object");
    match value {
        Some(value) => object.insert(
            name.to_owned(),
            serde_json::from_str(value).expect("the value is JSON"),
        ),
        None => object.remove(name),
    };
    serde_json::Value::Object(object).to_string()
}

/// The status `status`. Panics when it is not from 100 to 999.
pub(crate) fn code(status: u16) -> http::StatusCode {
    http::StatusCode::from_u16(status).expect("the test's status is from 100 to 999")
}
