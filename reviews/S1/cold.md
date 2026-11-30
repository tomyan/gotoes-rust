Commit: 0435139e00bb54076c0607172eee6344b74a6c19
Verdict: pass

Confirm pass of the cold review of slice S1 at `0435139`, against Go `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`. It replaces the report for `3893356`, which failed on one stale count. Since `3893356` the only changes outside `reviews/` are:

- the `streamOptions` row of `MAPPING.md`;
- the overflow test in `resume/tests.rs`, with a helper and a test of the helper;
- one more ID in `golden/gen/sse_gen_test.go.txt`;
- a regenerated `golden/sse_internal.json`;
- two counts in `table_tests.rs`.

No library code changed.

## What was run

- `scripts/check full` at `0435139` in a scratch worktree, with `CARGO_TARGET_DIR` unset: exit code 0 ("full gate passed"). The shared worktree was not checked out, and the scratch worktree was removed afterwards.
- `golden/gen/sse_gen_test.go.txt` from `0435139`, run with the commands in its header in a clean scratch clone of the Go checkout at `9bdd029`. The `sse_internal.json` it wrote is byte for byte the committed file. It holds 2972 stream cases, of which 672 (21 × 32) are refused.

## Earlier findings, checked against this commit

1. `MAPPING.md:138` said 2909 cases, which was stale: fixed. It now says 2972, which equals `2 * 1024 + 21 * 44` (`table_tests.rs:131`) and the count of the regenerated table. No other stale count (2909, 2951, `21 * 41`, `21 * 43`, `21 * 29`, `21 * 31`) remains outside `reviews/`.
2. Round two's finding (Go said to have no counterpart to `Display` padding): still fixed (`MAPPING.md:141`, `observability/tests.rs:71-73`).

## The change since `3893356`, checked

- `power_of_two_plus_seven` (`resume/tests.rs:199-229`) doubles a decimal string least significant digit first, then adds 7 with carry. No digit can overflow a `u8`: a doubled digit with its carry is at most 19, and a digit plus 7 at most 16. Its test (`:231-240`) holds the right values: 2^10 + 7 = 1031; 2^63 + 7 = 9223372036854775815; 2^128 + 7 = 340282366920938463463374607431768211463.
- The overflow test tries 2^k + 7 for k from 63 to 300, in four written forms, and numbers of 41, 60 and 100 digits. Go's `strconv.ParseInt(s, 10, 64)` refuses each of them with a range error (`sse/query_options.go:31-33`), so the test asserts Go's behaviour. Its comment states what it does.
- The new ID `340282366920938463463374607431768211463` is refused by Go in the regenerated table. The counts `21 * 44` and `21 * 32` agree with the 44 IDs and the 32 refusals there.
- No library code, public item, `LEDGER.md` row or `FACTORY.md` line changed. There is no conflict marker.

## Notes (not counted), unchanged from the `d8e026b` report

1. With a width alone, Go's `%20s` right-aligns and Rust's `{:20}` left-aligns. The comment at `observability/tests.rs:71-73` says "in the same way". Both statements claim only that a width and a precision are honoured, which is true. The test uses `{:>16}`, the right-aligned form.
2. `StreamSettings` holds `std::time::Duration`, which can exceed Go's `time.Duration`. The handler slice must not overflow when it adds a limit to a clock.
3. `MAPPING.md:138` and `:145` make promises about the handler slice (it refuses a header value that is not UTF-8, and trims the value as Go's server does).
4. Go's own behaviour, which Rust copies: a configured `FromPrimary` or `AtLeastSequence` passes `NewHandler` and is refused on every connection. It is for the founder.
