//! A parameter of a request's query string, read as Go's `url.ParseQuery`
//! reads one: the stream's `query` (`PROTOCOL.md` section 7) and the
//! wait's `timeout_ms` (section 9).

use gotoes_protocol::{ErrorBody, ErrorKind};

/// The bytes of the parameter `name` of `query_string`, or `None` when it
/// has none.
///
/// The string is split at `&` into parameters, each split at its first `=`
/// into a name and a value, and every name and value unescaped: `+` is a
/// space and `%` with two hexadecimal digits is that byte. An empty
/// parameter is skipped. Parameters other than `name` are read and then
/// ignored.
///
/// # Errors
///
/// `invalid_request` when any parameter holds `;` or an escape that is not
/// `%` and two hexadecimal digits, as Go's `ParseQuery` refuses them, and
/// when `name` is given more than once.
pub(super) fn parameter(
    query_string: Option<&str>,
    name: &str,
) -> Result<Option<Vec<u8>>, ErrorBody> {
    let mut found = None;
    for parameter in query_string.unwrap_or_default().split('&') {
        if parameter.contains(';') {
            return Err(refused(
                "the query string holds `;`, which does not separate parameters",
            ));
        }
        if parameter.is_empty() {
            continue;
        }
        let (given, value) = parameter.split_once('=').unwrap_or((parameter, ""));
        let (given, value) = (unescape(given)?, unescape(value)?);
        if given != name.as_bytes() {
            continue;
        }
        if found.replace(value).is_some() {
            return Err(refused(format!(
                "the request has more than one `{name}` parameter"
            )));
        }
    }
    Ok(found)
}

/// `text` with `+` read as a space and each `%XX` as its byte.
fn unescape(text: &str) -> Result<Vec<u8>, ErrorBody> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => {
                let (digits, after) = rest
                    .split_at_checked(2)
                    .and_then(|(digits, after)| Some((hex_byte(digits)?, after)))
                    .ok_or_else(|| {
                        refused(format!(
                            "the query string holds a malformed escape in {text:?}"
                        ))
                    })?;
                rest = after;
                digits
            }
            other => other,
        });
    }
    Ok(bytes)
}

/// The byte two hexadecimal digits write, or `None` when `digits` are not
/// two hexadecimal digits (`u8::from_str_radix` alone would take a sign).
fn hex_byte(digits: &[u8]) -> Option<u8> {
    if !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
}

pub(super) fn refused(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorKind::InvalidRequest, message)
}
