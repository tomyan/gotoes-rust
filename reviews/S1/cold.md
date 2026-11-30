Commit: 3893356bd02b04222178b0f3692435dc3649198b
Verdict: fail

Confirm pass of the cold review of slice S1 at `3893356`, against Go `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`. The previous pass, at `d8e026b`, passed; this report replaces it. Since `d8e026b` the only changes outside `reviews/` are one test in `resume/tests.rs`, two `Last-Event-ID` values in `golden/gen/sse_gen_test.go.txt`, a regenerated `golden/sse_internal.json`, and two counts in `table_tests.rs`. No library code changed.

The new test and the new values are correct, and Go agrees with them. The review fails on one statement that the commit made untrue (finding 1).

## What was run

- `scripts/check full` at `3893356` in a scratch worktree, with `CARGO_TARGET_DIR` unset: exit code 0 ("full gate passed"). The shared worktree was not checked out.
- `golden/gen/sse_gen_test.go.txt` from `3893356`, run with the commands in its header in a clean scratch clone of the Go checkout at `9bdd029`. The `sse_internal.json` it wrote is byte for byte the committed file. It holds 2951 stream cases (2 × 1024 + 21 × 43).

## Findings

### 1. `MAPPING.md:138` still says `stream_options` is checked against Go for 2909 cases; the table now holds 2951 (fails the review)

The row for `sse.streamOptions` ends with "Checked against Go for 2909 cases." At `3893356` the table holds 2951 stream cases. `crates/gotoes-server/src/table_tests.rs:131` asserts `2 * 1024 + 21 * 43`, and my count of the regenerated `golden/sse_internal.json` is also 2951. The commit added two IDs for each of 21 configurations (`sse_gen_test.go.txt:226`) and updated the counts in the test, but not this one. The founder approves from this record. The fix is one number.

## Earlier findings and notes, checked against this commit

- Round two's finding (Go said to have no counterpart to `Display` padding): still fixed (`MAPPING.md:141`, `observability/tests.rs:71-73`).
- The four notes of the `d8e026b` report still apply and are still not counted. These are: the default alignment of a width (Go's `%20s` right-aligns, Rust's `{:20}` left-aligns); `Duration` holding values beyond Go's `time.Duration`; the promises `MAPPING.md:138` and `:145` make about the handler slice; and the Go behaviour in handover finding 2 (a configured `FromPrimary` or `AtLeastSequence` is refused on every connection).

## The change since `d8e026b`, checked

- `resume/tests.rs:199-219`: tries 2^k + 7 for k from 63 to 127, bare, with `-`, with `+` and with leading zeros, and numbers of 41, 60 and 100 digits. Each must be refused. Go's `strconv.ParseInt(s, 10, 64)` returns a range error for every one of them (`sse/query_options.go:31-33`), so the test asserts Go's behaviour. The comment states what the test does.
- The two new IDs, `18446744073709551623` and `-18446744073709551609`, are refused by Go in the regenerated table. The refused count `21 * 31` (`table_tests.rs:202`) and the stream count `21 * 43` agree with the 43 IDs and the 31 refusals in the generator.
- No library code, public item, `MAPPING.md` row, `LEDGER.md` row or `FACTORY.md` line changed. No conflict marker.
