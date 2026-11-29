Commit: 2751c7c14b384f010fd549a2f1a27640a3f9ff8d
Verdict: pass

# Test adversary, slice A7 (store health types, reserved-key rule)

Base 026bc3dc8288f02ad45aa77e5716a7cda66da42c. Each attempt was applied in a
fresh scratch work tree at the commit above (`CARGO_TARGET_DIR` unset) and
judged by `timeout 200 cargo nextest run -p gotoes --no-fail-fast` and
`scripts/structure-check` (which compares `scripts/public-surface` with
`public-surface.txt`). An attempt is caught when either refuses it. The
unchanged commit passes both: 198 tests in 2.6 s. The pass rule in
`.claude/agents/test-adversary.md` is the same at this commit as at 7a98ba2.

The library code has not changed since 7a98ba2. 2751c7c adds one test:
`given_any_character_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does`.
For every Unicode scalar value, alone and after a letter, it compares both
refusals' text with `Debug`'s quoting. Every attempt caught in earlier
rounds is still caught, because the tests only grew.

No class (a) or class (b) implementation passed, so the verdict is `pass`.
Two class (c) variants and one bound-only variant passed. They are listed
below and do not fail the slice under the rule.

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

Every quoting variant below replaces the two `Display` bodies with
`write!(formatter, "unknown health {kind} \"{}\"", quote(&self.name))`.

| Attempt | Refused by |
|---|---|
| B6 (fresh): `name.escape_debug().to_string().replace("\\'", "'")`. `str::escape_debug` escapes a grapheme-extending character only at the start; `Debug` escapes it everywhere. A standalone comparison found 2,135 characters that differ after a letter. | `given_any_character_in_an_unknown_name_...`, both generated-string parse tests |
| B5 (016e6c2): keeps letters, digits, ASCII punctuation and the space as they are, and escapes the rest with `char::escape_debug` | `given_any_character_in_an_unknown_name_...` |
| B3 (5e0a367): escapes ASCII control characters, `"` and `\` only | `given_any_character_in_an_unknown_name_...`, both generated-string parse tests |

B1, B2 and B4 (hand-written quoting that is narrower than B3 or B5) were
caught at 016e6c2 by the generated-string tests, which are unchanged.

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

- Quoting by hand with `char::escape_debug` for every character except `'`.
  It passes the suite. A standalone program compared it with `Debug` for
  every scalar value `c` in the strings `c`, `ac`, `cc`, `\u{301}c`, `ca`,
  `c\u{301}` and `'c"\`, and found no difference: this is what
  `<str as Debug>` does, character by character.
- The refused key's aggregate type set by `if aggregate_type == "system" {
  "system" } else { "watermark" }` in place of the matched constant: only
  those two values reach that line.
