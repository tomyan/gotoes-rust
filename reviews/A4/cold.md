Commit: 0920ec697c4673af5e80613bc9c9ef1b28b3a450
Verdict: fail

Ninth cold review, a confirm pass at 0920ec6 on finding P1 of the review of
6050335, and a reading of the test-only commit f7d00da.

The three forms reported as P1 are now refused. The verdict is fail on one
finding, P2: the reworded sentence at `FACTORY.md:36` says a `lib.rs` has no
public item declared in it, and three ordinary kinds of public item declared
there were observed to pass the whole gate without a change to
`public-items.txt`.

## What was checked, and how

- `scripts/check full` at 0920ec6: exit 0, 95 tests. `scripts/commit-check`:
  exit 0.
- `git diff 6050335 0920ec6` over `crates/`, test files left out, shows only
  the new `crates/gotoes/public-items.txt`. No library code changed, so the
  review of 6050335 stands for it.
- `scripts/public-names` on `crates/gotoes/src/lib.rs` prints exactly the nine
  lines of `public-items.txt`.
- Fifteen edits were tried in a scratch clone. For each that claims to make
  an item public, an integration test reaching the item as `gotoes::...` was
  added and `scripts/check full` run. "Observed" below means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Open finding

### P2. Three kinds of public item declared in `lib.rs` pass (observed; `FACTORY.md:36` says there is none)

`FACTORY.md:36`: "A `lib.rs` has no `pub mod` line, no one-line glob
re-export and no public item declared in it; ... Making a name public from
the crate root therefore takes a change to that list." The header of
`scripts/structure-check` (`:12-14`) says the same.

`scripts/structure-check:51` refuses a line that starts `pub` followed by one
of `fn`, `struct`, `enum`, `trait`, `const`, `static`, `type`, `macro`. Each
of these, added to `lib.rs` with `public-items.txt` untouched, passed
`scripts/check full` (exit 0, 96 tests, the added test using the item from
outside the crate):

1. `pub async fn unlisted() -> u8 { ... }`: `gotoes::unlisted()` is public.
2. `pub extern crate serde_json;`: `gotoes::serde_json` is public, and with
   it every public item of that crate.
3. `pub union Unlisted { pub a: u8 }`: `gotoes::Unlisted` is public.

None is contrived: each is the plain way to write that item. The
"What is not checked by a machine" item (`FACTORY.md:100`) names three things
the search does not see, and these are not among them.

The rule can be stated the other way round and then holds for every keyword:
in a `lib.rs`, refuse any line that starts with `pub` and is not `pub use` or
`pub(crate)`. That needs no list of item kinds.

Two further forms passed (observed, exit 0). Both need a deliberate
construction, and I count them under the sentence at `FACTORY.md:100` that
the check "is a text search over `lib.rs` and is not complete"; they are not
part of what fails this pass, but that sentence lists three cases as if they
were all of them, and these are two more:

- a `pub mod matches_filters { pub const UNLISTED: u8 = 1; }` in
  `filter.rs`, beside the function of that name. `pub use
  filter::matches_filters` re-exports both, since a module and a function
  have separate namespaces, and `gotoes::matches_filters::UNLISTED` is
  public. The name was already on the list, for the function.
- `pub` passed to a local macro as a visibility
  (`($v:vis, $p:path) => { $v use $p; }`, then
  `export!(pub, filter::widened::UNLISTED);`): `pub use` is never written.

## Confirm pass on P1

| Form | State at 0920ec6 |
|---|---|
| 1. A module re-exported by name (`widened` added to the `pub use` list) | Refused (observed): the names re-exported no longer equal `public-items.txt`. |
| 2. A glob on its own line of a multi-line `pub use` | Refused (observed): `scripts/public-names` reads the whole statement and reports `*` as a name. |
| 3. `#[macro_export]` in a private module | Refused (observed), by `structure-check:32-34`. |

Also refused, as the text says (observed): a new name added to a `pub use`
with the list unchanged; a re-export under a new name
(`Unlisted as Filter2`); a name on the list that `lib.rs` does not
re-export; `pub fn` and `pub const fn` declared in `lib.rs`.

## The two `FACTORY.md` sentences against the scripts

- `:36`. "no `pub mod` line": so (`structure-check:45`). "no one-line glob
  re-export": so (`:48`). "the names its `pub use` statements re-export,
  globs and multi-line statements included, must be exactly those in the
  crate's `public-items.txt`": so (`:54-59`, `scripts/public-names`); a
  nested group (`a::{B, C}` inside a group) is not parsed into names but
  yields text that cannot equal a listed name, so it is refused, not
  admitted. "`#[macro_export]` is refused": so. "no public item declared in
  it" and the conclusion drawn from it: not so, P2.
- `:100`. "A name made public at the crate root is a new line in the crate's
  `public-items.txt`, which the structure check forces": true for
  re-exports; not for the three kinds in P2. "a public field or method added
  to a type that is already public is not such a line, nor is anything inside
  a module once that module's name is on the list, and a macro exported under
  an attribute spelled another way than `macro_export` is not seen": each is
  true of the scripts.

## The test-only commit, f7d00da

Nothing in it is untrue of Go or of `MAPPING.md`.

- `filter/list_tests.rs:101-141`: an event with one field empty is still
  matched by no filters, by the default filter, by the owner wildcard, and by
  a namespace or aggregate-type filter that does not name the emptied field.
  In Go each of those conditions is true for such an event
  (`internal/store/filter_match.go:16-45`).
- `filter/list_tests.rs:143-161`: an event with every text field empty is
  matched by no filters, the default filter, the wildcard alone and after
  another owner, and an aggregate type of `""`. In Go a non-nil
  `AggregateType` pointing at `""` equals an empty `AggregateType`
  (`filter_match.go:33`), so that last case matches there too.
- `tests/public_api.rs:200-208`: a payload may borrow from the text, as
  `&RawValue` and as `&str`. This is about the Rust types only; it is
  consistent with the `Event` row.
- `crates/gotoes/public-items.txt`: the nine names `lib.rs` re-exports, each
  a row of `MAPPING.md`.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
