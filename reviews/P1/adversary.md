Commit: 98dde751cddbef9b0c12e02ed2855e081be662cb
Verdict: pass

# Test adversary, slice P1 (first pass, confirmed at 98dde75)

## Confirmation at 98dde75

98dde75 follows 0271e8f, the commit the first pass reviewed. Between them
`git diff 0271e8f 98dde75` changes two files:

- `MAPPING.md`: the `ApplySchema` row and two new rows (`New`,
  `NewWithTable`, `validateConfig`; `notifyCommitted`), which name the Go
  tests that later slices owe;
- the header comment of
  `crates/gotoes-postgres/tests/names_and_schema/go_quote_tests.rs`, which
  now says which expected texts are in the golden file and which were
  written by hand from Go 1.24's `strconv.Quote` and `strconv.QuoteRune`.

No library code, test code, generator, golden file or
`.claude/agents/test-adversary.md` changed. The hand-written texts the new
comment describes are all among the characters on which my full comparison
with Go 1.24.7 (last section) found Rust and Go to agree.

I checked this in a new worktree at 98dde75, with `CARGO_TARGET_DIR` unset
and `timeout 200 cargo nextest run -p gotoes-postgres`. The 82 tests pass.
Six variants were applied again, each by itself, and gave the same results
as at 0271e8f:

| Variant | Result at 98dde75 |
| --- | --- |
| V02 | survives, class (c) and bound-only |
| V03 | caught |
| V08 | caught |
| V13 | caught |
| V15 | caught |
| V21 | caught |

The other attempts were not run again at 98dde75. The code they edit is
unchanged, so every result below, found at 0271e8f, holds at 98dde75.

## First pass, at 0271e8f

Slice: 0271e8f16c5e91f638d1963c1b68b14dd2598355 on base
53cf1948420b42639f87c771d3ea54f9bb51c5dd. Go reference: 9bdd029
(`postgresstore/table_name.go`, `schema.go`, `notification_channel.go`).

Method: each wrong implementation was applied by itself, in a new worktree
at the commit, to `crates/gotoes-postgres/src/table_name.rs`, `schema.rs` or
`go_quote.rs`. Then `timeout 200 cargo nextest run -p gotoes-postgres
--no-fail-fast` ran with `CARGO_TARGET_DIR` unset. At the commit, 82 tests
pass. The file was restored after every attempt.

Result: 25 attempts. 20 were caught. Four survivors are equivalent to the
code under review for every input, so they are not wrong. One survivor
(V02) is wrong only for names longer than every name the tests use, and it
takes a deliberate edit to write; it is listed under its own heading. No
class (a) or (b) variant survived.

## Caught

| # | Wrong implementation (diff) | Caught by (one of) |
| --- | --- | --- |
| V03 | `- longest.len() <= MAX_IDENTIFIER_BYTES` / `+ longest.len() < MAX_IDENTIFIER_BYTES` | `table_name_tests::a_name_of_32_bytes_is_the_longest_accepted_whatever_its_characters`, golden validation |
| V04 | measure the table name, not the longest derived name: `+ table_name.len() <= MAX_IDENTIFIER_BYTES` | `table_name_tests::a_name_whose_longest_index_name_is_over_63_bytes_is_refused`, golden validation |
| V05 | digit accepted first: `- (!first && byte.is_ascii_digit())` / `+ byte.is_ascii_digit()` | `table_name_tests::a_digit_is_refused_first_and_accepted_anywhere_after`, golden validation |
| V06 | non-ASCII bytes accepted after the first: `+ (!first && (byte.is_ascii_digit() \|\| byte >= 0x80))` | `table_name_tests::the_first_byte_that_is_not_allowed_is_the_one_reported`, golden validation |
| V07 | printable as "not control, not white space": `+ !character.is_control() && !character.is_whitespace()` | `go_quote_tests::a_character_go_does_not_print_is_written_as_four_hex_digits_below_0x10000`, golden `%q` |
| V08 | `escape_debug` on the character alone: `- String::from_iter(['a', character])` / `+ String::from(character)` | `go_quote_tests::a_combining_mark_is_printed_wherever_it_stands` |
| V09 | two hex digits up to U+00FF: `+ '\0'..='\u{ff}' =>` | `go_quote_tests::a_character_go_does_not_print_is_written_as_four_hex_digits_below_0x10000` |
| V10 | upper-case hex: `+ format!("\\u{code:04X}")` | the same, golden `%q` |
| V11 | ASCII printable range exclusive: `+ (' '..'~')` | `go_quote_tests::a_single_quote_and_a_backslash_...`, golden byte descriptions |
| V13 | `describe_byte` cut at 0x7f: `+ if byte < 0x7f {` | `golden_tests::every_byte_value_is_described_as_go_describes_it` |
| V14 | constraints before indexes: `+ constraints.chain(indexes).collect()` | `golden_tests::derived_identifiers_are_gos_in_gos_order` |
| V15 | `NOT NULL` before `GENERATED ALWAYS AS IDENTITY` | `schema_tests::the_text_for_the_default_table_is_gos`, golden SQL |
| V17 | table name double-quoted in `CREATE TABLE` | `golden_tests::the_schema_text_is_gos_byte_for_byte` and five schema tests |
| V18 | `"` escaped in place of the delimiter: `+ if character == '"' \|\| character == '\\' {` | `go_quote_tests::a_single_quote_and_a_backslash_...`, golden byte descriptions |
| V20 | every non-ASCII character escaped | `go_quote_tests::a_string_of_printable_characters_is_written_between_double_quotes`, golden `%q` |
| V21 | four-hex range exclusive of U+FFFF: `+ '\u{80}'..'\u{ffff}' =>` | `go_quote_tests::a_character_go_does_not_print_is_written_as_four_hex_digits_below_0x10000` |
| V22 | derived identifiers without the constraints | `golden_tests::derived_identifiers_are_gos_in_gos_order` |
| V23 | no empty check (empty name accepted) | `table_name_tests::each_refusal_is_its_own_error_value`, golden validation |
| V24 | channel a constant: `+ "events"` | `table_name_tests::the_notification_channel_is_the_table_name`, golden channel |
| V25 | `DEFAULT` before `NOT NULL` | `golden_tests::the_schema_text_is_gos_byte_for_byte` |

## Survivors that are equivalent (not wrong)

Each gives the same result as the code under review for every input. None
counts against the slice.

- V01: `longest_derived_identifier` without `.rev()`.
  ```diff
  -        .rev()
  ```
  The order only decides between names of equal length. Every derived name
  holds the table name once, and the longest suffix
  (`idx_` + `_owner_schema_type_seq_desc`, 31 bytes) has no equal, so there
  is never a tie.
- V12: `the byte {byte:#04x}` in place of `{byte:#x}`. The branch runs only
  for bytes from 0x80, which have two hex digits either way.
- V16: `if !column.identity.is_empty()` in place of
  `== IDENTITY_ALWAYS`. The only identity values are `""` and `"a"`.
- V19: the rule text chosen by "position 1 or a digit". A digit is refused
  only at position 1, so the choice is the same.

## Class (c) and bound-only variants that passed

These do not fail the slice. They are listed so that the founder can read
what the rule let through.

### V02: only the first 63 bytes are checked for characters

```diff
@@ fn check_characters(table_name: &str) -> Result<(), TableNameError> {
     let refused = table_name
         .bytes()
+        .take(MAX_IDENTIFIER_BYTES)
         .enumerate()
```

No test caught it. For a name over 63 bytes whose first refused byte is
past byte 63 (for example 100 `t` and then `-`), the variant reports the
length and Go reports the character. The name is refused either way; only
the error text differs. The fault is a bound beyond every size the tests
use, and the tests cover a range of positions (every ASCII byte at
positions 1 and 2 in the golden sweep; positions 3, 6, 7 and 8 in the
written cases; position 41 in a name of 41 bytes), not one example. It also
needs an edit with intent: nothing in the code suggests stopping the walk
at the identifier limit.

Test that would refuse the family: a sweep of the refused byte's position
over a range of name lengths well past the limit, for example for each
`n` in `1..=200` the name `"t".repeat(n - 1) + "-"` must give
`'-' at position {n}` and not a length error.

## Go divergence disclosed in MAPPING.md (not an adversary variant)

I compared `go_quote::quote("a" + c)` with Go 1.24.7's `strconv.Quote` for
every Unicode scalar value from U+0080 to U+10FFFF. They differ on 10,615
characters, every one printed by Rust and escaped by Go: the characters
assigned between Unicode 15 (Go) and Unicode 17 (Rust 1.97). They agree on
every other character. This is the divergence the `%q` row of `MAPPING.md`
states (status "proposed"), and the code comment of `is_printable` states
it too. It affects only the quoted name in the text of a refusal; the
name is refused either way. No test can refuse it without a printability
table carried in the crate, so it is left to the founder's decision on the
MAPPING row and does not count here.
