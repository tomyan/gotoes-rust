Commit: 2751c7c14b384f010fd549a2f1a27640a3f9ff8d
Verdict: pass

This is the third confirm pass of the cold review of slice A7, at 2751c7c.
Base is 026bc3d (main). Go reference: gotoesdev/gotoes at 9bdd029. The
previous passes were at 7a98ba2 (fail), 5e0a367 (pass) and 016e6c2 (pass).

`scripts/check full` (CARGO_TARGET_DIR unset) exited 0. It ran on the
checkout's HEAD, 99336b4, which differs from 2751c7c only under `reviews/A7/`.
The test stage ran 198 tests in 2.8 s, against the gate's 30 s limit
(`scripts/check` line 40). The new test alone takes 2.5 s in the unoptimised
test profile.

## Earlier finding

### 1. Conflict markers in `golden/gen/main.go`: still fixed

`git diff 016e6c2 2751c7c` touches nothing under `golden/`. At 5e0a367 I ran
the generator, unchanged since then, against Go 9bdd029, and it rebuilt every
golden file byte for byte.

## Changes since 016e6c2 outside `reviews/`

Only `crates/gotoes/src/generated_tests.rs` changed, and it holds only tests.
No library code, public item, MAPPING.md row or record file changed.

- New test `given_any_character_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does`.
  For every `char::from_u32` over 0..=0x10FFFF, alone and after `a`, it checks
  that the `Display` text of `UnknownHealthState` and of
  `UnknownHealthCondition` equals `unknown health state|condition {name:?}`.
  Its count of 2 x 1,112,064 is right: 0x110000 code points less the 2,048
  surrogates gives 1,112,064 scalar values. The helper's doc says that
  `Debug` quotes a combining mark at the start of a string differently from
  one after another character. That is true of `str::escape_debug`, which
  escapes grapheme extenders only in first position.
- The test is consistent with the code and with MAPPING.md, which says the
  string is quoted as Rust's `Debug` quotes it. Both types have only a public
  `name` field, and the test builds them directly, so it tests `Display`
  only. Parsing is covered by the existing generated-string tests.
- The module doc's added sentence and the widened `use` say what the code
  does.

## Rechecked

Nothing in `crates/gotoes/src/` outside `generated_tests.rs` changed since
5e0a367, so the earlier conclusions stand:

- the behaviour against Go,
- the public items against the A7 rows of MAPPING.md and the two surface
  records,
- the merges with A6,
- the split of `tests/public_api.rs`.

No findings.
