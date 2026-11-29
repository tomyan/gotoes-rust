Commit: 3f8b0c7be5a9d5fea94543c7b414da382b99d448
Verdict: pass

Cold review of slice C1 (read-filter rules, new crate `gotoes-authorise`)
after its rebase onto slice A7's head `b00c5b6`. Range reviewed:
`b00c5b6..3f8b0c7` (`91f3278`, `79b4c1b`, `fd706dc`, `6350bc9`, `c8f6839`,
`3f8b0c7`). Go reference: `gotoesdev/gotoes` at `9bdd029`,
`authorise/filters.go`, with its callers `authorise/client.go:67-76`,
`authorise/client_test.go` and `sse/handler_hardening_test.go`. I judged
this commit on its own; I read the earlier review only after forming my
own findings.

## Gate

`scripts/check full` (CARGO_TARGET_DIR unset) exited 0: format, structure
(including `public-items.txt` and the regenerated `public-surface.txt`
checked against the source), clippy with `-D warnings`, 257 tests in 2.9 s,
doc tests, rustdoc with `-D warnings`, cargo deny.

## The rebase and the merges

- No merge conflict marker anywhere in the tree (searched for lines that
  begin `<<<<<<<`, `=======` or `>>>>>>>`, `.git` and `target` left out).
- `git range-diff f599af3..41922ba b00c5b6..6350bc9`: `fd706dc` and
  `79b4c1b` are unchanged. `91f3278` and `6350bc9` differ only in the
  context lines of `LEDGER.md`, `MAPPING.md` and `FACTORY.md`. The C1 rows
  are word for word what they were before the rebase.
- `git diff b00c5b6 3f8b0c7` for `MAPPING.md`, `LEDGER.md` and `FACTORY.md`
  adds lines and removes only the one `FACTORY.md` line about `golden/`,
  which C1 meant to rewrite. Every A7 row (health, reserved keys, seq-ref)
  is still there. The only other change is a blank line before
  `### Health (slice A7)`, which separates the table above it from the
  heading.
- `public-surface.txt` matches what `scripts/public-surface
  crates/gotoes-authorise` prints at this commit. The structure stage
  checks this, and it passed.

## Behaviour against Go

I compared `crates/gotoes-authorise/src/read_filters.rs` with
`authorise/filters.go` line by line:

- `validate_read_grant` (rs:39-59) against `validateReadGrant`
  (go:19-41). Same checks in the same order: empty grant, more than 64
  filters, then for each filter the selector limits, then no owner, then
  an owner that is `""` or `"*"`. `OWNER_WILDCARD` is `"*"`
  (`crates/gotoes/src/filter.rs:11`).
- `validate_client_filters` (rs:74-88) against go:43-56. Same order: the
  number of filters, then for each filter the owners check and then the
  selector limits.
- `validate_selector_cardinality` (rs:92-114) against go:58-73. Same
  order (owners, schema types, aggregate IDs), the same words, a strict
  `>` against 100.
- `intersect_read_filters` (rs:129-155) against go:75-100. Narrowing is
  validated and grant is not. With no narrowing the result is a copy of
  grant. The loop runs over granted filters and then requested ones, and
  the limit is checked after each push (`> 64`). An empty result is
  refused. Go's preallocation changes no result.
- `intersect_read_filter`, `intersect_value`, `intersect_optional_value`
  and `intersect_values` (rs:162-222) against go:102-180. Owners are
  copied from the granted filter. An empty or absent value matches
  everything. A present empty aggregate type counts as a value. The list
  intersection keeps granted order with no duplicates, and copies the
  other list unchanged, duplicates included, when one side is empty.
  Rust computes the owners copy and the fields in a different order from
  Go, but these functions have no side effects, so the result is the
  same.
- `Display` (error.rs:292-330) gives the text of each Go `errors.New` and
  `fmt.Errorf` word for word, with fields in Go's order.

I regenerated the golden table myself. I copied
`golden/gen/read_filters_gen_test.go.txt` into a clean worktree of
`9bdd029` and ran it with the command in its header. The output is
byte-identical to `golden/read_filters.json` (2512 cases).
`table_tests.rs` compares every case for all three functions: the error
text, or the full effective filter list including `Some("")` against
`None` for the aggregate type. The generator's `omitempty` drops only a
nil pointer, so a present empty aggregate type is kept.

## Public surface against MAPPING.md

The public items are `MAX_FILTER_BRANCHES`, `MAX_SELECTOR_VALUES`,
`validate_read_grant`, `validate_client_filters`, `intersect_read_filters`
and `ReadFilterError` with its nine variants. Their fields, types, derives
and impls are exactly as in the "Read-filter rules (slice C1)" rows. Each
of those rows has the status `proposed`, like every other row in the file.
The private helpers are the rows' snake-case names. The extra private
type `Impossible` replaces Go's `bool` result.

## Findings

None that changes behaviour, public API or the truth of a statement.

## Notes (not findings)

- `ReadFilterError` `Display` ignores width and precision. Go's `fmt`
  pads and cuts an error's text for `%40.4v`. This is a difference from
  Go, but it is stated in the mapping row for the founder to approve and
  pinned by `error/tests.rs:123-160`. It is not decided silently.
- `SelectorLimit { source, selector, .. }` and every `limit` field are
  public, so a caller can build values Go never produces. The row
  approves these field types as written.
- The doc of `MAX_FILTER_BRANCHES` (rs:21-22) says an intersection may
  have at most 64 filters. `intersect_read_filters(grant_of_65, &[])`
  returns all 65, as Go does. The function's own doc (rs:116-122) says
  that grant is not checked and that with no narrowing the result is a
  copy of grant. Go's comment on `MaxFilterBranches` (go:11) says the
  same as the Rust doc. I do not count it as a false statement.
- No `#[expect]` or `#[allow]` in the crate. No waits. The library code
  has nothing that exists only for tests. Each ported test names its Go
  test (`read_filters/tests.rs:58,151-152,194,264`).
