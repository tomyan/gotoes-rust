Commit: a7e3dc98de50c40aec91cc399c95e77299a51b5a
Verdict: pass

Cold review of slice B8 (base ec64ed49f91b338b553e3231affe551686352165).
Go reference gotoesdev/gotoes d9c89c7. Go has no client of PROTOCOL.md
section 7 and no server binary, so the reference for behaviour is PROTOCOL.md
section 7 at gotoes-meta a61a75a.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` at a7e3dc9 exited 0 on the first run
("full gate passed"; cargo deny: advisories, bans, licences and sources ok).

## What was checked

1. Decision 83 (a931e1e). `Live::step`
   (crates/gotoes-client/src/stream/live.rs:217-220) sends an event frame
   read while `started` is false to `event_before_start`
   (crates/gotoes-client/src/stream/live/start.rs:82-88), which returns
   `Error::Response`, status 200, with the frame's `data` as the body.
   `started` is cleared by every `connect` (live.rs:176), so this applies on
   the first connection and on every reconnect. Section 7 says the client
   "treats as a malformed response, and does not reconnect after, an event
   frame before the connection's start frame". The code matches it:
   - While opening, `Break(Some(Err))` becomes `pending` and `opened()`
     returns it, so `start()` returns the same error (start.rs:37-38). No
     retry follows.
   - After opening, `next()` returns the error and the reader stops, as it
     does for every other malformed frame.
   - I removed the guard line in a scratch worktree. Four client tests then
     failed: the two new `live_start` tests, the changed first-frame case
     and the changed `live_timing` test. With the guard in place they pass.
2. Removing the "last id received" wording and the `sent` field. Before
   `started` is set on a connection, only a start frame can change
   `last_id`, and `connect` sends `last_id` as `Last-Event-ID`. So when a
   start frame arrives, `last_id` always equals what that connection sent.
   The removed branch therefore could no longer be reached. The claim in
   the comment at start.rs:57-58 and in TIDY.md "2026-12-16, slice B8"
   item 1(a) is true. The mismatch is still tested, with the remaining
   wording, by
   `given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error`
   (tests/client/live.rs:404).
3. Removing the wait reset from `event()`. `wait()` runs only between
   connections, and every event that is yielded now follows that
   connection's start frame, which sets `delay = FIRST_WAIT`
   (start.rs:77). So the removal changes no behaviour. The doc of `step`
   (live.rs:214-216) and the new MAPPING.md text ("after a connection that
   sent a start frame", quoting section 7) are accurate.
4. `start()`'s last arm (start.rs:39-41). While opening, a `Continue` with
   the start still unread loops again, and every `Break(Some)` before a
   start frame is an `Err`. So the arm is reached by no response, as its
   doc now says.
5. The MAPPING.md §7 row notes. Both changed sentences match the code. No
   public item changed. I found no stale wording elsewhere: the
   `QueryStream` rustdoc "Live streams" section names nothing that changed.
6. D7l (11df9c7). I applied the variant
   (`() = forward.closed() => return` in `listen_for_signals`'s
   `select!`):
   - with the test at a7e3dc9,
     `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1`
     failed after 2.03 s;
   - with the test file as it was before 11df9c7, all 27 tests passed.

   The new `drop(signals)` copies the binary:
   `serve_until_signal` (shutdown.rs:41) owns the receiver and drops it
   when serving ends.
7. D7f (a53cb51). I applied the variant (`drop(listening)` in place of
   `listening.recv()...??` in `os_signals`, shutdown.rs:132-134).
   `given_a_signal_raised_as_soon_as_os_signals_returns_then_it_reaches_the_receiver`
   failed in 3 runs of 3, and the other 28 tests passed. It passes without
   the variant. `raise` runs the handler on the calling thread before it
   returns, so the test does close the window it names.
8. nix in place of libc. The workspace sets `unsafe_code = "forbid"`
   (Cargo.toml:32), and no `#[expect]` can lift a `forbid`. `libc::raise`
   is `unsafe`, so the libc dependency the brief allowed cannot be used
   without changing the gate. Spawning `kill` is slower than the window
   (reviews/T20/adversary.md). nix 0.30, with default features off and
   `signal` on, wraps `raise` as a safe function. It is a dev-dependency of
   gotoes-dev-server only. It adds `nix` and `cfg_aliases` to Cargo.lock,
   and `cargo deny` accepts it. The technical reason holds, and nix is the
   smallest choice that keeps the workspace free of `unsafe`. See finding
   1 for the approval.
9. Test time (7199755). In each of the three tests the cases joined with
   `tokio::join!` each use their own table, store, pool or proxy (and clock
   in not_ready_tests.rs). Every assertion, deadline and window is
   unchanged, and no case was dropped. TIDY.md lists the 20 slowest tests,
   with a reason for each one left unchanged.

## Findings

1. A dependency the founder did not approve (Cargo.toml of
   gotoes-dev-server, lines 30-33; TIDY.md "2026-12-16, slice B8" item 2).
   - **What is wrong.** The brief allowed `libc`. PLAN.md decision 22 has
     the lead ask the founder wherever work "adds a dependency". The slice
     added `nix` (and with it `cfg_aliases`) and records it only "for the
     founder to note".
   - **Why it does not fail the slice.** The reason it gives is true (item
     8 above). It changes no behaviour and no public API, and it states
     nothing untrue.
   - **Fix.** Before merge, word the TIDY.md item as a request for the
     founder's approval of `nix` in place of `libc`, not a note. The other
     choice is to get that approval before merging.

No other finding. Two notes that change no verdict:

- The times in commit 7199755's message (cancel 1.06 s, not-ready 0.73 s)
  differ from TIDY.md's "After" column (1.11 s, 0.63 s). The message says
  its figures come from three runs of the three tests, and the TIDY table
  from three whole-suite runs, so both can be true.
- In unreachable_tests.rs:216-217, a failure now reports "a stream did not
  wait" with a tuple of three results, where before it was raised at the
  failing start. The assertion is not loosened. The failing start can still
  be read from the tuple's position.
