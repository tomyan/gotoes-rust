Commit: 8a4326674174b5dd8d9124ce65cd85a904636c3a
Verdict: pass

Confirm pass of the cold review of slice P2 (filter SQL and reader error
classes). The slice is `895257a` and `8a43266`, on base `90f0b05`, against
Go `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`. The
earlier report, on `895257a`, was `Verdict: fail`.

## What was checked

- `scripts/check full` run at `8a43266` (the branch head, clean working
  tree): exit code 0 ("full gate passed").
- `golden/postgres_query.json` regenerated from
  `golden/gen/postgres_query_gen_test.go.txt` at `8a43266`, in a scratch
  copy of the Go checkout (`git archive` of `9bdd029`, the commands of the
  generator's header): byte-identical to the file in the commit. The Go
  checkout was not modified.
- `error_class.rs` read again in full against `reader_error_class.go` lines
  25-34, 65-81, 92-115, `endpoint_reachability.go` lines 147-199 and
  `lib/pq` v1.10.9 `error.go` (`ErrorCode.Class`, `ec[0:2]`).
  `filter_sql.rs` is unchanged since `895257a`; read again against
  `query_builder.go` lines 15-38 and 77-125.
- The items of the two modules are `pub(crate)` or private; `lib.rs` has no
  `pub use`; `public-items.txt` is empty. Signatures and derives match the
  rows of `MAPPING.md` section "Filter SQL and reader error classes (slice
  P2)", including the two changed rows. All rows are `proposed`, as in
  every other section of the file.

## The earlier findings, against `8a43266`

### 1. Short SQLSTATE settled in Rust where Go panics: fixed

`server_not_accepting_connections` (`error_class.rs` lines 164-174) and
`is_unreachable` (lines 137-151) now return `Result<bool, SqlStateTooShort>`.
The error is returned exactly where Go panics:

- Go `serverNotAcceptingConnections` (`endpoint_reachability.go` lines
  191-199) answers the five named codes before `code.Class()`; Rust matches
  the same five before taking `as_bytes().get(..2)`. `get(..2)` is `None`
  for fewer than two bytes, where `ec[0:2]` panics, and compares bytes, as
  Go slices bytes: `"é"` (two bytes) is `Ok(false)` in Rust and `false` in
  Go, `"08é"` is `true` in both. The golden file records both.
- Go `isUnreachable` (lines 166-183) reaches the code only after its three
  early returns; Rust returns `Ok(true)` for the same conditions first
  (line 144) and only then calls `server_not_accepting_connections`
  (line 148). The golden file now records `unreachable_panics` for the
  codes `""` and `"8"`, alone and joined with a DNS error, a deadline,
  `io.EOF` and a malformed checkpoint, under the four states of the two
  contexts (30 rows with `unreachable_panics: true`); the table test
  (`error_class/tests.rs` lines 93-131) requires `Err(SqlStateTooShort)`
  for exactly those rows and `Ok` of Go's answer for the rest.
  `classify_reader_error` and `is_write_refusal` do not reach the class in
  either language (map lookups in Go, whole-code match in Rust).

Rust no longer gives an answer Go does not give. What the caller does with
the error is left to the slice that adds the caller, and the `MAPPING.md`
row says so. See note C below for what remains open in the record.

### 2. The commit message of `895257a`: corrected

A pushed commit is not rewritten; the message of `8a43266` states both
corrections (the crate was created by `dda636c`, and `895257a` did not
touch `public-items.txt`). Both corrections agree with `git log`. Of the
message of `8a43266` itself: the counts 396, 490, 957 and 142 are asserted
by the tests and the regenerated file is identical; the generator's added
cases are in the generator as described. The mutation counts (40 mutants,
39 caught) and the list of hand-written wrong implementations were not
re-run in this review.

### 3. Documentation of `is_unreachable`: fixed

`error_class.rs` lines 123-136 now give the rules in the order the code
applies them, naming the seven kinds that decide whatever the SQLSTATE.
(The kinds and the check's deadline are tested in one condition, line 144;
both give `Ok(true)`, so their order cannot be observed.)

### 4. `ErrorKind::NoReply`: fixed

Lines 20-21 now include "or that was not sent because an earlier one has
not returned", as Go's comment on `errNoReply` does.

### 5. The slice ID is not in `PLAN.md`: still so

`PLAN.md` at `8a43266` names `P3` (line 150, added by another slice) and
not `P2`. `FACTORY.md` line 7 says each slice has an ID from `PLAN.md`.
Not a defect of the code or of any statement in the slice; the record and
the rule disagree, as before. It does not decide the verdict.

## Notes that do not decide the verdict

### A. A test comment lists fewer list sizes than the table now holds

`crates/gotoes-postgres/src/filter_sql/tests.rs` lines 126-128: "the cases
of internal/filtercontract and lists of none, one, two, three, five and
twelve filters". Since `8a43266` the generator also writes lists of thirty
and forty filters (`postgres_query_gen_test.go.txt` lines 313-314), and the
test's count is 490. The comment is incomplete, not false: every size it
names is in the table. The same holds, less visibly, for the comment at
`error_class/tests.rs` lines 85-91, which does not mention the errors with
two and three kinds beside a SQLSTATE.

### B. A comment sits on the wrong item

`error_class/tests.rs` lines 133-135: the comment "Go:
endpoint_reachability.go, isUnreachable. Go panics only when the short
SQLSTATE is reached ..." describes the test at line 145 and is written
above the type alias `ShortCase` (line 137). What it says is true.

### C. "Reported as a Go finding" has no record but the row

`MAPPING.md` line 112 says of Go's panic on a short code: "Reported as a
Go finding: what Go should do there is Go's to say." The only place that
report exists in the repository is that row, and the row is `proposed`.
With the Rust form now giving no answer, nothing is built on a decision
the founder has not made; the finding still has to reach the founder, and
the caller slice cannot choose what `Err(SqlStateTooShort)` means until it
has.

## Checked and found to agree with Go

- `filter_conditions`: the five conditions in Go's order with Go's text,
  parameters in the same order; owners skipped when empty or when any
  element is `*`; a set and empty aggregate type writes its condition;
  schema types only with `include_schema_types`. 396 recorded calls agree.
- `filters_condition`: `TRUE` for a filter with no condition, ` OR ` inside
  one pair of parentheses, `None` for no filters. 490 recorded lists agree,
  to forty filters and parameters past `$99`.
- `classify_reader_error`, `is_write_refusal`: whole-code match, as Go's
  map lookups.
- `is_unreachable`, `server_not_accepting_connections`: as under finding 1.
  957 recorded errors, each tried with its kinds in the generator's order
  and reversed, and 142 recorded codes agree; the codes for which Go panics
  are asserted to be `"8"`, `"0"`, `"5"` and `""`.
- `#[expect]`: the `dead_code` expectations on `error_class` and
  `filter_sql` in `lib.rs` and `clippy::struct_excessive_bools` on
  `ErrorCase` (`error_class/tests.rs` line 27, now five booleans) have
  reasons that hold. No `allow` in the slice.
- No wait, no I/O and no swallowed failure in the slice: both modules are
  pure functions, and the one new failure is returned as an error.
- `MAPPING.md` statements about Go checked: the Go tests it names exist
  under those names (`TestQueryBuilder_SingleFilter`,
  `TestQueryBuilder_MultipleAggregateIDs`, the two `TestBuildQuery_*`, the
  two `TestFilterContract_*`, three `TestQueryMatch_*`,
  `TestReaderStep_IsFillForAGapFillAndReadOtherwise`); `health_details.go`
  holds no set of SQLSTATEs; `golden/SOURCE` names `9bdd029`.
