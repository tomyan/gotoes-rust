Commit: c27783c165c673a45fbc383cb79daa0cd0299d45
Verdict: fail

Cold review of slice T14 (base 1d3b20e, Go d9c89c7). Diff `git diff 1d3b20e c27783c`.

## What was checked

- `scripts/check full` at c27783c: exit 0 (2399 tests, 18.3 s).
- `tests/client` run 25 more times on its own: no failure. Test time measured once:
  `tests/client` 1.7 s, the crate 4.45 s (FACTORY.md and TIDY.md say 1.5 to 1.8 s and 5.1 to
  5.6 s; close enough for one run).
- No file under any `src/` changed; MAPPING.md unchanged; no public item added.
- `crates/gotoes-client/Cargo.toml:43`: the only change is `test-util` on the tokio entry
  under `[dev-dependencies]`. The library's tokio entry (`:28`, `["time"]`) is unchanged.
  `gotoes-server/Cargo.toml:44` already enabled `test-util` as a development dependency, so the
  claim in 0e04243 and TIDY item 2 that the workspace build already had it is true.
- No case or assertion dropped. Every removed line outside the `#[tokio::test]` attributes is
  the free-and-rebind code replaced by `Reserved`, or a comment. Assertions were added:
  `retry.rs:107` (the exact starts 0/100/300/700 ms, beside the count, which is kept),
  `live_timing.rs:33` (gaps of 100 ms) and `live_timing.rs:80` (a gap of 400 ms). The earlier
  bounds remain. No `#[tokio::test]` without `start_paused` is left in `tests/client`.
- Cause of the 5 attempts (TIDY "2026-12-07, slice T14" item 1): consistent with the code.
  `attempts_within` sends `GET /v1/events/wait/7`, and the other test sends `POST /v1/events`.
  `may_start` (`src/exchange.rs:29-31`, `<=`) allows starts at 0, 100 and 300 ms for a 450 ms
  deadline, and not at 700 ms. Go's `internal/eventclient/README.md:81` at d9c89c7 says "No
  Built-in Retry", as cited. Not a client defect.
- `Reserved` (`support.rs:164-196`): a socket bound without `SO_REUSEADDR` and not listening.
  On Linux a connect to it gets RST (refused), and neither explicit binds nor ephemeral
  allocation can take the port while it is held. Its doc is true.
- Paused clock and timer ties: none of the cases sits exactly on a boundary of `may_start`
  (deadlines 0, 50, 200, 450 and 850 ms against starts 0, 100, 300 and 700 ms). No server
  pause equals a client deadline in the timing tests, so no result depends on how two timers
  that fire at the same instant are ordered.
- Client-side Nagle: strace of
  `given_an_append_whose_connection_closes_unanswered_then_the_same_request_is_sent_again`
  shows each request sent in one `writev` (headers and body together), so the client's
  `HttpConnector`, which leaves `TCP_NODELAY` unset, does not hit the 40 ms hold that the
  server's `set_nodelay` (`support.rs:222`) avoids.
- Tokio 1.54.1: with auto-advance, the time driver polls the I/O driver with a zero timeout
  and advances only if nothing woke. This is why loopback data already queued in the kernel
  stops the clock moving. TIDY item 2's sentence "Tokio does not move a paused clock while a
  task woken by the socket is waiting to run" is true.

## Findings

1. **`crates/gotoes-client/tests/client/main.rs:6-17` states as a fact something the kernel
   does not guarantee (truth of a statement).** The module doc says the waits are "exact,
   however loaded the machine", because "on a loopback socket ... a write reaches the other
   end before the write returns, so no task is waiting on the socket when the clock moves",
   with Nagle as the "one exception".

   On Linux, a loopback TCP write is handed to the receiver in the NET_RX softirq. That
   softirq normally runs inline when the sender's `local_bh_enable` is reached. When the
   softirq has used up its budget (`net_rx_action`'s budget and time limit, `__do_softirq`'s
   2 ms / 10 restarts), it is deferred to `ksoftirqd`. Under load, which is the condition the
   slice targets, the write can then return before the data is on the receiving socket. On a
   PREEMPT_RT kernel softirqs always run in threads. In that window the runtime finds no ready
   task, the zero-timeout I/O poll reports nothing, and the paused clock jumps to the next timer
   while the bytes are still in flight.

   The usual result is a test that fails wrongly, not one that passes wrongly: a gap or start
   that is not the exact value, or a 5 s `within` deadline. A false pass is possible only in
   tests that assert something has *not* happened by a time, such as `live.rs:188`
   (`timeout(150 ms, opening)` expected to elapse). Even there, it also needs a client defect
   at the same moment.

   TIDY.md item 2 states this honestly ("relies on a loopback write reaching the other end
   before the write returns, which held in every run below"). The comment in `main.rs` makes
   it unconditional and leaves out the consequence. Fix: word `main.rs` as TIDY does. Say the
   paused clock relies on loopback delivery normally finishing before the write returns, and
   that if the kernel defers it, a test fails (or, for an assertion that something has not
   happened yet, may pass); drop "however loaded the machine". The same unqualified sentence
   is in the commit message of fad0290 ("The loopback socket otherwise delivers a write before
   the write returns"). That message cannot change, but the code comment can.

## Observations (no change asked)

- `retry.rs:93`: `received[0]` panics with an index error if the server received nothing.
  The old code reported `0 != 1` from the `assert_eq!` on the count. The test still fails, but
  with a less useful message. Test-only.
- `main.rs:6` says "Every test runs on Tokio's paused clock". The synchronous `#[test]`s in
  `settings.rs` use no clock, so this is harmless.
- TIDY's entry 7 addendum says `retry.rs:116` and `retry.rs:325` "run on the paused clock
  with exact times". They run on the paused clock, but no exact-time assertion was added to
  them (they assert counts). That is accurate if read as "the clock is exact". Rewording is
  optional.
- FACTORY.md's T14 sentence and TIDY item 2's measurements match my one measurement. I did not
  repeat the 1000-run load measurement or the reproduction in item 1.
