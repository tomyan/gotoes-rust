//! The `query` parameter of a stream request, read from the URL's query
//! string as Go's `url.ParseQuery` reads one.

use gotoes_protocol::{ErrorBody, ErrorKind};

/// The name of the parameter that holds the query (`PROTOCOL.md` section
/// 7).
const QUERY: &[u8] = b"query";

/// The bytes of the one `query` parameter of `query_string`.
///
/// The string is split at `&` into parameters, each split at its first `=`
/// into a name and a value, and every name and value unescaped: `+` is a
/// space and `%` with two hexadecimal digits is that byte. An empty
/// parameter is skipped. Parameters other than `query` are read and then
/// ignored.
///
/// # Errors
///
/// `invalid_request` when any parameter holds `;` or an escape that is not
/// `%` and two hexadecimal digits, as Go's `ParseQuery` refuses them, and
/// when there is no `query` parameter or more than one.
pub(super) fn query_parameter(query_string: Option<&str>) -> Result<Vec<u8>, ErrorBody> {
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
        let (name, value) = parameter.split_once('=').unwrap_or((parameter, ""));
        let (name, value) = (unescape(name)?, unescape(value)?);
        if name != QUERY {
            continue;
        }
        if found.replace(value).is_some() {
            return Err(refused("the request has more than one `query` parameter"));
        }
    }
    found.ok_or_else(|| refused("the request has no `query` parameter"))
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

fn refused(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorKind::InvalidRequest, message)
}
