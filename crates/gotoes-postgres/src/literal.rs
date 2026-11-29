//! SQL string literals, quoted as `lib/pq`'s `QuoteLiteral` quotes them.
//!
//! The no-wait gap fill is sent as one simple-query message, which takes no
//! bind parameters, so every value in it is a literal quoted here.

#[cfg(test)]
mod tests;

/// Quotes `text` as an SQL string literal: each `'` is doubled. When `text`
/// holds a backslash, each backslash is doubled too and the literal is
/// written in PostgreSQL's escape form, ` E'...'`, with the space before
/// the `E` that `lib/pq` writes.
pub(crate) fn quote_literal(text: &str) -> String {
    let quoted = text.replace('\'', "''");
    if quoted.contains('\\') {
        format!(" E'{}'", quoted.replace('\\', "\\\\"))
    } else {
        format!("'{quoted}'")
    }
}
