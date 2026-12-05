//! JSON text as Go's `encoding/json` writes it, for the rollup ID, whose
//! digest is of those bytes.

/// `json`, compact JSON as `serde_json` writes it, with the characters Go's
/// `json.Marshal` escapes and `serde_json` does not written as Go writes
/// them: `<`, `>` and `&` (Go's `HTMLEscape`), U+2028 and U+2029. They can
/// only appear inside strings, so each is replaced wherever it is. For
/// every other character the two encoders agree: both write `"` and `\` with
/// a backslash, `\b`, `\f`, `\n`, `\r` and `\t` as those escapes (Go since
/// 1.22), the other control characters as `\u00` and two lower-case hex
/// digits, and everything else as it is.
pub(crate) fn go_escaped(json: &str) -> String {
    let mut escaped = String::with_capacity(json.len());
    for character in json.chars() {
        match character {
            '<' => escaped.push_str("\\u003c"),
            '>' => escaped.push_str("\\u003e"),
            '&' => escaped.push_str("\\u0026"),
            '\u{2028}' => escaped.push_str("\\u2028"),
            '\u{2029}' => escaped.push_str("\\u2029"),
            other => escaped.push(other),
        }
    }
    escaped
}
