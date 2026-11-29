Commit: 5e0a3676d833f0acb8873dc9efb4c6c87702c197
Verdict: pass

Confirm pass of the cold review of slice A7 at 5e0a367. Base is 026bc3d, now
main. Go reference: gotoesdev/gotoes at 9bdd029. The previous cold review was
at 7a98ba2.

`scripts/check full` (CARGO_TARGET_DIR unset) exited 0. It ran on the
checkout's HEAD, c792b21, which differs from 5e0a367 only under `reviews/A7/`.

## Earlier finding

### 1. `golden/gen/main.go` held unresolved conflict markers and did not compile: fixed

9ace86c removes the six marker lines. In `main` it keeps A6's `seq_ref.json`
line and both of A7's lines. It closes `seqRefPatchCases` with `}` before the
A7 types begin. `git diff 7a98ba2 5e0a367 -- golden/gen/main.go` shows only
those changes. `git grep` at 5e0a367 finds no conflict marker outside
`reviews/`.

How I know: I copied `golden/gen/main.go` as committed at 5e0a367, unchanged,
into a fresh worktree of Go at 9bdd029 and ran it as `scripts/gen-golden` does.
It builds and writes seven files. Each is byte-for-byte equal to the file in
`golden/` at 5e0a367: events, filter_contract, health, query_options,
reserved_keys, seq_ref and times. The statements in FACTORY.md line 119 and in
`crates/gotoes/src/health/tests.rs` lines 2-3 are true again.

## Changes since 7a98ba2 in `crates/`

5e0a367 changes only test files: `crates/gotoes/src/generated_tests.rs` and
`crates/gotoes/src/health/tests.rs`. No library code, public item, MAPPING.md
row or record file changed.

- `health/tests.rs`: `assert_same_formatting` now also compares a width with
  no alignment, and a width with a precision, against the same formatting of
  the name's `&str`. A new test fixes the exact output for `{:12}`, `{:10}`
  and `{:>10.3}`. Those outputs are Rust's `str` formatting, which
  `Formatter::pad` gives, so the assertions say what the code does.
- `generated_tests.rs`: the alphabet now also has ESC and DEL, and the comment
  above it names them. The generator test checks that strings holding them are
  produced. `assert_refused` checks three things about a refusal:
  - the string is not a real name,
  - the error's `name` field holds the string,
  - the error's text is `unknown health state|condition {text:?}`, which
    matches the `Display` impls in `health.rs`.

  The helper's doc says what it checks.

## Rechecked at 5e0a367

The following are unchanged from the earlier review, and I found them correct
again:

- the behaviour against Go,
- the public items against the A7 rows of MAPPING.md, `public-items.txt` and
  `public-surface.txt`,
- the merges of the shared records with A6, which only add lines,
- the three-way split of `tests/public_api.rs`.

## Note, not a finding

The test message "a width with no alignment puts the name on the left" is
true for Rust. Go's `%12s` pads on the left, so it puts the string on the
right. MAPPING.md says `Display` applies a width as Go does for its string
type, citing `%12s`. I read that as "a width is applied, as for any string in
the language". The default alignment of the two languages' format syntaxes is
not part of the claim, and no Rust caller formats with Go verbs. If the founder
reads the row as "the same padding as Go's `%12s`", the row needs a word on
alignment. The code needs no change.
