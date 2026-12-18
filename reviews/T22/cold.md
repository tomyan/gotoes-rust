Commit: e74732dba0b7feb91b2efca7480ff0bcd258f04f
Verdict: pass

Cold review of slice T22, confirm pass (base d532fd89833aa80a80465ff96efaaa231e9c66da, origin/main; Go reference d9c89c7). The first pass, at b7ff1bf, failed on one finding. Since then be939e3 and 0a70b1e change only test files, and e74732d changes only `TIDY.md`. The slice is still test-only: no library file changes, no public item, no `MAPPING.md` row.

## Gate

`scripts/check full` in a scratch worktree at e74732d, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`: exit 0. The tests stage ran once: 2933 tests run, 2933 passed, 20.8 s. No rerun was needed. `scripts/commit-check` over origin/main (d532fd8)..e74732d: exit 0.

## The earlier finding

1. (b7ff1bf) The doc comment over the paused-clock constants in `crates/gotoes-testkit/src/forwarding/tests.rs` said more than was true. **Fixed.** At e74732d, lines 462-464 are one `//` comment over the three constants: "a call made at LATE_CALL satisfies a wait of LONG_WAIT and fails any fixed wait below LATE_CALL; a wait for a call never made fails at exactly its own time, short (WINDOW) or long." Each part is true. `given_a_call_made_late_within_a_long_wait_then_called_within_returns` asserts that the 5 s wait returns at exactly 4 s, so any fixed wait below 4 s would fail it. `given_too_few_calls_then_called_within_fails_when_its_time_has_passed` runs over `[WINDOW, FAILING_WAIT]` (50 ms and 3 s) and asserts `began.elapsed() == wait` for each.

The note on `FIRST_RESUME_WAIT` (`crates/gotoes-client/tests/client/resume_opening.rs:14-16`) is answered too: the comment now calls it "a bound the wait ... stays under", which matches `assert!(waited < FIRST_RESUME_WAIT)`.

## The new changes against the adversary's round-1 survivors

These variants were each applied in the scratch worktree, the tests concerned were run with `--no-fail-fast`, and the variants were reverted:

- F1/F6: `tokio::time::timeout(within.max(Duration::from_millis(100)), ...)` in `ForwardingStore::called_within` (`crates/gotoes-testkit/src/forwarding.rs:164`). `given_too_few_calls_then_called_within_fails_when_its_time_has_passed` fails. A floor of 100 ms is the lowest the adversary named; any floor above 50 ms fails the `WINDOW` run of that case.
- P3: `self.failure = Some(failure.clone());` removed from `LiveStream::deliver` (`crates/gotoes-postgres/src/live_stream.rs:275`). `a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit` fails on its new `stream.ended()` assertion. The comment's "Go: `deliver` sets `failure`" is true: `postgresstore/live_stream.go:148-153` sets `s.failure = err` when the entry does not decode.
- L3: `caught_up` moved before the appends in `with_two` (`crates/gotoes-testkit/src/contract/live_start.rs:57-64`). `starts_with_no_sequence_refuses_the_readers_position` fails, and only that test.
- L4: the appends removed from `with_two`. The same test fails, and only that test.

Because L3 and L4 each make the new `refused!` case fail, the fault `Fault::StartAtCaughtUp` makes `starts_with_no_sequence` fail through the recorded position (sequence 2 against the expected `None`), not through something unrelated to the order in `with_two`.

The fault's mechanism matches its doc comment (`contract/faulty_tests.rs:128-132`). `Faulty::caught_up` records `store.highest()` only under that fault (`faulty_tests.rs:295-300`). `FaultyStore::query_events` passes the recorded value to the stream when the stream opens (`faulty_store_tests.rs:387-395`). `FaultyStream`'s `LiveStart` returns it only where the store's own answer is `Ok(None)` (`faulty_stream_tests.rs:209`). If `caught_up` never ran, the field is `None` and the fault reports no start, as the comment says. The faulty kit is test code (`*_tests.rs`), so the `std::sync::Mutex` and the new `pub(super)` items add no public surface.

Determinism: the 18 selected tests (the forwarding `called_within` cases, the not-JSON cases, the `starts_with_no_sequence` cases and the first-resume case) ran 10 times with the variants reverted and passed every time. The cases that the new changes touch use Tokio's paused clock, the in-memory faulty store, or a `Store` that never connects, as described in the first pass.

## The whole diff from the base

I checked the diff from d532fd8 to e74732d again. The first pass's checks of each new test against its T21, Q1 and C4 survivor still hold: the files they cover have not changed since b7ff1bf, except as described above. Commit kinds: be939e3 and 0a70b1e are `test:` commits and change only `*_tests.rs`, `tests.rs` and files under `tests/`. 444d7e7 and e74732d are `docs:` commits and change only `reviews/` and `TIDY.md`. The `TIDY.md` entry 5 states what be939e3 and 0a70b1e did. Each commit message names the variants it was shown failing against, and those match what I reproduced.

## Findings

None.

Notes that are not findings:
- The name of `starts_with_no_sequence`, "a start by time, by schema type or from the first event reports no start" (`live_start.rs:108`), does not mention `Start::Interval`, which the case also covers. The text dates from before this slice and is unchanged by it.
- As in the first pass, no commit message records a Go commit. Nothing in the slice is ported from Go, and each new test's comment says "No Go test" or "New".
