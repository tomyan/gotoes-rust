Commit: b7ff1bfbc0fce6eaff0d8b18e2cf93f6b908731d
Verdict: fail

Cold review of slice T22 (base d532fd89833aa80a80465ff96efaaa231e9c66da, origin/main; Go reference d9c89c7). A test-only slice: no library file changes, no public item, no `MAPPING.md` row.

## Gate

`scripts/check full` in a scratch worktree at the commit, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`: exit 0. The tests stage ran once: 2932 tests run, 2932 passed, 21.4 s. `scripts/commit-check` over d532fd8..b7ff1bf: exit 0.

## Each new test against its survivor

All of these variants were applied together in the scratch worktree, the new tests were run, and the variants were reverted:

- F6b/F6c: `tokio::time::timeout(Duration::from_secs(2), ...)` in place of `within` in `ForwardingStore::called_within` (`crates/gotoes-testkit/src/forwarding.rs:164`). Both new paused-clock cases fail. The 3 s case refuses any fixed timeout other than 3 s, and the 4 s call within a 5 s wait refuses a fixed 3 s, so between them they refuse every fixed timeout.
- L2b/L2c: `Start::Interval` and `Start::LatestOfSchemaType` removed from `live_start::starts_with_no_sequence`. `starts_with_no_sequence_refuses_a_start_by_interval` and `..._by_schema_type` fail, and so does `live_start_runs_each_case`, which now uses `StartAtOne(Interval)`.
- L15: `caught_up` removed from `with_two`. `starts_with_no_sequence_waits_for_the_reader` fails.
- N2: `historical.delay = FIRST_WAIT;` removed from `Historical::open` (`crates/gotoes-client/src/stream/historical.rs:87`). `resume_opening::given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait` fails.
- N5: `self.table.deliver_at(seq, true)` in `LiveStream::deliver` (`crates/gotoes-postgres/src/live_stream.rs:271`). `a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit` fails.
- C4 attempt 11: `FilterMapError` derives without `PartialEq, Eq`, plus a hand-written `PartialEq` that always returns `true`. `given_only_public_items_then_failures_with_different_callback_errors_are_not_equal` fails.

Determinism: with the variants reverted, the 17 selected tests (the new ones and their neighbours) were run 15 times and passed every time. The forwarding cases measure `tokio::time::Instant` on a paused clock, and `called_within` uses `tokio::time::timeout`, so their exact-equality assertions hold. The PostgreSQL case builds its `Store` from `core_store(pool(..), ..)`. `deadpool`'s `Pool::build` does not connect, and `LiveStream::deliver` reaches only `event_of` and `OrderedReader::deliver_at` (`ordered_reader/live.rs:29-34`), which read no table. So the test needs no database. The client case uses the same paused-clock, in-process-server pattern as the 19 cases in `resume.rs`.

No check was loosened. `Fault::StartByTimeAtOne` broke Time, Interval and LatestOfSchemaType together. `Fault::StartAtOne(NoSequenceStart)` breaks each of them alone, and Beginning as well, and each of the four has its own `refused!` case (`fault_tests/live_start_tests.rs:22-25`), so together the faults cover more than the old one did. The test that kept its old name, `starts_with_no_sequence_refuses_a_start_by_time`, now breaks only `Time`, which matches its name. `refused!` checks only that the case fails, as it did before.

Commit kinds: the five `test:` commits change only test files (`*_tests.rs`, `tests.rs`, files under `tests/`). The `docs:` commit changes only `TIDY.md`. The reflow of `serve.rs` is a `test:` commit, not a `tidy:` commit, and that is correct: `scripts/commit-check` does not let a `tidy:` commit change a test file. Its words are unchanged.

## Findings

1. `crates/gotoes-testkit/src/forwarding/tests.rs:462-466`: the comment says something the code does not do. The doc comment reads "On Tokio's paused clock: a wait for calls, a call made later than any fixed wait shorter than it would allow, and a wait that fails." In the plain reading, "it" is the wait for calls (`LONG_WAIT`, 5 s). That is untrue: a fixed wait of 4.5 s is shorter than 5 s and would allow the call at `LATE_CALL` (4 s). The case refuses fixed waits up to 4 s, and the survivor named in `TIDY.md` was 150 ms to 2 s. The other reading ("shorter than the call") is true but says nothing. Also, a `///` comment attaches only to `LONG_WAIT`, but this one describes all three constants. Fix: state what the times are for, for example "a call 4 s into a 5 s wait, later than any fixed wait of 4 s or less allows", and use one `//` comment for the group or one doc comment per constant.

No other finding. Notes that are not findings:
- `resume_opening.rs:14-16` calls `FIRST_RESUME_WAIT` "the longest wait", but the test asserts `waited < FIRST_RESUME_WAIT`, so 150 ms is an exclusive bound. This is a matter of wording, and the TIDY entry says "under 150 ms".
- None of the commit messages records the Go commit. Nothing in this slice is ported from Go. Each new test's comment says it has no Go test ("No Go test" or "New"), and about four in five earlier `test:` commits leave out the Go commit as well.
