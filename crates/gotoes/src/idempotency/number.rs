//! JSON numbers, compared as Go's `math/big` compares them: exactly.

/// The largest power of ten, either way, that Go's `big.Rat.SetString`
/// takes for a mantissa that is not zero.
const LARGEST_POWER_OF_TEN: u64 = 1_000_000;

/// A JSON number in the form it is compared in. The derived equality is
/// Go's `equalJSONNumber`.
#[derive(PartialEq, Eq)]
pub(super) enum Number {
    /// A number Go's `big.Rat.SetString` parses: `digits` times ten to the
    /// `exponent`, negated when `negative`. `digits` neither begins nor ends
    /// with a zero, so each number has one form; zero has no digits, is not
    /// negative and has the exponent zero.
    Exact {
        negative: bool,
        digits: Vec<u8>,
        exponent: i64,
    },
    /// A number `SetString` refuses, which Go compares as text: equal only
    /// to a number written the same way.
    Verbatim(Vec<u8>),
}

/// The parts of a number's text.
struct Parts<'a> {
    negative: bool,
    whole: &'a [u8],
    fraction: &'a [u8],
    /// The exponent with its sign, empty when there is none.
    exponent: &'a [u8],
}

/// Reads the JSON number that `text` begins with, and returns it with what
/// follows it. `None` when `text` does not begin with a number.
pub(super) fn number(text: &[u8]) -> Option<(Number, &[u8])> {
    let (negative, rest) = strip(text, b"-");
    let (whole, rest) = whole_digits(rest)?;
    let (fraction, rest) = match strip(rest, b".") {
        (true, after) => some_digits(after)?,
        (false, _) => (&rest[..0], rest),
    };
    let (exponent, rest) = match rest.first() {
        Some(b'e' | b'E') => signed_digits(&rest[1..])?,
        _ => (&rest[..0], rest),
    };
    let length = text.len() - rest.len();
    let parts = Parts {
        negative,
        whole,
        fraction,
        exponent,
    };
    let number = exact(&parts).unwrap_or_else(|| Number::Verbatim(text[..length].to_vec()));
    Some((number, rest))
}

/// Whether `text` begins with `prefix`, and `text` without it.
fn strip<'a>(text: &'a [u8], prefix: &[u8]) -> (bool, &'a [u8]) {
    text.strip_prefix(prefix)
        .map_or((false, text), |rest| (true, rest))
}

/// The digits before the point: a lone zero, or digits that do not begin
/// with zero.
fn whole_digits(text: &[u8]) -> Option<(&[u8], &[u8])> {
    if text.first() == Some(&b'0') {
        Some(text.split_at(1))
    } else {
        some_digits(text)
    }
}

/// The digits `text` begins with, of which there must be one, and the rest.
fn some_digits(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let count = text.iter().take_while(|byte| byte.is_ascii_digit()).count();
    (count > 0).then(|| text.split_at(count))
}

/// An optional sign and the digits after it, together, and the rest.
fn signed_digits(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let sign = usize::from(matches!(text.first(), Some(b'+' | b'-')));
    let (digits, _) = some_digits(&text[sign..])?;
    Some(text.split_at(sign + digits.len()))
}

/// The exact form of a number, or `None` for one that Go's
/// `big.Rat.SetString` refuses. In `SetString`'s order: an exponent that
/// does not fit an `int64` is refused; then a zero mantissa is zero
/// whatever the exponent; then the power of ten, which is the exponent less
/// the count of digits after the point, is refused beyond a million.
fn exact(parts: &Parts<'_>) -> Option<Number> {
    let exponent = exponent_value(parts.exponent)?;
    let mantissa = [parts.whole, parts.fraction].concat();
    let significant = mantissa.iter().skip_while(|digit| **digit == b'0');
    let mut digits: Vec<u8> = significant.copied().collect();
    if digits.is_empty() {
        return Some(Number::Exact {
            negative: false,
            digits,
            exponent: 0,
        });
    }
    let power = exponent.checked_sub(i64::try_from(parts.fraction.len()).ok()?)?;
    if power.unsigned_abs() > LARGEST_POWER_OF_TEN {
        return None;
    }
    let zeros = digits.iter().rev().take_while(|digit| **digit == b'0');
    let trailing = zeros.count();
    digits.truncate(digits.len() - trailing);
    Some(Number::Exact {
        negative: parts.negative,
        digits,
        exponent: power.checked_add(i64::try_from(trailing).ok()?)?,
    })
}

/// The value of an exponent's text, zero when there is none. `None` when
/// it does not fit 64 bits, which is when Go's `strconv.ParseInt` fails.
fn exponent_value(text: &[u8]) -> Option<i64> {
    if text.is_empty() {
        return Some(0);
    }
    std::str::from_utf8(text).ok()?.parse().ok()
}
