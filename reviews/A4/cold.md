Commit: f5de904d89b48b79e4bc919b3fc3d08c4ab064df
Verdict: pass

Seventh cold review: a confirm pass at f5de904. I passed cef9c81. No finding
is open.

## What changed since cef9c81, outside `reviews/`

`git diff --stat cef9c81 f5de904 -- . ':!reviews'`: nine files, 328 lines
added, 9 removed.

- Library code: two lines in `crates/gotoes/src/filter.rs` (`:5-6`,
  `#[cfg(test)] mod list_tests;`). `git diff 441bd13 f5de904` over `crates/`
  with the test files left out shows those two lines and nothing else. No
  code that runs outside tests changed since 441bd13, so the review of that
  commit stands for the library.
- Tests: new `crates/gotoes/tests/public_api.rs` and
  `crates/gotoes/src/filter/list_tests.rs`; additions to the event,
  query-options, resolve and rfc3339 test files; eight helpers in
  `filter/tests.rs` made `pub(super)` so that `list_tests.rs` can use them.
- `FACTORY.md:100`: one sentence, on the public surface.
- Nothing changed in `MAPPING.md`, `scripts/`, `golden/`, the manifests or
  the gate's configuration.

## What was checked, and how

- `scripts/check full` at f5de904: exit 0, 88 tests in two binaries (the
  integration test is the second). `scripts/commit-check`: exit 0.
- Each new test was read against the Go source and `MAPPING.md`.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## The new tests

None asserts anything untrue of Go or of `MAPPING.md`.

- `tests/public_api.rs`. Uses only `gotoes::` items.
  - `:34-45`: an `Event<f64>` round trip, and the same JSON decoded with the
    default raw payload gives `12.5`; as the `Event` row says.
  - `:48-64`: a filter with every field set matches, and with another
    namespace does not; as Go's `MatchesFilter`.
  - `:67-87`: one start selector on a historical query is valid;
    `at_least_target` with `to_sequence` 9 and `at_least_sequence` 12 is 9
    (Go's `AtLeastTarget`, `internal/store/query_options.go:72-81`); an
    interval of one minute from the epoch resolves to one minute before it.
  - `:90-113`: `at_least_sequence` of -3 is refused with Go's text
    (`query_options.go:46`); the error is a `std::error::Error`.
  - `:116-146`: each `Default` is the value with every field empty, as the
    rows say.
- `filter/list_tests.rs:22-60`: a matching value at every position of a list
  of one to eight values matches, for owners, the owner wildcard, aggregate
  IDs and schema types; a list with no match does not. Go uses
  `slices.Contains` for each (`internal/store/filter_match.go:38-45`).
- `filter/list_tests.rs:70-99`: an event with a field empty is not matched by
  a filter naming a value for that field. In Go each is an equality or a
  `Contains` that fails.
- `event/tests.rs:333-362`: `null` is refused for each metadata field, for
  `origin.actor` and `origin.agent`, and for `metadata`. This is the row
  "decoding JSON with a field absent or `null`", a recorded difference from
  Go.
- `query_options/tests.rs:472-486`: `latest_n` with any one start selector on
  a live query is `StartSelectorConflict`. Go checks that rule first
  (`query_options.go:36-38`).
- `query_options/resolve_tests.rs:149-157`: an interval of one second and
  one nanosecond from 12:00 +02:00 resolves to 09:59:58.999999999Z; that is
  Go's `UTC().Add(-interval)`.
- `rfc3339/tests.rs:173-186`: a fraction of one to thirty digits is accepted
  and cut to nine. Go drops digits past the ninth; the reference file holds
  cases of 10 and 11 digits and the comparison at 5e1b1c6 covered 12.

## The changed sentence in `FACTORY.md` (`:100`)

It is true of this commit.

- "Each crate has an integration test under `tests/` that uses only its
  public items, naming every field and every error variant": there is one
  crate, `gotoes`. `tests/public_api.rs` names both fields of `Event`, all
  ten of `EventMetadata`, both of `Origin`, the one of `ErasureConfig`, all
  five of `Filter`, all ten of `QueryOptions`, and the four variants of
  `QueryOptionsError` in a `match` with no wildcard arm. It also uses
  `OWNER_WILDCARD`, `Filter::matches`, `matches_filters`, `validate`,
  `resolve_time_start` and `at_least_target`, which is every public item.
- "the sixth adversary review ... showed that without it five such changes
  passed every test": the adversary report at b20d051 is headed "sixth
  round" and lists five (w01 to w05).
- The sentence stays under "What is not checked by a machine", correctly:
  nothing in the gate requires a new crate to have such a test, and, as it
  says, the test does not notice an item being added.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
