Commit: c9f86f4ccb6218d73a3034d0c21ce197af1953a5
Verdict: fail

Tenth cold review, a confirm pass at c9f86f4 on finding P2 of the review of
0920ec6, and a reading of the test-only commit ac35a80.

P2 is fixed: the three forms are refused, and so is every other change to
the public surface I tried but one that the text allows for. The verdict is
fail on one small finding, Q1: one clause of `FACTORY.md:100` says neither
check sees a form that the new check was observed to refuse. It errs on the
safe side, but it is a statement untrue of this commit, and the rule I have
applied in every round is that such a statement fails. The fix is to delete
or reword one clause.

## What was checked, and how

- `scripts/check full` at c9f86f4: exit 0, 99 tests. `scripts/commit-check`:
  exit 0.
- `git diff 0920ec6 c9f86f4` over `crates/`, test files left out, shows only
  the new `crates/gotoes/public-surface.txt`. No library code changed.
- `scripts/public-surface crates/gotoes` prints exactly the 46 lines of
  `public-surface.txt`; `scripts/public-names` still prints the nine lines of
  `public-items.txt`.
- Thirteen edits were tried in a scratch clone, each run through
  `scripts/check full`, with an integration test reaching the item from
  outside the crate where the edit claims to make one public. "Observed"
  below means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Open finding

### Q1. `FACTORY.md:100` lists as unseen a form the surface check refuses (observed)

"Known forms neither check sees: ... a public module with the same name as
a listed function, which the existing `pub use` line then also re-exports;
`pub` handed to a macro as a visibility, so that the text `pub use` is never
written; ..."

Observed at c9f86f4: adding
`pub mod matches_filters { pub const UNLISTED: u8 = 1; }` to `filter.rs`
fails the structure stage, because the two lines beginning `pub` are not in
`public-surface.txt` ("does not match the crate's public declarations:
`pub mod matches_filters {` `pub const UNLISTED: u8 = 1;`"). The
`public-items.txt` check does not see it, as before; the surface check does.
So "neither check sees" is untrue of that form.

The macro form is in the same position whenever the item it exports is new:
my run of it was refused for the `pub mod widened` and `pub const` lines it
added. It passes unseen only when the item exported was already a recorded
`pub` line and not yet re-exported; no such item exists at this commit. The
clause is true of the re-export itself and can stay if it says that.

Suggested wording: move the first to what is caught ("its declaration is a
new line of `public-surface.txt`"), and say of the second that the
re-export is not seen though the declaration of a new item is.

One form to add to the same list, which passed (observed, exit 0, 100
tests): `pub` after an attribute on the same line, kept there by
`#[rustfmt::skip]` (`#[must_use]    pub fn matches_owner(...)` in
`impl Filter`). The line does not begin with `pub`, so
`scripts/public-surface` does not print it, and `gotoes::Filter` gained a
public method with neither file changing. The text says "There may be
others", so this is not a second failing finding; it is a known one now.

## Confirm pass on P2

| Form | State at c9f86f4 |
|---|---|
| 1. `pub async fn` declared in `lib.rs` | Refused (observed), twice over: a `lib.rs` line beginning `pub` that is not `pub use`, and a line missing from `public-surface.txt`. |
| 2. `pub extern crate serde_json;` in `lib.rs` | Refused (observed), the same two ways. |
| 3. `pub union` declared in `lib.rs` | Refused (observed), the same two ways. |
| Noted: a module sharing a listed function's name | Refused (observed) by the surface check. See Q1. |
| Noted: `pub` passed to a macro as a visibility | Refused as run (observed), for the new declarations. See Q1. |

Also refused (observed): a module re-exported by name; `#[macro_export]`; a
public field's type changed (`latest_n: Option<u64>`); a private method made
public; a `pub(crate)` function made `pub` in a private module; a public
method made private.

## The statements against the scripts

- `FACTORY.md:36`. "In a `lib.rs` the only line that may begin with `pub` is
  a `pub use`, whatever kind of item it would declare": so
  (`structure-check:49`); it also refuses a `pub(crate)` line there, which
  the sentence allows for. The clauses on `public-items.txt` and
  `#[macro_export]`: so, as at 0920ec6. "Every source line that declares
  something `pub` must also be a line of the crate's `public-surface.txt`":
  the script compares the lines that *begin* with `pub` and a space
  (`scripts/public-surface:22`), in non-test files under `src/`; the next
  sentence says the checks are text searches and points to the list of what
  they do not see, and I read the two together. "The intent is that ...":
  stated as an intent, and it is the intent of the scripts.
- `FACTORY.md:100`. "`public-surface.txt` records each line that declares
  something `pub`, so a field or method made public, or a changed type on
  such a line, changes that file": observed for each. The forms listed as
  unseen: an enum variant (no `pub` on it: so); a signature past its first
  line (only the first line is recorded: so); a trait implementation or
  derive (no `pub`: so); a macro exported under another spelling (so); the
  module and the macro forms: Q1.
- `scripts/structure-check:11-16` and the docstring of
  `scripts/public-surface`: they say what the scripts do, with the same
  reading of "declares something `pub`" as a line that begins with it.
  `pub(crate)` and `pub(super)` are left out, as the docstring says.

## The test-only commit, ac35a80

Nothing in it is untrue of Go or of `MAPPING.md`.

- `resolve_tests.rs:173-180`: an interval of zero resolves to the query
  start in UTC and clears `from_interval`. In Go a non-nil `FromInterval` of
  zero takes the same branch (`internal/store/query_options.go:55-60`).
- `:182-193`: `at_least_sequence` of 0 on a live query is refused as
  `AtLeastSequenceOnLiveQuery`. Go tests the pointer, not the value
  (`query_options.go:42-44`).
- `:195-210`: `at_least_target` for (0, none) is 0; for (5, to 0) is 0; for
  (0, to 5) is 0; for (5, to -5) is -5; for (none, to 0) is none. Each is
  what Go's `AtLeastTarget` returns (`query_options.go:72-81`).
- `tests/public_api.rs:210-231`: an event whose payload type can only be
  encoded encodes, and a borrowed raw payload encodes to the same text. This
  is about the Rust trait bounds only.
- `crates/gotoes/public-surface.txt`: 46 lines, each a declaration that
  belongs to a row of `MAPPING.md` (the four event types and their fields,
  `Filter` and its fields, `OWNER_WILDCARD`, `Filter::matches`,
  `matches_filters`, `QueryOptions` and its fields, `QueryOptionsError`, the
  three methods, and the three `pub use` lines).

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
