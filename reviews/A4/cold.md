Commit: d5e3a295713ad69dd3c2189dd6d48f33d00538f6
Verdict: pass

Eleventh cold review, a confirm pass at d5e3a29 on finding Q1 of the review
of c9f86f4, and a review of the generator addition and the table test in
2c971c7.

Q1 is fixed and the form I noted is now recorded and refused. I have no
finding that changes behaviour, public API or the truth of a statement in
`FACTORY.md` or `MAPPING.md`. One low note on a script's docstring is at the
end.

## What was checked, and how

- `scripts/check full` at d5e3a29: exit 0, 102 tests. `scripts/commit-check`:
  exit 0.
- `git diff c9f86f4 d5e3a29` over `crates/`, test files and
  `public-surface.txt` left out, shows two lines in `query_options.rs`
  (`#[cfg(test)] mod table_tests;`). No code that runs outside tests
  changed.
- `golden/gen/main.go` was run in a scratch clone of the Go checkout
  (efa2219, tree equal to 9bdd029, the commit in `golden/SOURCE`). All four
  reference files it writes, `query_options.json` among them, are
  byte-identical to the committed ones.
- The 3072 cases of `golden/query_options.json` were recomputed from the
  rules as I read them in `internal/store/query_options.go`, independently of
  both the generator and the Rust code: none disagrees.
- `scripts/public-surface crates/gotoes` prints exactly
  `crates/gotoes/public-surface.txt`.
- Fourteen edits were tried in a scratch clone, nine through
  `scripts/check full` and five through `scripts/commit-check`. "Observed"
  below means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Confirm pass on Q1

`FACTORY.md:100` now says that a re-export written by a macro handed `pub`
is unseen only "when the item re-exported was already a recorded `pub`
line", and that "a new item's declaration is a new line of
`public-surface.txt` and is seen, as is a public module declared beside a
function of the same name". That is what was observed at c9f86f4 and again
here:

| Form | State at d5e3a29 |
|---|---|
| A public module with the name of a listed function | Refused (observed) by the surface file, as the text now says. |
| `pub` passed to a macro as a visibility, exporting a new item | Refused (observed) for the new declarations, as the text now says. |
| Noted: `pub` after an attribute on the same line | Refused (observed): the line is now recorded, since the script takes any line holding the word `pub`. |
| P2: `pub async fn`, `pub extern crate`, `pub union` in `lib.rs` | Still refused (observed). |

Also refused (observed): a derive removed (`Eq` from `Filter`); a trait
implementation added (`impl Copy for QueryOptionsError {}`); a public
field's type changed.

## The changed statements against the scripts

- `FACTORY.md:36`: "Every source line that holds the word `pub` outside a
  `//` comment, other than `pub(crate)` and `pub(super)`, and every line that
  begins `#[derive(` or `impl`, must also be a line of the crate's
  `public-surface.txt`". So: `scripts/public-surface:25-30` skips a line that
  is wholly a `//` comment, takes a line holding `pub` followed by white
  space and not by a bracket, or ending in `pub`, and takes a line beginning
  `#[derive(`, `impl` or `unsafe impl`; `structure-check` compares that
  output with the file. The script records somewhat more than the sentence
  requires (a code line whose only `pub` is in a trailing comment), which
  does not make the sentence untrue.
- `FACTORY.md:57`, the commit-rules table: a `factory:` commit changes
  nothing under `crates/` or `golden/` "except a crate's
  `public-surface.txt` or `public-items.txt`". So (`scripts/commit-check:58`).
  Observed: a `factory:` commit changing either file passes; one changing a
  source file, a crate's manifest or a reference file is refused. The header
  of `commit-check` says the same.
- `FACTORY.md:100`, the forms listed as unseen: an enum variant (no `pub`);
  a signature past its first line; "a derive that continues past its first
  line, or a trait implemented by a macro" (only the line beginning
  `#[derive(` is recorded, and a macro invocation holds neither `pub` nor
  `impl`); the macro re-export of an already recorded item; a macro exported
  under another spelling. Each is true of the scripts, and the list ends
  "There may be others".
- The new lines of `public-surface.txt` are the seven derives and nine
  `impl` lines of the crate's non-test source; I checked them against the
  files.

## Review: the generator addition and the table test (2c971c7)

- `golden/gen/main.go:234-322`. `queryOptionCases` runs every mask from 0 to
  1023 for each of three value sets, calls `store.ValidateQueryOptions` and
  `store.AtLeastTarget` on the options `optionsFor` builds, and records the
  set, the mask, an index into the distinct error texts and the target or
  `null`. `optionsFor` sets option *i* of the `Options` list when bit *i* is
  set: pointers for the seven options that hold a value, the bit itself for
  `FromNow`, `Stream` and `FromPrimary`. The three sets are what the comment
  says: typical (3, 9, 7, latest 2, one minute, an hour after the epoch,
  `quote_received`), zeros (every value zero or empty, the epoch), and
  negative sequences (-1, -2, -3, the rest as typical). The comments describe
  the code.
- `crates/gotoes/src/query_options/table_tests.rs`. `OPTIONS` is the same
  ten names in the same order, and the test asserts the file's list equals
  it. `value_sets` holds the same three sets, value for value. `options_for`
  sets field *i* when bit *i* is set, with `Some` where Go has a non-nil
  pointer, including `Some(0)`, `Some(Duration::ZERO)` and `Some("")` in the
  zero set. The test asserts 3072 cases and five error texts (accepted, the
  three refusals, and the negative value -3), compares `validate`'s text, or
  the empty string, with Go's, and `at_least_target` with Go's target.
- The file holds what the generator writes from the Go checkout (observed),
  and what the Go rules give by my own recomputation: per value set, 912
  conflicts, 28 `FromPrimary` on a live query, 14 `AtLeastSequence` on a live
  query, and in the negative set 28 refusals of -3; targets 7, 0 and -3 for
  the 512 masks of each set with `at_least_sequence` set. In the typical set
  `to_sequence` 9 is above 7, in the zero set both are 0, and in the negative
  set -2 is above -3, so the table never has `to_sequence` lowering the
  target; `resolve_tests.rs` covers that case with (5, to 0) and (5, to -5).
- `resolve_tests.rs:212-217`: a `from_time` of 1970-01-01 01:00 +01:00
  resolves to the Unix epoch in UTC, as Go's `FromTime.UTC()`.
- Nothing in the commit is untrue of Go or of `MAPPING.md`.

## Low note, not a finding

The docstring of `scripts/public-surface` (`:10-13`) says the file holds the
output "so that a field, method, type or re-export cannot become public ...
and a derive or trait implementation cannot be added or removed, without
that file changing". I read it as the purpose of the script, as I read the
same clause at c9f86f4. `FACTORY.md:36` words it as an intent and
`FACTORY.md:100` lists the forms that escape; the docstring would be more
exact if it said "the intent is" too.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
