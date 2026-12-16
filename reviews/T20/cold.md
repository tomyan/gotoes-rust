Commit: 2464e44477e8e7c9010bf66f68ca78581e350738
Verdict: fail

Cold review of slice T20 (base 545e15b, Go reference d9c89c7, which has no
server binary or shutdown code, so there is no Go behaviour to compare).

## What was checked

- `scripts/check full` at 2464e44: exit 0 (2802 tests, 22.5 s).
- `scripts/commit-check 545e15b 2464e44`: exit 0. Kinds: one `refactor:`
  (c463832, `main.rs` only), four `test:` (test files only), one `docs:`
  (`TIDY.md` only).
- Each survivor's variant applied to 2464e44, the crate's tests run, and the
  variant reverted (working tree clean apart from this report):
  - M2+M3 (`reviews/H4/adversary.md` diff): `..._wait_whose_caller_is_being_resolved_..._401`
    fails (408) and `..._read_scope_is_being_resolved_..._403` fails.
  - M12: `..._stream_whose_caller_is_being_resolved_..._401` fails (and the 403 test).
  - N2 (`reviews/B7/adversary.md` diff): `given_a_second_start_frame_on_a_reconnected_connection_then_it_is_a_response_error` fails.
  - D8, applied as the swap inside `serve_then_close` (the original lines
    are gone after the refactor): `given_an_append_in_progress_at_a_signal_then_serve_then_close_waits_the_requests_deadline`
    fails (took 3.002 s). A swap inside `DEADLINES` is refused by
    `given_the_binary_then_requests_get_15_s_and_the_runtime_5_s` by
    inspection; `main` now passes one constant, so the original swap has no
    place to happen.
  - D7: `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1`
    fails (the child does not exit within 2 s).
- The refactor c463832 changes no behaviour: `serve_then_close` makes the same
  two calls with the same values `main` made. `Deadlines` and `DEADLINES` are
  private to the binary crate; no public item and no `MAPPING.md` row changed.
- Load: `gotoes-dev-server`'s 27 tests and the `live_empty_start` tests run 16
  times with 8 to 12 busy loops on the 4 cores: all passed, each run of the
  dev server's tests about 0.6 s. The three held-resolver tests are
  deterministic: the router is driven in-process on a current-thread runtime,
  so the request's task, woken by `end_streams_and_waits`, runs before the
  test task's 20 ms timer can fire.
- The 100 ms sleep in the D8 test is not needed on an idle machine (20 of 20
  runs passed with it removed); it is a margin, see F1.
- No library code holds test-only behaviour. The environment variable
  `GOTOES_DEV_SERVER_SIGNALS_ALONE` is read only in `src/shutdown/tests.rs`.

## Findings

F1. `crates/gotoes-dev-server/src/tests.rs`, new D8 test and its helper: four
waits and bounds with no stated source, against `CLAUDE.md` ("Every wait has a
deadline, and the code says where the number came from") and the brief's
explicit requirement:
- line 129: `answering` waits 2 s for the routes to answer, with no reason
  for the number (compare `STEP` in `src/shutdown/tests.rs` line 22, or
  `READ_DEADLINE` in `tests/serving.rs`, which state theirs);
- line 173: `std::thread::sleep(100 ms)` after the partial request is written,
  with no comment at all. It stands in for "the server has read the request's
  head", which is what makes hyper's graceful shutdown count the connection
  as in progress; if the head were not yet read when the signal comes, the
  connection would be closed at once and the test would fail on
  `took >= 300 ms`. The code does not say this, or why 100 ms is enough;
- line 182: `recv_timeout(5 s)`, no source;
- line 188: the `took < 2 s` bound, no source (the test's own comment explains
  only that the 3 s runtime deadline must not be waited out).
Fix: a named constant or a comment for each, saying where the number comes
from.

F2. `crates/gotoes-dev-server/src/shutdown/tests.rs` line 22-26: `STEP`'s
stated source is "the store is in memory, so this is far above the time
taken". The new D7 test (`Alone::said` line 267, `Alone::exited` line 285)
uses `STEP` to bound starting a child process (exec of the test binary and
libtest's start-up) and its exit, to which that reason does not apply. The
statement of where the number comes from is not true of this use. Fix: state
the reason for the child process (the 2 s is still ample: the D7 test took
well under 0.6 s under load), or give it its own constant.

F3. `crates/gotoes-dev-server/src/shutdown/tests.rs` line 264: `said` is
documented "Waits up to [`STEP`] for the child to write the line `text`", but
`recv_timeout(STEP)` is called again for every other line the child writes
(libtest's `running 1 test` among them), so the bound is `STEP` per line, not
in total. Harmless here, since the child writes a few lines, but the comment
says something the code does not do. Fix: one deadline computed once
(`Instant::now() + STEP` and `recv_timeout` of what remains), or say "after
each line".

F4. `crates/gotoes-dev-server/src/shutdown/tests.rs` line 230: the child's
`std::thread::sleep(3 s)` has no stated source. Its job (keep the child alive,
polling nothing, past the parent's `STEP` so that a missed second signal shows
as "did not exit") ties it to `STEP`; the code should say so, or write it as
`STEP` plus a margin.

## Notes (not findings)

- `signals_listened_for_alone` is a `#[test]` that returns at once in a
  normal run and so counts as one passing test each run; `TIDY.md`
  "2026-12-16, slice T20" item 2 (c) records it and why a helper binary is not
  possible. In the child, `signals.blocking_recv()` has no deadline of its
  own; the parent bounds it (`STEP`, and kills the child on drop). If someone
  ran the suite with the variable set, that test would wait until nextest's
  10 s timeout.
- The D8 test signals its own process. Under nextest (process per test, which
  `scripts/check` uses) this is safe, as `TIDY.md` item 2 (b) says.
- The TIDY.md section and the survivor markings match the commits.
