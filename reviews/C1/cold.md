Commit: 41922ba6c91ab49172372e1cfd0e31acbfff01c1
Verdict: pass

Confirm pass of the cold review of slice C1 (read-filter rules, crate
`gotoes-authorise`), against Go `gotoesdev/gotoes` at `9bdd029`
(`authorise/filters.go`). First reviewed at `2ea8700`; this pass covers
`2ea8700..41922ba` (`af943c3` review reports only, `9933c9a` tests, the
generator, the table and one MAPPING note, `41922ba` FACTORY.md).

## The earlier finding

1. FACTORY.md "Records" said `scripts/gen-golden` regenerates the files
   under `golden/`. Closed. The line (`FACTORY.md:114`) now says the script
   regenerates the files `golden/gen/main.go` writes and records the Go
   commit in `golden/SOURCE`; that a table over package-private Go
   functions is written by a Go test kept as `golden/gen/*_gen_test.go.txt`
   and run by hand with the commands in its header; and that the script
   neither regenerates such a table nor checks it against `golden/SOURCE`.
   Each of those is true of `scripts/gen-golden` and of
   `golden/gen/read_filters_gen_test.go.txt` at this commit.

## Checked at this commit

- No library code changed: `git diff 2ea8700 41922ba` touches, outside
  tests, the generator, the table and the documents, only
  `src/read_filters.rs`, by two `#[cfg(test)] mod` declarations
  (`property_tests`, `value_tests`). `lib.rs`, `error.rs`, the manifest,
  `public-items.txt`, `public-surface.txt`, `Cargo.lock`, `scripts/` and the
  `gotoes` crate are unchanged. The first pass's differential run of 60,000
  random cases through Go and Rust (no mismatch) therefore still holds.
- `scripts/check full`: exit 0 (164 tests).
- `golden/read_filters.json` regenerated from a clean Go clone at `9bdd029`
  with the header's commands: byte-identical (2512 cases). The copied test
  file was removed; the clone is clean.
- The property test's oracle (`src/read_filters/property_tests.rs`): "an
  event matches some effective filter exactly when it matches some granted
  filter and the client's filters" is true of Go's intersection for every
  input the generator can produce, and I found no input within the limits
  for which it is false. Reasoning against `internal/store/filter_match.go`
  and `authorise/filters.go`: each selector of a conjunction selects
  exactly the values both sides select (an empty namespace, a nil aggregate
  type and an empty list select everything and give the other side; two set
  values meet only when equal; two lists meet in their common values, and
  none in common drops the pair); owners are the granted ones and a client
  filter has none, so the owner test is the grant's, including an
  unvalidated `*` or empty list; a union over the pairs is the grant's
  union met with the client's union. With an empty client list Go's
  `MatchesFilters` is true for every event and the result is the grant, so
  both sides are "matches some granted filter"; the test compares with
  `any` over the effective filters and not with `matches_filters`, so an
  empty effective list selects nothing, which is right for the
  empty-intersection refusal (no pair can be met, so no event matches both)
  and for an empty grant. The property does not hold where Go refuses for
  more than 64 conjunctions; the generator makes at most 3 by 3, the test
  panics on any other refusal, and its header says "for generated grants
  and client lists".
- MAPPING's new sentence on width and precision: observed in Go,
  `fmt.Printf("[%12.4v]", errors.New("read filter"))` prints
  `[        read]`; the Rust `Display` uses `write!` on the formatter and
  ignores both, and `error/tests.rs` pins that. It is a recorded
  "proposed" difference.
- New comments: the sse test
  `TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery`
  exists and has the same six grants with the namespace `tests`
  (`sse/handler_authorisation_test.go:16-49`; its seventh case is a resolver
  denial, not a grant) and asserts a status of 400 or above. "Go compares
  values byte for byte ... `"*"` is an ordinary value outside the owners"
  matches `filters.go:129-180`. The generator's new comment and cases are
  what the regenerated table holds.

## Notes, not findings

- `FACTORY.md:114` says a hand-run table "names the Go commit it was
  generated from in `LEDGER.md`". The row there is the port's
  (`authorise` read-filter rules, `9bdd029`); it does not name
  `golden/read_filters.json`. The commit is the right one and is the one
  in `golden/SOURCE`; a reader has to know the table belongs to that row.
- Carried from the first pass: `src/read_filters/tests.rs:1-4` describes
  Go's client as validating the grant and then intersecting. Go also
  validates the effective filters afterwards (`authorise/client.go:74`);
  that check cannot refuse once the first two pass. The slice that ports
  `authorise.Client` must carry it.
