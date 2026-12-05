Commit: 596178ddd11e5f4e4726533228f31957cf0d7221
Verdict: pass

## Confirm pass at `596178d`

I read `git diff 50874b4 596178d`, leaving out `reviews/`. Two commits change code or text: `3b511d6` (the fixes) and `596178d` (the new test). `scripts/check full` exits 0 ("full gate passed").

### Round-1 findings, checked against `596178d`

1. **Fixed: the `MAPPING.md` row on the buffer replay's filter.** The row now says the replay runs the scripts whose entries are at 1 or above and whose covered watermarks are at 0 or above (51 of 101 scripts, 1881 steps). It says the 21 reads at a position below 0 are not made, and that the state after each is still compared. It says erased sequences below 1 are left out. This matches `has_rust_form`, `run` and `check` in `crates/gotoes-postgres/src/buffer/tests/golden.rs`, and the counts the test asserts.
2. **Fixed: the count of whole records.** The P9 introduction (`MAPPING.md:310`) now says the 3 records whose watermark is -3 are compared on every attribute but the watermark. `596178d` makes that true:
   - `given_the_whole_records_with_a_watermark_below_zero_then_every_other_attribute_is_gos` (`crates/gotoes-postgres/src/reader_error_log/table_tests.rs`) builds each record with the watermark `None`.
   - It compares the level, the message, and every attribute except `watermark`, in Go's order, and asserts there are 3 such records.
   - I checked the golden file: records 12-14 are the only ones with watermark -3. They are also the only ones with a time below the microsecond, attempt 9, a retry of 90 s and overdue ages of 120 s and 180 s, so the test comment is accurate.
   - `TIDY.md` item 2 is reworded to match. The database test `database_tests/reader_error_tests.rs` still leaves the 3 out, and neither `MAPPING.md` nor `TIDY.md` says it covers them.
3. **Fixed: the doc of `ReaderFailure::age`.** The doc (`crates/gotoes-postgres/src/reader_error.rs:100-107`) now matches `reader_error_log.rs`:
   - a recoverable read, fill or checkpoint attempt is written at Error at 5 min or more (`>=`);
   - an erasure run whose overdue age is unknown is written at Error above an hour (`>`);
   - the age is not read for a stopped reader, or for an erasure run that measured its overdue age.

### New in this round

`to_rust_with_watermark` is a test helper: `to_rust` now delegates to it with Go's watermark mapped as before. No library code, public item or row changed apart from the doc comment and the two text fixes. I have no new finding.

## Round 1 at `50874b4` (verdict: fail)

The fixes above answer these three findings.

1. `MAPPING.md:302`: the row said the buffer replay runs only scripts whose entries, positions, floors and watermarks are all at 0 or above. The code filters on entries at 1 or above and on covered watermarks at 0 or above. It runs scripts with reads below 0 and skips those 21 reads (`golden.rs:168`, `:221`, `:262`). It also drops erased sequences below 1 without saying so (`golden.rs:180-185`).
2. `MAPPING.md:310`: the introduction said the Rust values are held to Go's by "15 whole records", but 3 of them (watermark -3) were filtered out in `reader_error_log/table_tests.rs` and `database_tests/reader_error_tests.rs`.
3. `crates/gotoes-postgres/src/reader_error.rs:103-104`: the doc of `ReaderFailure::age` said the age decides Warn or Error in the default log. The level does not depend on the age for `Next::Stopped`, or for an erase attempt with a measured overdue age.

Checked and correct in round 1, against Go `d9c89c7`:
- `Option<Seq>` in the buffer: the order of a position against the floor, the first-above search, eviction, the prefill floor and `stats` (`buffer.go`).
- `ReaderProblem::record` (`shared_reader_failure.go:34-45`).
- The monotonic age: `problem_escalated` and `erasure_overdue_alerting` treat readings taken out of order as Go treats a negative duration (`health_evaluate.go:147-162`).
- The watermark `None` is logged as 0.
- `StoreError` with kind `Other` for `TableNameError`, `ApplySchemaError` and `Error`.
- The buffer's fields are private.
- The public surface matches the approved rows.
- No test was removed.
