Commit: de2088a188c5719da3d437135be0cffc48c54ee6
Verdict: pass

Confirm review of slice H4 at de2088a, base c0d7a1d (origin/main), Go
reference `d9c89c7`. Go has no server binary and no shutdown code, so
this behaviour is the port's own. I read the change since my pass at
269a6e3 (`git diff 269a6e3 de2088a`), and checked the slice again at
de2088a. `git rev-parse HEAD` gives de2088a188c5719da3d437135be0cffc48c54ee6.

`scripts/check full` was run once on this commit. It exited 0 ("full gate
passed").

## Earlier findings

- **F1 (round 1, 6de70d9): a stream overtaken by the shutdown before
  authorisation was answered 200.** It is still answered at de2088a.
  `stream.rs` races only the store's `query_events` against the shutdown,
  after the 401, 400 and 403 checks. The new tests cover the paths next to
  it:
  - a wait whose caller is still being resolved is answered 401;
  - a stream whose read scope is still being resolved is answered 403;
  - a refused request that arrives after the shutdown is answered 400.
- **F2 (round 1, 6de70d9): a second signal was not acted on from step 3
  to exit.** It is still answered at de2088a. `os_signals` and its signal
  thread are unchanged since 269a6e3.

## The change since 269a6e3

- **Library code:** no library file changed. The diff touches only tests,
  the binary's `main.rs`, `MAPPING.md`, `TIDY.md` and the review files.
- **`main.rs`, `close_after`:** it calls `Runtime::shutdown_timeout(deadline)`,
  then `held_by_a_route`, then `store.close()`, then `shutdown_result`.
  That is the same order as before, with `RUNTIME_DEADLINE` passed in.
- **`main.rs`, `serving_result`:** it maps `Ended` exactly as the earlier
  inline `match` did: `InTime` is `Ok`, `AtDeadline` is reported and then
  `Ok`, and `Failed` is `Err`.
- **`main.rs`, `serve`:** it now takes the deadline as a parameter, and
  `main` passes `REQUESTS_DEADLINE`. The `Server` that `serve` holds, and
  with it its reference to the store, is dropped when `serve` returns,
  before `close_after`, as before. Behaviour is unchanged.
- **Tests:** the deadlines are not knobs that exist only for tests. They
  are parameters of private functions, and the binary passes its
  constants (`CLAUDE.md`).
- **`MAPPING.md`:** the binary's row now quotes the second signal's
  message, `gotoes-dev-server: a second signal: exiting at once`. That is
  the string `listen_for_signals` writes, which the binary test in
  `tests/signals/cases.rs` also checks.
- **`TIDY.md` item 2:** the proposed section 9 text now states the
  exception for a store wait that has already returned. The code does
  this, because `unless_ended` polls the wait first.

## Findings

None.
