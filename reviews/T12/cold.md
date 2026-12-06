Commit: 5f16a450f8567184e72685ecc23bb114f67added
Verdict: pass

Cold review of slice T12 (`git diff origin/main...5f16a45`, main at c92c29f), against Go at d9c89c7 and the rows `reviews/T12/rows.md` passed at e94e802. `MAPPING.md` is unchanged between e94e802 and 5f16a45, so the built items are checked against the approved rows as they stand.

## Gate

`scripts/check full` at 5f16a45, run twice by this review:

- First run: exit 1. The `tests` step hit its 30 s cap and nextest sent SIGTERM to four `gotoes-testkit` `contract::fault_tests` tests. The load average was 9.9 on 4 CPUs at the time, with two other `cargo nextest run --workspace` processes from other runs on the machine. This slice does not change `gotoes-testkit`.
- Second run, straight after: exit 0. 2179 tests passed in 19.8 s, `full gate passed` (`/tmp/claude-0/s/315819705380/scratchpad/my-full2.log`).

I judge the gate passed. The first failure was the suite's time cap under outside load, not a test this slice changed.

## Requirements

- **Decision 52.** Met.
  - `stream_options`, `StreamSettings::query_options` and `with_query_options` are removed.
  - `StreamRequestError` is `pub(crate)` with only the two `Last-Event-ID` variants. Its `status`, its `StoreError` impl, the two historical-read variants and `Error::StreamRequest` with its `From` are gone.
  - `public-items.txt` and `public-surface.txt` match.
  - No reference to the removed items is left in `crates/`.
  - The golden table test (`table_tests.rs:277`) still checks the header reading against Go's `streamOptions` (`sse/query_options.go:24-36`), now for every case, including those whose configured options had no form.
  - The two Go handler tests that `resume/tests.rs` dropped are still ported at the route (`routes/stream/request_tests.rs:31`, `:69`).
- **Decision 54.** Met. The wait route refuses a sequence below 1 with 400 `invalid_request` (`routes/read.rs:86-87`; `wait_tests.rs:297-313`). The Go disagreement is recorded as `TIDY.md` "2026-12-06, slice T12" item 1. I checked its Go citations: `memorystore/store.go:151-161` and `postgresstore/wait_for_sequence.go:52`.
- **Decision 55.** Met in `gotoes`, `gotoes-protocol`, `gotoes-server` and `gotoes-client`.
  - `StoreErrorKind::WaitTimeout` (`gotoes/src/error/store_error.rs:57-61`).
  - The protocol pairs it with the `wait_timeout` kind (`gotoes-protocol/src/error_body/kind.rs:166`).
  - The server's error body gives `wait_timeout` for it (`routes/error_body.rs:64`), which is 408.
  - A store error of that kind that comes before the route's limit is answered 408 with the store's text, and one that comes at or after the limit gets the route's text. The test is `wait_tests.rs:417`, with the stand-in `read_support_tests.rs:99`.
  - The client reads 408 `wait_timeout` as `WaitTimeout`.
  - `gotoes-postgres` was off limits, so it still answers its own deadline 500. The approved rows and `TIDY.md` "2026-12-06, slice T12" item 2 state this.
- **TK1 items 5 to 13.** Item 7: no copy of `seq` or `assert_value_type` is left in `gotoes-protocol`, `gotoes-server`, `gotoes-client` or `gotoes-authorise`. The ones left are in `gotoes-postgres` (off limits), `gotoes-projection` (one shared `support.rs`, which item 9 allows) and `gotoes`'s own tests (item 6). The kit depends only on `gotoes`, so taking it as a development dependency raises no two-copy problem of the item 6 kind. I checked the eight `gotoes-postgres` clocks that item 13 counts: all eight exist.

## Findings

None that changes behaviour, public API or the truth of a statement.

## Notes (do not affect the verdict)

1. **`StreamRequestError` keeps parts that only tests read** (`crates/gotoes-server/src/request_error.rs:15-40`).
   - The stream route uses only its `Display` text (`routes/stream.rs:137-138`).
   - These are read only by `request_error/tests.rs`: the split between `InvalidLastEventId` and `LastEventIdNotText`, the `ParseSeqError` it carries, the `std::error::Error` impl with its `source()`, and the derived `Clone, PartialEq, Eq`.
   - Decision 52 allows "made crate-private", and the whole type now is, so I do not count this as a finding.
   - A later tidy could make it a unit refusal with Go's text: Go's `requestError` keeps no reason (`sse/query_options.go:33`). That would also leave no library code whose only reader is a test.
2. **TK1 items settled without a recorded lead decision** (`TIDY.md`, TK1 items 5, 6, 9, 10 and 11).
   - These items are marked "Settled by slice T12". Item 9 makes a choice ("both runs stay").
   - Decision 56 (`PLAN.md`, section 12) asks the lead to record each item it settles as a lead decision in that section, and `PLAN.md` is not changed.
   - If the lead settled them through the slice's brief, the record belongs in `PLAN.md`.
3. **"Reported to Go" in the wait row of `MAPPING.md`.** The row says the sequence-below-1 disagreement is "reported to Go". `TIDY.md` "2026-12-06, slice T12" item 1 says "To report to Go", so the report is written but not yet sent. The row was approved at e94e802. Its wording could say "recorded for Go".
4. **A line citation** (`TIDY.md`, TK1 item 13). It cites `fill_tests.rs:29` for `HeldInstant`. The struct is at line 27; line 29 is its `impl Clock`. The other clocks are cited at their `struct` line.
