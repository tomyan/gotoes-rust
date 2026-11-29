Commit: 016e6c247a23e16ac122ed843daabd23e8c51548
Verdict: fail

# Test adversary, slice A7 (store health types, reserved-key rule)

Base 026bc3dc8288f02ad45aa77e5716a7cda66da42c. Each attempt was applied in a
fresh scratch work tree at the commit above (`CARGO_TARGET_DIR` unset) and
judged by `timeout 200 cargo nextest run -p gotoes --no-fail-fast` and
`scripts/structure-check` (which compares `scripts/public-surface` with
`public-surface.txt`). An attempt is caught when either refuses it. The
unchanged commit passes both (197 tests). The pass rule in
`.claude/agents/test-adversary.md` is the same at this commit as at 7a98ba2.

The library code has not changed since 7a98ba2. 016e6c2 changes only
`generated_tests.rs`, adding seven characters outside ASCII that do not
print to the alphabet. Every attempt caught in earlier rounds is still
caught, because the tests only grew.

This round re-ran B3 (the one that passed at 5e0a367), B1, B2, the class (c)
variants and the bound variant, and tried two fresh variants of the
quoting. One of the fresh variants, B5, passed. It is class (b), so the
verdict is `fail`.

## Passed: class (b)

### B5. The unknown-name errors keep letters and ASCII punctuation as they are, and escape the rest

    -        write!(formatter, "unknown health state {:?}", self.name)
    +        write!(formatter, "unknown health state \"{}\"", quote(&self.name))
    -        write!(formatter, "unknown health condition {:?}", self.name)
    +        write!(formatter, "unknown health condition \"{}\"", quote(&self.name))
    +
    +fn quote(name: &str) -> String {
    +    name.chars()
    +        .map(|character| match character {
    +            c if c != '"' && c != '\\' && (c.is_alphanumeric() || c.is_ascii_graphic() || c == ' ') => c.to_string(),
    +            c => c.escape_debug().to_string(),
    +        })
    +        .collect()
    +}

Not caught. This rule keeps letters, digits, ASCII punctuation and the space
as they are, and passes every other character through `char::escape_debug`.
It matches `Debug` on every character in the alphabet. It departs from
`Debug` on 977 code points: the combining marks that Unicode also counts as
letters (`is_alphanumeric`). `Debug` escapes every grapheme-extending
character, and this rule keeps these ones because they are letters.
Examples are U+0345, U+0363 to U+036F, the Hebrew points from U+05B0, the
Arabic vowel marks from U+064B, and Devanagari U+0941 (so `"कु"` is written
`"कु"` where `Debug` writes `"क\u{941}"`).

I counted these with a standalone program that compares the rule with
`format!("{:?}")` for every `char`. U+0301, the combining mark in the
alphabet, is not a letter, so this rule escapes it as `Debug` does.

Keeping the visible characters and escaping the rest is a design an author
can choose without meaning anything wrong by it. Only the error text is
wrong, and only for refused names holding a combining mark that is a
letter. That is class (b).

Test needed: one test over every `char` refuses this rule and every other
rule that quotes character by character:

    for character in (0..=0x10FFFF).filter_map(char::from_u32) {
        let name = character.to_string();
        assert_eq!(
            UnknownHealthState { name: name.clone() }.to_string(),
            format!("unknown health state {name:?}"),
        );
        // and the same for UnknownHealthCondition
    }

That is 1,112,064 characters. A debug build of the comparison above took
0.6 s, so it fits in the suite's time limit. A smaller alternative is to add
U+0345, U+05B0 and U+0941 to the generator's alphabet. That refuses this
rule, but not the next rule that departs from `Debug` on some other set of
characters.

## Passed: class (c)

### C1. A third reserved aggregate type

    -const RESERVED_AGGREGATE_TYPES: [&str; 2] = ["system", "watermark"];
    +const RESERVED_AGGREGATE_TYPES: [&str; 3] = ["system", "watermark", "checkpoint"];

Not caught. `checkpoint` is neither among Go's 32 values nor within a few
edits of a reserved value, so this singles out one invented value. A test
that would refuse the likely inventions: accept, under namespace `system`,
a list of words near the domain (`checkpoint`, `checkpoints`, `gap`,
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
| B3 (5e0a367): escapes only ASCII control characters, `"` and `\` | `generated_tests::given_a_generated_string_that_is_not_a_{states,conditions}_name_...` (`assert_refused`) |
| B4 (fresh): escapes `char::is_control`, white space other than the space, `"` and `\` | the same two tests (U+200B, U+FEFF, U+00AD, U+0301 are neither) |
| B1 (7a98ba2): escapes only `\`, `"` and `\n` | the same two tests |
| B2 (7a98ba2): escapes `\ " \n \r \t \0` with `escape_default` | the same two tests |

## Caught in earlier rounds and still caught (library unchanged, tests only added)

- A1: a hand-written `Display` that right-aligns a width given with no
  alignment (`given_a_width_alone_or_with_a_precision_...`,
  `assert_same_formatting`);
- quoting with `str::escape_default` or `str::escape_debug`;
- a method with a default body on `HealthReporter`, or `#[doc(hidden)]` on
  it (`scripts/structure-check`);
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
