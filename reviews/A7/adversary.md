Commit: 5e0a3676d833f0acb8873dc9efb4c6c87702c197
Verdict: fail

# Test adversary, slice A7 (store health types, reserved-key rule)

Base 026bc3dc8288f02ad45aa77e5716a7cda66da42c. Each attempt was applied in a
fresh scratch work tree at the commit above (`CARGO_TARGET_DIR` unset) and
judged by `timeout 200 cargo nextest run -p gotoes --no-fail-fast` and
`scripts/structure-check` (which compares `scripts/public-surface` with
`public-surface.txt`). An attempt is caught when either refuses it. The
unchanged commit passes both (197 tests).

Since the previous round (7a98ba2) the library code is unchanged; 9ace86c
touches only `golden/gen/main.go`, and 5e0a367 only tests. Every attempt
caught at 7a98ba2 is therefore still caught: the tests only grew. This round
re-ran the three that passed then (A1, B1, B2), the class (c) and bound
variants, and one fresh variant of the quoting.

One class (b) implementation passed, so the verdict is `fail`.

## Passed: class (b)

### B3. The unknown-name errors escape ASCII control characters only

    -        write!(formatter, "unknown health state {:?}", self.name)
    +        write!(formatter, "unknown health state \"{}\"", quote(&self.name))
    -        write!(formatter, "unknown health condition {:?}", self.name)
    +        write!(formatter, "unknown health condition \"{}\"", quote(&self.name))
    +
    +fn quote(name: &str) -> String {
    +    name.chars()
    +        .map(|character| match character {
    +            c if c.is_ascii_control() || c == '"' || c == '\\' => c.escape_debug().to_string(),
    +            other => other.to_string(),
    +        })
    +        .collect()
    +}

Not caught. The generator's alphabet now holds NUL, tab, CR, LF, ESC and
DEL, so every ASCII control character it can make is escaped right here.
Its only characters outside ASCII (`é`, U+017F, U+FF53) are printable, and
`Debug` writes them unescaped as this does. `Debug` escapes characters
outside ASCII that are not printable, and this writes them unescaped:
U+FEFF (a byte-order mark), U+00A0 (no-break space), U+00AD (soft hyphen),
U+200B (zero-width space), U+2028 (line separator), U+0085, and a
combining mark such as U+0301. I checked each with a standalone program:
`format!("{:?}", s)` and this quoting differ for every one. MAPPING.md says
the refused string is quoted "as Rust's `Debug` quotes it".

Treating "control" as "ASCII control" is a mistake an author can make
without meaning to. The parse result is right, and only the error text
differs, for refused names holding an invisible character outside ASCII.
That is class (b). The case nearest to real use is the first name in a
UTF-8 file that starts with a byte-order mark: `"\u{feff}degraded"` is
refused, and this writes the mark invisibly, giving a message that looks
like `"degraded"` was refused. That could be argued as class (a); it fails
the slice either way.

Test needed: add U+FEFF, U+00A0, U+200B and U+0301 to the generator's
alphabet. `assert_refused` already compares every refusal's text with
`format!("unknown health {kind} {text:?}")`. Alternatively, add one
example in each of `given_an_unknown_{state,condition}_then_the_error_names_the_string`,
for example
`UnknownHealthState { name: "\u{feff}ok\u{a0}".into() }.to_string() == r#"unknown health state "\u{feff}ok\u{a0}""#`.

## Passed: class (c)

### C1. A third reserved aggregate type

    -const RESERVED_AGGREGATE_TYPES: [&str; 2] = ["system", "watermark"];
    +const RESERVED_AGGREGATE_TYPES: [&str; 3] = ["system", "watermark", "checkpoint"];

Not caught. `checkpoint` is neither among Go's 32 values nor within a few
edits of a reserved value. It singles out one invented value. A test that
would refuse the likely inventions: accept, under namespace `system`, a
list of words near the domain (`checkpoint`, `checkpoints`, `gap`,
`gap_marker`, `marker`, `snapshot`, `seq`, `sequence`). No finite test
refuses every extra value.

### C2. `healthy` accepted for `ok`

    -        let known = Self::ALL.into_iter().find(|state| state.as_str() == name);
    +        let known = Self::ALL.into_iter().find(|state| state.as_str() == (if name == "healthy" { "ok" } else { name }));

Not caught. This is an alias for one input that is not a few edits from
`ok`. A test that would refuse it: a short list of synonyms (`healthy`,
`good`, `up`, `down`, `error`, `fail`) refused by both parsers.

## Bound beyond every size the tests use (does not count)

    -            name: name.to_owned(),
    +            name: name.chars().take(64).collect(),
    (both `from_str` impls)

The error's `name` is cut to 64 characters. The generated refused strings
run from 0 to about 33 characters, a range of sizes, and each one's `name`
and text are compared.

## Caught this round

| Attempt | Refused by |
|---|---|
| A1 (7a98ba2): a hand-written `Display` that right-aligns a width given with no alignment | `given_a_width_alone_or_with_a_precision_...`, `given_each_{state,condition}_then_its_string_is_gos_...` (`assert_same_formatting`) |
| B1 (7a98ba2): quoting by hand, escaping only `\`, `"` and `\n` | `generated_tests::given_a_generated_string_that_is_not_a_{states,conditions}_name_...` (`assert_refused`) |
| B2 (7a98ba2): quoting by hand, escaping `\ " \n \r \t \0` with `escape_default` and writing the rest unescaped | the same two tests |

## Caught at 7a98ba2, and still caught (library unchanged, tests only added)

- quoting with `str::escape_default` or `str::escape_debug`;
- a default-bodied method on `HealthReporter`, or `#[doc(hidden)]` on it
  (`scripts/structure-check`);
- CRLF, a tab, a leading `\n` or double quotes trimmed from a name; `.`
  read as `_`;
- a tab around the namespace, or `\r` trimmed from the aggregate type;
  U+FF53 read as `s`; `syntem` taken for `system`; the aggregate type
  matched by length and its first three bytes;
- `\r` removed from the error's `name`;
- `Display` with `formatter.pad_integral`.

## Not wrong

- The refused key's aggregate type set by `if aggregate_type == "system" {
  "system" } else { "watermark" }` in place of the matched constant: only
  those two values reach that line.
- Quoting by hand with `char::escape_debug` for every character except `'`:
  this is what `<str as Debug>` does, character by character.
