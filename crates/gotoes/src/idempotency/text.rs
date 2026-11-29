//! JSON strings, decoded as Go's `encoding/json` decodes them.

/// Decodes the JSON string that `input` begins with, and returns it with
/// what follows its closing quote. `None` when `input` does not begin with
/// a string, when the string does not end, or when it holds a control
/// character or an escape JSON does not have.
///
/// As Go does, each byte that is not part of a UTF-8 sequence becomes
/// U+FFFD, and so does a `\u` escape of a surrogate that is not half of a
/// pair. Two strings that differ only in such places are therefore equal.
pub(super) fn string(input: &[u8]) -> Option<(String, &[u8])> {
    let mut rest = input.strip_prefix(b"\"")?;
    let mut text = String::new();
    loop {
        let end = rest
            .iter()
            .position(|byte| matches!(byte, b'"' | b'\\' | 0..=0x1f))?;
        let (plain, tail) = rest.split_at(end);
        push_replacing(&mut text, plain);
        let (stop, after) = tail.split_first()?;
        rest = match stop {
            b'"' => return Some((text, after)),
            b'\\' => escape(after, &mut text)?,
            _ => return None,
        };
    }
}

/// Appends `bytes` to `text`. Go's decoder writes U+FFFD for a byte that
/// does not begin a UTF-8 sequence and then reads on from the next byte, so
/// every byte of an incomplete sequence becomes its own U+FFFD.
fn push_replacing(text: &mut String, bytes: &[u8]) {
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|_| char::REPLACEMENT_CHARACTER));
    }
}

/// Decodes the escape whose backslash comes just before `rest`, and
/// returns what follows the escape.
fn escape<'a>(rest: &'a [u8], text: &mut String) -> Option<&'a [u8]> {
    let (kind, after) = rest.split_first()?;
    let decoded = match kind {
        b'"' => '"',
        b'\\' => '\\',
        b'/' => '/',
        b'b' => '\u{8}',
        b'f' => '\u{c}',
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'u' => return unicode_escape(after, text),
        _ => return None,
    };
    text.push(decoded);
    Some(after)
}

/// Decodes a `\u` escape whose four digits begin `rest`. A high surrogate
/// followed at once by the escape of a low one is the character the pair
/// encodes. Any other surrogate is U+FFFD, and the escape after it, if
/// there is one, is decoded on its own.
fn unicode_escape<'a>(rest: &'a [u8], text: &mut String) -> Option<&'a [u8]> {
    let (first, after) = code_unit(rest)?;
    let second = after.strip_prefix(b"\\u").and_then(code_unit);
    if let Some((second, after_pair)) = second
        && let Some(character) = surrogate_pair(first, second)
    {
        text.push(character);
        return Some(after_pair);
    }
    text.push(char::from_u32(first.into()).unwrap_or(char::REPLACEMENT_CHARACTER));
    Some(after)
}

/// The character two UTF-16 code units encode together, when they are a
/// high surrogate and then a low one.
fn surrogate_pair(first: u16, second: u16) -> Option<char> {
    let mut decoded = char::decode_utf16([first, second]);
    match (decoded.next(), decoded.next()) {
        (Some(Ok(character)), None) => Some(character),
        _ => None,
    }
}

/// The value of the four hexadecimal digits that begin `rest`, and what
/// follows them.
fn code_unit(rest: &[u8]) -> Option<(u16, &[u8])> {
    let (digits, after) = rest.split_first_chunk::<4>()?;
    let mut unit = 0;
    for digit in digits {
        unit = unit * 16 + u16::try_from(char::from(*digit).to_digit(16)?).ok()?;
    }
    Some((unit, after))
}
