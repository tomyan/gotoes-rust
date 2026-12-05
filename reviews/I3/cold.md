Commit: a806511372123a9074d72d4e06cca10b17d62523
Verdict: pass

This is the confirm pass of the cold review of slice I3, at a806511. The base is a2189b5. The first round was at 5100690 and failed with findings 1 to 5. I read `git diff 5100690 a806511 -- crates MAPPING.md`, which covers fix commits 3b3a39f and a806511, against Go at d9c89c7 and `http` 1.6.0.

Gate: I ran `CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` in a clean detached worktree at a806511. It exited 0, with "full gate passed".

## Earlier findings

1. **Resolved.** The documentation now says that only a byte `HeaderValue::to_str` refuses gives `LastEventIdNotText`, and that a tab is text and gives `InvalidLastEventId`. This is in four places:
   - `crates/gotoes-server/src/resume.rs:20-21` and `:32-33`;
   - `crates/gotoes-server/src/request_error.rs:44-47`;
   - the `stream_options` row at `MAPPING.md:197`.

   This matches `is_valid_ascii` in `http` 1.6.0 (`src/header/value.rs:543-545`). The new row in `request_error/tests.rs` checks the variant's status (400), its text, and that it has no source.
2. **Resolved.** The row now says 878 of the 2972 cases: 2040 have no form, and 54 hold a line feed or a NUL. I checked this against `golden/sse_internal.json`:
   - the only values in the `stream` table that `HeaderValue::from_bytes` refuses are `"\x00"`, `"\n"` and `"7\n"`, each of which holds a line feed or a NUL;
   - 2972 - 2040 - 54 = 878.

   The table test now builds the header with `HeaderValue::from_bytes`, so values that hold bytes above 0x7F reach `stream_options` and are checked against Go's 400. `REFUSED` rose from 486 to 522, and `NOT_A_HEADER` fell from 90 to 54. The test asserts that Go refuses each of the 54 it skips.
3. **Resolved.** `crates/gotoes-server/src/observability.rs:26` now names Go's `ObservationType`.
4. **Resolved.** `crates/gotoes-server/src/limits.rs:13-19` now says nothing enforces the limits yet and that the answers are "to be" given. `request_error.rs:22-23` says the same of the handler, which a later slice brings.
5. **Resolved.** Both Go tests are named again:
   - `TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError`, case "non-positive heartbeat", above `given_zero_then_it_is_refused` (`crates/gotoes-server/src/non_zero_duration/tests.rs:23-27`);
   - `TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError`, above the configuration table test (`crates/gotoes-server/src/table_tests.rs:453-456`).

## New findings

None. The diff changes documentation, one `MAPPING.md` row and tests. It changes no library behaviour and no public item.
