//! The `query` parameter of the live stream route (`PROTOCOL.md`,
//! section 7): the JSON object of section 6, URL-encoded.

use crate::QueryDecodeError;

#[cfg(test)]
mod tests;

/// The digits of a percent escape, upper case as RFC 3986 recommends.
const HEX_DIGITS: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F',
];

/// URL-encodes the JSON text of a query, for the `query` parameter of the
/// stream route. Every byte other than an ASCII letter, a digit, `-`, `.`,
/// `_` or `~` is written as `%` and two upper-case hexadecimal digits, so
/// the value can be placed after `query=` as it is.
#[must_use]
pub fn encode_query_parameter(json: &str) -> String {
    let mut encoded = String::with_capacity(json.len());
    for byte in json.bytes() {
        if is_unreserved(byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(HEX_DIGITS[usize::from(byte >> 4)]);
            encoded.push(HEX_DIGITS[usize::from(byte & 0x0F)]);
        }
    }
    encoded
}

/// The characters RFC 3986 lets every part of a URL hold unescaped.
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

/// Decodes the value of the `query` parameter to the JSON text it holds.
/// `%` and two hexadecimal digits, of either case, are one byte; `+` is a
/// space, as in a form-encoded query string; every other character is
/// itself.
///
/// # Errors
///
/// Returns [`QueryDecodeError::InvalidRequest`] when a `%` is not followed
/// by two hexadecimal digits, or when the decoded bytes are not UTF-8.
pub fn decode_query_parameter(value: &str) -> Result<String, QueryDecodeError> {
    let mut decoded = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let [first, tail @ ..] = rest {
        rest = tail;
        match first {
            b'%' => {
                let (byte, after) = escaped_byte(tail).ok_or_else(|| {
                    invalid("the query parameter has a % not followed by two hexadecimal digits")
                })?;
                decoded.push(byte);
                rest = after;
            }
            b'+' => decoded.push(b' '),
            other => decoded.push(*other),
        }
    }
    String::from_utf8(decoded).map_err(|_| invalid("the query parameter does not decode to UTF-8"))
}

/// The byte two hexadecimal digits at the start of `text` stand for, and
/// what follows them.
fn escaped_byte(text: &[u8]) -> Option<(u8, &[u8])> {
    let [high, low, after @ ..] = text else {
        return None;
    };
    Some((hex_value(*high)? * 16 + hex_value(*low)?, after))
}

/// The value of one hexadecimal digit.
fn hex_value(digit: u8) -> Option<u8> {
    let value = char::from(digit).to_digit(16)?;
    u8::try_from(value).ok()
}

fn invalid(message: &str) -> QueryDecodeError {
    QueryDecodeError::InvalidRequest(message.to_owned())
}
