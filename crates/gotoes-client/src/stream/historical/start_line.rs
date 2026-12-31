//! The start line of a historical query's response (`PROTOCOL.md` section
//! 6): where the query starts, and the window of a `latest_n` query
//! (`MAPPING.md`, slice Q2).

use gotoes::Seq;
use gotoes_protocol::MAX_SEQUENCE;
use serde_json::value::RawValue;

use super::line::malformed;
use crate::Error;
use crate::stream::Started;
use crate::stream::resend::Asked;
use crate::stream::window::{Fields, field, integer, object, read_from_time, read_window};

/// The start that the line `line` gives a response to a request that
/// asked `asked`: `{"start":{"after":A}}`, with `"window":W` when the
/// request has `latest_n`, and `"from_time":T` when it starts at a time.
/// `after` must be null or an integer from 0 to 2^53 − 1, and is `None`
/// for null and for 0. A window is read only when the request has
/// `latest_n`, and `from_time` only when it starts at a time; each must
/// then be present, and is otherwise left out, unchecked. Any other line,
/// and a start line not of that form, is a malformed response.
pub(super) fn read_start(line: &[u8], asked: Asked) -> Result<Started, Error> {
    let start = serde_json::from_slice::<Box<RawValue>>(line)
        .ok()
        .as_deref()
        .and_then(object)
        .and_then(|fields| fields.get("start").cloned())
        .ok_or_else(|| malformed("a first line that is not the start line", line))?;
    let fields = object(&start)
        .ok_or_else(|| malformed("a start line whose start is not an object", line))?;
    let after = read_after(&fields, line)?;
    let window = match asked.latest_n {
        Some(latest_n) => {
            let window = field(&fields, "window").ok_or_else(|| {
                malformed("the start line of a latest_n query without a window", line)
            })?;
            Some(
                read_window(window, latest_n, asked.limit)
                    .map_err(|problem| malformed(problem, line))?,
            )
        }
        None => None,
    };
    let time = read_from_time(Some(&fields), asked).map_err(|problem| malformed(problem, line))?;
    Ok(Started {
        after: after.and_then(|after| Seq::try_from(after).ok()),
        window,
        time,
        at_sequence: after.is_some(),
    })
}

/// The `after` of a start line's `fields`: `None` for null, or an integer
/// from 0 to 2^53 − 1; or the malformed response of `line`.
fn read_after(fields: &Fields, line: &[u8]) -> Result<Option<i64>, Error> {
    match fields.get("after").map(|after| (after.get(), after)) {
        Some(("null", _)) => Ok(None),
        Some((_, after)) => integer(after)
            .and_then(|after| i64::try_from(after).ok())
            .filter(|after| *after <= MAX_SEQUENCE)
            .map(Some)
            .ok_or_else(|| {
                let problem = format!(
                    "a start line whose after is not null or an integer from 0 to {MAX_SEQUENCE}"
                );
                malformed(problem, line)
            }),
        None => Err(malformed("a start line without after", line)),
    }
}
