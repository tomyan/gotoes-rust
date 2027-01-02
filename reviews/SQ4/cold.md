Commit: ca69644d576f04b2fea6acd10e47e0def171ff60
Verdict: fail

Cold review of slice SQ4 at ca69644d (base c466c387, Go 8fb72a1).

Gate: I ran `scripts/check full` in a scratch worktree with its own target directory. Every stage up to and including "wasm lints" passed: 3666 tests passed, and the doc tests and docs passed. The "workers" stage at first failed only because the fresh worktree had no `node_modules` ("wrangler is missing: run npm ci"). I linked the main checkout's `node_modules` into the worktree and ran that stage alone (`node scripts/workers-check.mjs`): exit 0, "every check passed". I did not rerun the mutation gate. The deep-gate log the brief names (`/tmp/claude-0/s/451485134952/scratchpad/deep-gate-ca69644.log`) does not exist, so I could not read it.

What I checked and found right:
- `format_rfc3339` (`crates/gotoes-postgres/src/erasure_overdue.rs:81-116`) against Go's `Time.appendFormatRFC3339`, the fast path `time.Format(time.RFC3339)` takes. Go writes the year with `appendInt(b, year, 4)`, so year -1 is `-0001`. Go writes the zone as `Z` when the offset is 0, and otherwise as `offset/60` minutes truncated towards zero, with the sign of those minutes. The Rust matches both, and the SQLite crate includes the same file by `#[path]` (`gotoes-sqlite/src/lib.rs:106`).
- The wire form: the start line's field order, `after` as 0, N or null, `id: 0`, `id: N` or an empty `id:`, the data line only when a window or time is present, and window ends written in UTC. This matches the removed writers (`routes/query.rs`, `routes/stream.rs`, `routes/window.rs` at c466c387).
- The client readers: the order of checks, the texts, reading only the fields `StartExpected` asks for, a reconnect's data checked to be an object only, and times read through `ErasureConfig` as before. This matches the removed `stream/window.rs`, `historical/start_line.rs` and `live/start.rs`.
- The public items (`public-surface.txt`) match the approved rows. The dev server's order (address, trust, file variable, runtime, open, start, bind), its texts and exit codes, and its one-process-per-file documentation match the Area S row. The served suites mirror `gotoes-postgres`'s three served test files.

## Findings

1. **Brief item 3 (b) is not done, and `TIDY.md` says it is.**
   - `MAPPING.md:820-824` and `MAPPING.md:1185` at ca69644d still name `reader_error_log::READER_ERROR_ESCALATION`, `reader_error_log::problem_escalated`, `reader_error_log::erasure_overdue_alerting`, `reader_error_log::default_log_record` (with the path `reader_error_log/tests/record.rs`) and `reader_error_log::reader_error_message`. The module is `reader_failure_log`: `crates/gotoes-postgres/src/lib.rs:70` has `mod reader_failure_log;`, and the directory is `src/reader_failure_log/tests/record.rs`.
   - `git diff c466c387 ca69644d -- MAPPING.md` only adds the two SQ4 sections; it changes no existing row.
   - `TIDY.md:2195` nonetheless says the slice builds "two fixes: `format_rfc3339` ... and the MAPPING rows that named `reader_error_log`".
   - Fix: rename the module path in those rows to `reader_failure_log`, including the test path, or take the claim out of TIDY.

2. **`StartData`'s documented failure is incomplete, in public documentation and in its approved row.**
   - `crates/gotoes-protocol/src/start.rs:97-98` says "Writing fails for a time whose date in UTC is after 9999-12-31". The `StartData` row in `MAPPING.md` Area B says the same ("a date in UTC after 9999-12-31").
   - Writing also fails for a time whose date in UTC is before 0000-01-01. The write path is `time_text::format`, then `ErasureConfig`, then `gotoes`'s `rfc3339::serialize`, which calls `value.format(&Rfc3339)`. The `time` crate's RFC 3339 formatter refuses any year outside `0..10_000` (`time-0.3.55/src/formatting/formattable.rs:819-821`, `InvalidComponent("year")`).
   - So `StartData::default().with_from_time(datetime!(-0001-06-01 00:00 UTC))` fails with `the time cannot be written as RFC 3339 in UTC`. The server never reaches this, because it clamps to year 0 first (`routes/window.rs`, `from_year_zero`). A user of the public type can reach it.
   - `time_text.rs:63-64`, whose constant this slice made `pub(crate)` for this use, says the same incomplete thing ("a year above 9999").
   - Fix: state both bounds in the doc comment, the row and `time_text::format`'s comment, and add the year-below-0 case to `given_a_time_after_9999_in_utc_then_writing_fails_with_the_time_text` (`start/tests.rs`).

3. **The `MAPPING.md` Area S row on test location is untrue.**
   - The third row of "SQLite as a backend (slice SQ4)" (`MAPPING.md:674`) says the server's tests on the SQLite store are "in `gotoes-sqlite`'s `tests/served/`", and lists "the health route serving `erasure_overdue`" among them.
   - That test is `crates/gotoes-sqlite/src/health/tests/served_tests.rs`, a unit test in the library's test tree, not in `tests/served/`. It needs the crate-private `held_file_store`, `set_overdue` and `database()`.
   - Fix: make the row say where the health test is.

4. **A write failure is swallowed in the stream's start frame** (item 5; does not change behaviour today).
   - `crates/gotoes-server/src/frame.rs:79-92`: `StartFrame::frame` writes the start data with `serde_json::to_string(..).ok()`. On an error it sends the frame with no `data:` line, as its comment says ("were it to, the frame has no `data:` line").
   - Today `open_read` (`routes/window.rs:85`) has already written the same value, so this cannot fail. But if it ever did, a `latest_n` stream would get a start frame without its window rather than an error. The removed code at c466c387 (`routes/stream.rs`, `StartData`) returned an `internal` error body.
   - Fix: keep the string `open_read` already produces (it throws it away at line 85) and write that, or carry the written data in `StartFrame` as the old code carried its `window: Option<String>`. Then no second write exists.

5. **The order of the window's refusals changed** (minor behaviour change).
   - At c466c387 `window_json` checked, in order: `first.seq`, `first.created` (writable), `last.seq`, `last.created`.
   - At ca69644d `checked_window` (`routes/window.rs:127-146`) checks both sequences. The times are checked only afterwards, by the whole-data write at line 85.
   - So a window whose first end's time cannot be written and whose last end's sequence is above `MAX_SEQUENCE` is now refused with the sequence text, where it was refused with the time text. Both are `internal`, and the case needs a store time after 9999 in UTC, so it is far from reachable.
   - The Area B intro says the behaviour of slice Q2's rows "stands". If Q2's row fixes no such order, say so; otherwise check each end's time in `checked_window` as `end_json` did.

6. **A stale comment in shared test support** (item 7).
   - `crates/gotoes-sqlite/tests/support/temp_path.rs:1-3` says `src/open/tests.rs` and `tests/sequences.rs` include the file.
   - This slice adds three more includers: `tests/served/main.rs`, `gotoes-dev-server/tests/sqlite_file.rs`, and `src/health/tests/served_tests.rs` through `crate::open::tests::temp_path`.
   - Fix: update the list, or drop it.

Findings 1, 2 and 3 are statements that are untrue at this commit (and finding 1 is an item of the brief left undone), so the verdict is fail. Findings 4 to 6 do not block on their own.
