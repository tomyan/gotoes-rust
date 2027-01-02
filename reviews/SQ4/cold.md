Commit: 5fc4c44a9f003ea22b951d279c2b45c7dd7233ce
Verdict: pass

Cold review of slice SQ4, confirm pass at 5fc4c44a (base c466c387, Go 8fb72a1). The first pass was at ca69644d (committed in f5b264b4: fail, six findings). This pass checks each of those findings and everything in `git diff ca69644d 5fc4c44a` outside `reviews/`: 8474765e (the answer to this review), c40104d9 (the answer to the fidelity review) and 5fc4c44a (tests for the adversary's round 1 survivors).

Gate: I ran `scripts/check full` in a scratch worktree at 5fc4c44a, with its own target directory and the main checkout's `node_modules` linked in. It exited 0 ("full gate passed"): 3670 tests passed, and the doc tests, docs, dependency check, wasm lints and workers checks passed. I did not run the mutation gate. I also ran the served SQLite shutdown test (`gotoes-sqlite`, `tests/served/shutdown.rs`) 20 times on its own, with a 60 s timeout for each run. None failed.

## Earlier findings

1. **Fixed.** `MAPPING.md:820-824` and the rows of slice E6 now name `reader_failure_log::...`, including the test path `reader_failure_log/tests/record.rs`, which exists. No `reader_error_log` path is left in `MAPPING.md` except where row 820 records the rename. `TIDY.md`'s claim is now true.
2. **Fixed.** `crates/gotoes-protocol/src/start.rs:97-98`, the `StartData` row and `time_text.rs:64` now all state both bounds: before 0000-01-01 and after 9999-12-31 in UTC. `start/tests.rs` checks `0000-01-01 00:30 +01:00` (which is year -1 in UTC) for both `from_time` and the window's ends, and for the start line.
3. **Fixed.** The Area S test row (`MAPPING.md:674`) now names `src/health/tests/served_tests.rs` for the health route's test, and says why it is there.
4. **Fixed.** `open_read` (`routes/window.rs:89-92`) writes the start data once, refuses it `internal` if the write fails, and keeps the text in `Opened::written`. `StartFrame::data` is now `Option<String>` (`frame.rs:66-69`), and `frame()` writes that text, so no second write can fail. When the data holds neither a window nor a time, the frame still has no `data:` line, as before. The query route's start line is still written from `Opened::data` and was already checked in this function.
5. **Fixed.** `from_year_zero` (`routes/window.rs:162-166`) clamps the time, then checks that it can be written. It is called for `from_time` before the window is read, and `checked_window` calls it for each end after that end's sequence check. So the order is the old `time_json`/`end_json`/`window_json` order at c466c387: `from_time`, then the first end's sequence and time, then the last end's sequence and time. The refusal text is the same as the old `not_written` text. The old code's other branch, `internal(&error.to_string())`, could not be reached: once the time had been converted to UTC, the formatter could not fail. New unit tests cover both cross-end orders, the order within one end, and the window counted through a filter/map.
6. **Fixed.** `tests/support/temp_path.rs:1-4` now names every file that includes it with `#[path]`. `src/health/tests/served_tests.rs` reaches it through `crate::open::tests::temp_path`, which is not a `#[path]` include, so leaving it out of the list is correct.

## Changes since the first pass

- Served shutdown test (`gotoes-sqlite/tests/served/shutdown.rs:31-73, 129-150`): it holds a request in progress across the signal by sending all of the body except the last byte. It checks that the serve future has not returned after 100 ms, that the request then completes with `{"seq":3}`, and that the restarted server continues at 4. The module comment and the helper's comment say that the request is held in its body and not in the store, and why. This matches what the code does. The new development feature, `tokio`'s `io-util` (`Cargo.toml:35`), is in the approved dependency row, and the row and `TIDY.md` item 4 now say so.
- Protocol read tests: new cases for `-0`, fractions, exponents and strings in `after`, `count` and `seq`. The module and test comments now say these cases are new in SQ4, not moved. That is correct: the client's old unit test covered only the count against `latest_n` and the limit.
- Client test `live_window.rs:188-212`: a reconnect's start frame whose data is `7` is refused as malformed, with the `StartExpected` text. This agrees with the row.
- `TIDY.md` items 3 to 6 now describe the code as built. Point (d) reports to the founder that a second writer can make appends fail early, before the 1 s busy timeout ends. That behaviour comes from `open.rs`/`connection.rs`, which this slice does not change. It is reported, not settled, as the rules ask.
- Public surface: nothing public changed since the first pass except the wording of `StartData`'s documentation. No new `#[expect]`.

## New findings

None. I found no change in behaviour against Go or against the code at c466c387, no public item outside the approved rows, no hidden failure, and no comment or row that says something the code does not do.
