Commit: 7a98ba20890e7d6431a915b61a7e5f11a955841c
Verdict: fail

# Test adversary, slice A7 (store health types, reserved-key rule)

Base 026bc3dc8288f02ad45aa77e5716a7cda66da42c. Each attempt was applied in a
scratch work tree at the commit above and judged by
`timeout 200 cargo nextest run -p gotoes --no-fail-fast` and
`scripts/structure-check` (which compares `scripts/public-surface` with
`public-surface.txt`). An attempt is caught when either refuses it. The
unchanged commit passes both (196 tests).

21 attempts: 13 caught, 1 not wrong, 1 under the bound exception, 6 passed.
Of those that passed, one is class (a) and two are class (b), so the
verdict is `fail`. The earlier round's class (b) (B1, `escape_default`) and
its two public-surface gaps (C1, C2) are now caught.

## Passed: class (a)

### A1. `Display` of a name written by hand, a width with no alignment right-aligned

    -        formatter.pad(self.as_str())
    +        write_name(formatter, self.as_str())
    (both impls), and
    +fn write_name(formatter: &mut fmt::Formatter<'_>, name: &str) -> fmt::Result {
    +    let name = match formatter.precision() {
    +        Some(precision) => name.get(..precision).unwrap_or(name),
    +        None => name,
    +    };
    +    let Some(width) = formatter.width() else {
    +        return formatter.write_str(name);
    +    };
    +    let padding = width.saturating_sub(name.chars().count());
    +    let (before, after) = match formatter.align() {
    +        Some(fmt::Alignment::Left) => (0, padding),
    +        Some(fmt::Alignment::Center) => (padding / 2, padding - padding / 2),
    +        _ => (padding, 0),
    +    };
    +    let fill = formatter.fill();
    +    for _ in 0..before { write!(formatter, "{fill}")?; }
    +    formatter.write_str(name)?;
    +    for _ in 0..after { write!(formatter, "{fill}")?; }
    +    Ok(())
    +}

Not caught. Every width the tests use either names an alignment (`>`, `<`,
`^`) or is narrower than the name (`{name:1}`). `format!("{:12}",
HealthState::Ok)` gives `"          ok"` here and `"ok          "` for a
string, as Go's `%12s` does too. The `_` arm that also takes `None` is an
unintended slip, and a width with no alignment is what an application
writes to lay out a table of states. Class (a).

Test needed: in `assert_same_formatting`, a width wider than the name with
no alignment, `format!("{name:40}|") == format!("{text:40}|")`, and in
`given_a_width_fill_alignment_or_precision_...`, for example
`format!("[{:12}]", HealthState::Ok) == "[ok          ]"`. (A width with a
precision together, `{name:>10.3}`, is also untested; add it with the
same.)

## Passed: class (b)

### B1. The unknown-name errors quote by hand: `\`, `"` and `\n` only

    -        write!(formatter, "unknown health state {:?}", self.name)
    +        write!(formatter, "unknown health state \"{}\"", self.name.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
    -        write!(formatter, "unknown health condition {:?}", self.name)
    +        write!(formatter, "unknown health condition \"{}\"", self.name.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))

Not caught. The `Display` text is compared for six names only (`unwell`,
`on_fire`, `Degraded`, the empty string, `a"b\n`, `d'été`), none of which
holds a tab, CR, NUL or other control character. For `failed\r`, a name
read from a CRLF file, this writes a raw CR into the message where
`Debug` writes `\r`; MAPPING.md says the string is quoted "as Rust's
`Debug` quotes it". The parse result itself is right, only the error text
differs, and only for refused names holding control characters. Class (b).

### B2. The unknown-name errors quote by hand: six escapes, the rest raw

    +fn quote(name: &str) -> String {
    +    name.chars()
    +        .map(|character| match character {
    +            '\\' | '"' | '\n' | '\r' | '\t' | '\0' => character.escape_default().to_string(),
    +            other => other.to_string(),
    +        })
    +        .collect()
    +}
    (both `Display` impls write `"\"{}\""` with `quote(&self.name)`)

Not caught. It differs from `Debug` for NUL (`\u{0}` against `\0`), ESC,
DEL and the other control characters, and for characters `Debug` escapes
outside ASCII. Class (b), for the same reason as B1.

Test needed for B1 and B2: in the two generated-string parse tests, where
the result is `Err(error)`, also assert
`error.to_string() == format!("unknown health state {text:?}")` (and the
condition's form); and add to the generator's alphabet, or to the example
tests, a few control characters `Debug` escapes in different ways
(`\u{1b}`, `\u{7f}`, `\0`, `\r`, `\t`). That refuses every hand-written
quoting that departs from `Debug` on those characters.

## Passed: class (c)

### C1. A third reserved aggregate type

    -const RESERVED_AGGREGATE_TYPES: [&str; 2] = ["system", "watermark"];
    +const RESERVED_AGGREGATE_TYPES: [&str; 3] = ["system", "watermark", "checkpoint"];

Not caught: `checkpoint` is neither one of Go's 32 values nor within a few
edits of `system` or `watermark`, so neither the table nor the generated
keys reach it. It singles out one invented value. A test that would refuse
the likely inventions: accept, under namespace `system`, a list of words
near the domain (`checkpoint`, `checkpoints`, `gap`, `gap_marker`,
`marker`, `snapshot`, `seq`, `sequence`); no finite test refuses every
extra value.

### C2. `healthy` accepted for `ok`

    -        let known = Self::ALL.into_iter().find(|state| state.as_str() == name);
    +        let known = Self::ALL.into_iter().find(|state| state.as_str() == (if name == "healthy" { "ok" } else { name }));

Not caught: an alias for one input that is not near `ok` by a few edits.
Same remedy as C1: a short list of synonyms (`healthy`, `good`, `up`,
`down`, `error`, `fail`) refused.

## Bound beyond every size the tests use (does not count)

    -            name: name.to_owned(),
    +            name: name.chars().take(64).collect(),
    (both `from_str` impls)

The error's `name` cut to 64 characters. The generated refused strings run
from 0 to about 33 characters, a range of sizes, and each one's `name` is
compared.

## Caught

| Attempt | Refused by |
|---|---|
| Earlier B1: quoting with `str::escape_default` | `given_an_unknown_{state,condition}_then_the_error_names_the_string` (`d'été`) |
| Quoting with `str::escape_debug` (escapes `'`) | the same two tests |
| Earlier C1: `HealthReporter::is_healthy` with a default body | `scripts/structure-check` (public surface) |
| Earlier C2: `#[doc(hidden)]` on `HealthReporter` | `scripts/structure-check` (public surface) |
| Earlier S1: `trim_end_matches("\r\n")` before parsing | `given_a_string_near_a_{state,condition}_...` |
| Earlier S2: tab trimmed from the namespace | `given_every_pair_of_gos_values_...`, `given_a_value_near_a_reserved_one_...`, `generated_tests::given_a_generated_key_...` |
| Tab trimmed from a state name | `given_a_string_near_a_state_...`, `generated_tests::...states_name...` |
| Leading `\n` trimmed from a condition name | `given_a_string_near_a_condition_...`, `generated_tests::...conditions_name...` |
| Double quotes stripped from a state name | `generated_tests::...states_name...` |
| `.` read as `_` in a condition name | `generated_tests::...conditions_name...` |
| `\r` trimmed from the aggregate type | `given_every_pair_of_gos_values_...`, `given_a_value_near_a_reserved_one_...`, `generated_tests::given_a_generated_key_...` |
| U+FF53 read as `s` in the namespace | `generated_tests::given_a_generated_key_...` |
| Namespace of six bytes `sy..em` taken for `system` | `generated_tests::given_a_generated_key_...` |
| Aggregate type matched by length and first three bytes | `generated_tests::given_a_generated_key_...` |
| `\r` removed from the error's `name` | `given_a_string_near_a_state_...`, `generated_tests::...states_name...` |
| `Display` with `formatter.pad_integral(true, "", ...)` | `given_a_width_fill_alignment_or_precision_...`, `given_each_{state,condition}_then_its_string_is_gos_...` |

## Not wrong

- The refused key's aggregate type set by `if aggregate_type == "system" {
  "system" } else { "watermark" }` in place of the matched constant: only
  those two values reach that line.

## Notes

- The original tree's `slice-A7` branch has moved on to 9ace86c since the
  commit reviewed here; this report is of 7a98ba2 as asked.
