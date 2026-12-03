Commit: 5003e4e48bec2887946b37476b177cb1de052e76
Verdict: pass

Second confirm pass of the rows review (founder decision 24) of slice I5a. I read `git diff bdd192e 5003e4e -- MAPPING.md`, checked the two findings of the previous pass against it, and checked the sentences against Go at `d9c89c7`. Seq is out of scope (slice I5b).

## Findings of the first report (rows at `47a37a90d2c4f0646a40f3442812f25f801ababb`)

All four were resolved at `bdd192e`, and `5003e4e` does not change those rows:

1. `ReaderStep::Erase(ErasureReport)`. `ReaderError` has no `erasure` field.
2. `record` returns a whole `ReaderError`, because the crate-private `Retry { BackOff, Then(Next) }` travels in `FailedAttempt`.
3. `ReaderErrorCause` holds one or two values in Go's `errors.Join` order, and `sqlstate()` searches them in the order Go's `errors.As` walks a join.
4. The founder item is `TIDY.md`, "2026-12-03, slice I5a", item 1. The `since`/`at` row points to it, and the decision is still the founder's.

## Findings of the first confirm pass (rows at `bdd192e`)

1. **`readerProblem.record` row (`MAPPING.md:291`). Resolved.** It now says that for the read and checkpoint steps Go passes the value to `health.problemFailed` before it sets `RetryIn` or `Unrecoverable`, and that the tracker reads neither. Both statements are true:
   - Go passes the value at `shared_reader_failure.go:52-53` and `:81-82`, and sets the fields only after that, at `:57`, `:86` and `:112`.
   - `recordFailure` (`health_inputs.go:108-121`) reads `Step`, `Since`, `Err` and `At`, through `describeFirstFailure` and `refusedSource`, and for the erase step the erasure fields. It reads neither `RetryIn` nor `Unrecoverable`.
2. **`erasureProblem`, `eraseExpiredAndReport` row (`MAPPING.md:301`). Resolved.** It now names where each value goes: the measurement in `ReaderStep::Erase`'s `ErasureReport`, the interval in `next`, and the joined cause in `ReaderErrorCause::joined`. This matches `shared_reader_erasure.go:75-84`.

No finding remains that changes behaviour, the public API or the truth of a statement.

## Notes (not findings)

- `ReaderErrorCause::joined` is crate-private. The coordinator has said the built code will make only Go's one join; the cold review of the built slice will check that.
- `gotoes_postgres::Next` is a generic name at the crate root. Decision 22 adopted it.
- The cause's text holds the first value's text as well as being returned from `source()`, so a report that writes the whole chain writes that text twice. The row says so, and decision 23 (c) adopted this shape.
