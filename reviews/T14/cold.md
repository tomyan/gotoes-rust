Commit: 2840e74ec6970e592c048f0b19a7485358018cfc
Verdict: pass

Confirm pass of the cold review of slice T14 (base 1d3b20e, Go d9c89c7). First pass at c27783c:
fail, one finding. What changed since: `git diff c27783c 2840e74` (ccdbfa5, a `test:` commit
answering `reviews/T14/adversary.md` and the cold finding; 2840e74, a `docs:` commit to TIDY.md;
db8d274, the first reviews).

## What was checked

- `scripts/check full` at 2840e74 (CARGO_BUILD_JOBS=4): exit 0, 2403 tests (2399 before plus
  the four new tests in `live_timing.rs`).
- `tests/client` run 20 more times on its own (nextest, 120 s timeout each): no failure.
- Over the whole slice, `git diff 1d3b20e 2840e74` changes no file under any `src/` and does not
  change MAPPING.md. No public item was added or changed, so items 1 to 4 of the list
  (behaviour against Go, behaviour Go leaves open, rows, idiom) have nothing new to check. My
  first report's checks of `Reserved`, `start_paused`, the `test-util` dev-dependency,
  `TCP_NODELAY` and the cause of the five attempts still hold. None of those files changed
  after c27783c.

## The earlier finding

1. `crates/gotoes-client/tests/client/main.rs:6-21` (the paused clock claimed exact "however
   loaded the machine"): **answered.** The doc now says the exactness relies on a loopback
   write reaching the other end before the write returns, that Linux usually does this but
   does not promise it (heavy network load, a real-time kernel), and that the clock can then
   move with bytes in flight and a test fails, "as a rule" by passing a deadline or by an exact
   time that differs. It cites the measurements in TIDY.md. "As a rule" leaves room for the
   rare false pass I described, so the doc no longer states something the kernel does not
   guarantee.

## The new tests (ccdbfa5)

Each asserts only what the code and the rows state, and each is deterministic on the paused
clock.

- `live_timing.rs:120` `given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again`
  asserts gaps of 100, 100 and 100 ms. Section 7 live stream row (MAPPING.md:1058): "the last
  `id` received (start frame or event frame) ... the wait starting at 100 ms again after a
  connection that sent a frame with an `id`". Code: `src/stream/live.rs:205`, where
  `Frame::Start` sets `self.delay = FIRST_WAIT`. Each start frame carries the `Last-Event-ID`
  sent (0), so `live.rs:197`'s check does not refuse it. In a worktree I removed that reset
  and this test failed (the only failure of 148), so the test does what its commit says.
- `live_timing.rs:135` (an event with no start frame on a reconnect, gaps 100 and 100 ms): the
  same row ("start frame or event frame"). An event frame resets the wait. The third
  connection's start frame repeats the last id (2).
- `live_timing.rs:149` (200 responses with only a `gotoes.progress` frame, which has no `id`,
  gaps 100, 200 and 400 ms): by the row, only a frame with an `id` resets the wait. Neither the
  200 nor `Frame::OtherControl` (`live.rs:217`) resets it, and `next_wait`
  (`src/reconnect_waits.rs:14`) doubles it.
- `live_timing.rs:164` (a 503, then a connection closed unanswered (`Step::Hang`), gaps 100,
  200 and 400 ms): by the row, a 5xx and a connection that breaks are made again on the
  doubling wait. `Step::Hang` returns at once (`support.rs:257`), so no request timeout comes
  into the gap.
- `retry.rs:128` asserts that the call returns at the start of its last attempt. Code:
  `src/exchange.rs:94-101` returns the failure at once when `may_start` refuses the next wait,
  with no sleep after it. The retries row (MAPPING.md:1045) says no attempt starts once
  `retry_deadline` has passed, and that the last attempt's `TransportError` is returned. It
  states no wait after the last attempt, so the test settles nothing the row leaves open.
  `Step::Hang` fails each attempt at the instant it starts.
- Determinism: every server step is immediate or a `Pause` on Tokio's clock, and every gap is a
  client wait on that clock. No gap equals another timer's deadline, so no result depends on
  the order of two timers that fire at the same instant. `received[0]` is now
  `received.first().expect(...)`, which answers my first report's observation.
- The TIDY.md changes (entry 7's addendum and item 2 of "2026-12-07, slice T14") describe these
  tests accurately. The addendum now says which tests assert exact times, which answers my
  first report's observation on it.

## Findings

None.

## Observations (no change asked)

- `main.rs:6` still says "Every test runs on Tokio's paused clock". The synchronous `#[test]`s
  in `settings.rs` use no clock. This is harmless.
- At review time the working tree had an uncommitted change to `reviews/T14/fidelity.md` that
  I did not make. This review is of the commit 2840e74, not of that change.
