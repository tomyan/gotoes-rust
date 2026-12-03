Commit: bdd192ef4e07cfce8e5c19ae77f7ef4c6623d5cc
Verdict: fail

Confirm pass of the rows review (founder decision 24) of slice I5a. I read `git diff 6f6d9f8 bdd192e` (`MAPPING.md`, `TIDY.md`) and checked each finding of the first report (rows at `47a37a90d2c4f0646a40f3442812f25f801ababb`) against the new rows, with Go at `d9c89c7`. Seq is out of scope (slice I5b).

## Earlier findings

1. **`ReaderStep`: the stated reason for fieldless variants was false. Resolved.** The new row is `ReaderStep { Read, Fill, Checkpoint, Erase(ErasureReport) }` (`MAPPING.md:288`). It still derives `Copy, Hash, Eq` and has a `const fn as_str`, and `ReaderError` no longer has an `erasure` field (`:283`). A value can no longer carry erasure data for another step or lack it for the erase step, and the row now says this, which is true. `ErasureReport` keeps `#[non_exhaustive]`, which does not stop the enum deriving these traits.

2. **`ReaderProblem::record` returned a `ReaderError` that broke the rows' own rules. Resolved in the shape; one sentence in the row is false (new finding 1).** `FailedAttempt` now carries a crate-private `retry: Retry { BackOff, Then(Next) }` and a `step` that, for the erase step, holds the report. `record` therefore returns a whole value: `BackOff` gives `Next::RetryIn(reader_retry_delay(back-off after this attempt))`, Go's `shared_reader_failure.go:57` and `:86`. `Then(..)` gives the erasure's interval (`shared_reader_erasure.go:81`) or `Stopped` (`shared_reader_failure.go:112`). The behaviour Go's callers produce is kept.

3. **`ReaderErrorCause`: the erase step's joined cause and how its SQLSTATE is found were not stated. Resolved.** The row (`:287`) now says all of these, and each matches Go:
   - The cause holds one value, or two for Go's `errors.Join(runErr, measureErr)` (`shared_reader_erasure.go:75-77`), in that order, made by the crate-private `joined`.
   - `source()` is the first value, and `errors()` gives every value.
   - The text is Go's `Err.Error()`, which for a join is the two texts separated by a line feed, as Go's `errors.Join` writes them.
   - `sqlstate()` searches the first value's chain and then the second's, which is the order Go's `errors.As` walks a join.
   - The row says where the text comes from: it is written by `driver_error::cause_text` from the same values, because the driver writes a server error as `db error` where lib/pq writes `pq: ` and the server's message.

   `#[non_exhaustive]` is not needed, because the fields are private.

4. **`since`/`at` had no founder item. Resolved.** `TIDY.md` has "2026-12-03, slice I5a" item 1, which names the three choices and asks for a decision before the `ReaderError` row is approved and before the shared reader is built. The row (`:286`) points to it. The question itself is still the founder's to answer.

## New findings

1. **`readerProblem.record` row (`MAPPING.md:291`): "Go's health tracker and report read the value only after the caller has set the fields" is not true for the read and checkpoint steps.**
   - In `handleReadFailure`, Go passes the value to `r.store.health.problemFailed` straight after `record` (`shared_reader_failure.go:52-53`). That is before `stopIfUnrecoverable` sets `Unrecoverable` (`:54`, `:112`) and before `RetryIn` is set (`:57`). `checkpointIfDue` does the same (`:81-82`, then `:86`).
   - Only the erase step sets its fields before health reads the value (`shared_reader_erasure.go:80-86`).
   - The Rust shape is still correct: health reads neither `RetryIn` nor `Unrecoverable` (`health_inputs.go:108-121`, `health_details.go:18-24`), so a whole value gives it the same answer. That is what the sentence should say.
   - Change: for example, "Go's health tracker reads the value from the read and checkpoint steps before `RetryIn` and `Unrecoverable` are set, and reads neither; the report reads it after."

2. **`erasureProblem`, `eraseExpiredAndReport` row (`MAPPING.md:301`): "`ReaderError` already has the fields they set" is now stale.** After finding 1 above was resolved, `ReaderError` has no erasure fields: the measurement is `ReaderStep::Erase(ErasureReport)`, and the interval is `next`. Change: for example, "`ReaderStep::Erase` and `ReaderError::next` already hold what they set."

Both findings are about the truth of a row's notes; neither changes behaviour or the public shape. Once they are corrected, I have nothing left to report on these rows.

## Notes (not findings)

- `ReaderErrorCause::joined(self, ..)` is crate-private, and nothing in the row stops it being called twice, which would give three values. The row says "one or two". Go's `errors.Join` takes any number, so this needs no row change; the built code should make only Go's one join.
- The two earlier notes stand. The name `Next` is generic at the crate root, but decision 22 adopted it. The cause's text holds the first value's text, which the row states and decision 23 (c) adopted.
