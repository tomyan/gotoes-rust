Commit: 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8
Verdict: fail

Cold review of slice P2 (filter SQL and reader error classes), diff
`90f0b05..895257a`, against Go `gotoesdev/gotoes` at
`9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`.

## What was checked

- `scripts/check full` run at `895257a`: exit code 0 ("full gate passed").
- `golden/postgres_query.json` regenerated from
  `golden/gen/postgres_query_gen_test.go.txt` in a scratch copy of the Go
  checkout (`git archive` of `9bdd029`, the commands of the generator's
  header): byte-identical to the file in the commit. The Go checkout itself
  was not modified.
- `filter_sql.rs` read against `postgresstore/query_builder.go` lines 15-38
  and 77-125; `error_class.rs` against `reader_error_class.go` lines 10-115
  and `endpoint_reachability.go` lines 131-199 (`errNoReply` to
  `serverNotAcceptingConnections`); `pq.ErrorCode.Class` in `lib/pq`
  `error.go` line 71.
- Every item of the two modules is `pub(crate)` or private; `lib.rs` has no
  `pub use`; `public-items.txt` is unchanged and empty. The items, their
  signatures and derives match the rows of `MAPPING.md` section "Filter SQL
  and reader error classes (slice P2)". All rows are `proposed`, none
  `approved`, as in every other section of the file.

## Findings that decide the verdict

### 1. `server_not_accepting_connections` settles in Rust a behaviour where Go panics

- Rust: `crates/gotoes-postgres/src/error_class.rs` lines 145-151, and
  through it `is_unreachable`, lines 134-136.
- Go: `postgresstore/endpoint_reachability.go` line 199
  (`return code.Class() == "08"`), `lib/pq` `error.go` line 72
  (`ErrorClass(ec[0:2])`).

For a code shorter than two bytes that is not a named code (`""`, `"0"`,
`"5"`, `"8"`), Go panics; the golden file records `"panics":true` for these
four. Rust returns `false`. The test
`given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos`
(`error_class/tests.rs` lines 177-200) encodes that choice as
`case.not_accepting && !case.panics`.

The choice has a consequence beyond the one function:
`is_unreachable(&ErrorFacts { sqlstate: Some(""), kinds: &[Network] }, ..)`
returns `false`, that is "the endpoint answered and failed its check", which
in Go's design fails Start; `true` (unreachable, retried) and falling
through to the network test are equally available answers, and Go gives
none of them. No test covers `is_unreachable` with a short SQLSTATE (the
generator skips codes shorter than two bytes for the error cases,
`postgres_query_gen_test.go.txt`, `zzErrors`).

`CLAUDE.md` ("Where Go leaves a behaviour open, or looks wrong, stop and
report it; do not settle it in Rust") and `PLAN.md` line 56 ("the port stops
on that point and it goes to the founder as a Go finding. It is not settled
in Rust") both forbid this. The `MAPPING.md` row says "Rust returns `false`
there: library code does not panic. Reported as a Go finding", and its
status is `proposed`: the decision is disclosed but there is no record that
the founder made it, and the only place the "report" exists is that row.
The behaviour is built before it is decided. This needs the founder's
answer (or a form that does not answer, such as the function refusing the
input) before it can pass.

### 2. The commit message says things the commit does not do

`git show -s 895257a`:

- "New crate gotoes-postgres with two internal modules and no public item."
  The crate is not new: `git ls-tree -r 90f0b05 crates/gotoes-postgres`
  lists `Cargo.toml`, `public-items.txt`, `public-surface.txt`, `lib.rs` and
  `append_statement_sql.rs` with its tests (slice P3, `dda636c`). After this
  commit the crate has three modules, of which this commit adds two.
- "Differences from the slice's brief, forced by the gate: ...
  public-items.txt holds one empty line because that is what
  scripts/public-names prints for no names". This commit does not touch
  `public-items.txt`; `git log -- crates/gotoes-postgres/public-items.txt`
  shows only `dda636c`.

The rest of the message was checked and holds: the Go commit, the counts
348, 432, 879 and 140 (asserted by the tests, and the regenerated file is
identical), the `version = "0.0.0"` on the path dependency, the
`cfg_attr(not(test), expect(dead_code, ...))` on each module.

## Lesser findings (truth of documentation; would not fail the slice alone)

### 3. The documentation of `is_unreachable` leaves out the rule that is checked first

`error_class.rs` lines 116-123. The comment describes the deadline rule and
then says "When none of those kinds holds, a SQLSTATE decides if there is
one ... and a network error if not". "Those kinds" has nothing to refer to:
the seven kinds of `UNREACHABLE_KINDS` (reference down, no reply, bad
connection, the two ends of file, refused, reset), which return `true`
whatever the SQLSTATE (lines 131-133, Go lines 168 and 174-177 of
`endpoint_reachability.go`), are not named in the comment. Read as written,
an error with `EndOfFile` and SQLSTATE `28P01` would be decided by the
SQLSTATE (`false`); the code returns `true`. The `MAPPING.md` row states
the order correctly.

### 4. `ErrorKind::NoReply` is described as less than Go's `errNoReply`

`error_class.rs` line 20: "A check that did not return within its
deadline". Go, `endpoint_reachability.go` lines 147-149: "a check that did
not return within startCheckDeadline, or that was not sent because an
earlier one has not returned". The second case is left out.

### 5. The slice ID is not in `PLAN.md`

`FACTORY.md` line 7: "Each slice has an ID from `PLAN.md`". `PLAN.md` at
`895257a` does not contain `P2` (nor `P3` or `S1`, already merged). The
commit does not change `PLAN.md`. Not a defect of the code; the record and
the rule disagree.

## Checked and found to agree with Go

- `filter_conditions`: the five conditions in Go's order, the same text,
  parameters added in the same order (the array's elements are evaluated
  left to right); owners skipped when empty or when any element is `*`
  (`containsString`, Go lines 88, 114-121); a set and empty aggregate type
  writes its condition (Go line 94 tests the pointer only); schema types
  only with `include_schema_types` (Go line 100). 348 recorded calls agree.
- `filters_condition`: `TRUE` for a filter with no condition, ` OR ` inside
  one pair of parentheses, `None` for no filters (Go lines 19-38 with
  `FromLatestSchemaType` nil and `boundaries` nil). 432 recorded lists
  agree.
- `classify_reader_error`, `is_write_refusal`: whole-code match, as Go's map
  lookups (Go lines 69-81, 108-115).
- `is_unreachable`: Go's three early returns are merged into one condition;
  each returns `true`, so the order among them cannot be observed. Then the
  SQLSTATE when there is one, then the network kind (Go lines 168-184).
  879 recorded errors agree, for codes of two bytes or more.
- `server_not_accepting_connections` for codes of two bytes or more:
  `starts_with("08")` equals `code[0:2] == "08"`.
- `#[expect]`: the two `dead_code` expectations in `lib.rs` and
  `clippy::struct_excessive_bools` in `error_class/tests.rs` line 27 have
  reasons that hold. No `allow` in the diff.
- No wait, no I/O and no swallowed failure in the slice: both modules are
  pure functions.
- `MAPPING.md` statements about Go checked: `filterConditions` does not use
  its receiver; `health_details.go` holds no set of SQLSTATEs;
  `TestReaderStep_IsFillForAGapFillAndReadOtherwise` exists; a bare
  `context.DeadlineExceeded`, `ECONNREFUSED` and `ECONNRESET` each carry the
  `network` kind in the regenerated golden file.
