Commit: 269a6e324fe582e99c0148a84a57b752069505df
Verdict: pass

Confirm review of slice H4 at 269a6e3, base c0d7a1d (origin/main), Go
reference `d9c89c7`. Go has no server binary and no shutdown code, so
this behaviour is the port's own. I reviewed the whole slice again, and
read the fixes in `git diff 6de70d9 269a6e3`.

`scripts/check full` was run once on this commit. It exited 0 ("full gate
passed").

## Earlier findings (round 1, at 6de70d9)

### F1. A stream the shutdown overtakes before authorisation is answered 200: answered

- **What changed:** `stream` (`crates/gotoes-server/src/routes/stream.rs:86`)
  no longer races `open` against the shutdown. Inside `open`, only the
  store's `query_events` is raced (`unless_ended(query, ...)`). This
  happens after `identify` (401), `read_request` (400) and `read_access`
  (403). `open` now returns `Ok(None)` when the shutdown comes first, and
  the `Ok(None)` arm sends the 200 and then closes the stream before any
  frame.
- **Store errors:** a store error at the start (`start_after`) is still
  reached inside `Frames`. There the shutdown is checked first, as before.
- **New test:** `routes/shutdown_tests.rs`,
  `given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401`.
  It holds the caller resolver, ends the streams, then releases the
  resolver, and asserts 401.
- **Text:** the row, the method's doc, the handler's doc and `TIDY.md`
  item 3 (b) now say that a 401, 400 or 403 still answers the request.
  This is true of the code.

### F2. A second signal is not acted on from step 3 to exit: answered

- **What changed:** `os_signals` (`crates/gotoes-dev-server/src/shutdown.rs`)
  now listens on a thread named `signals`, with a current-thread Tokio
  runtime of its own. That thread does three things:
  - it reports on a channel whether it could listen;
  - it forwards the first SIGINT or SIGTERM;
  - it calls `std::process::exit(1)` at the second, after writing
    `gotoes-dev-server: a second signal: exiting at once`.
- **Why that covers every step:** the serving runtime's
  `shutdown_timeout` does not stop that thread, so the second signal is
  acted on at any step.
- **Removed:** `Ended::Interrupted` and its in-process test.
- **New test:** `tests/signals/cases.rs`,
  `given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once`.
  It runs the built binary and checks for status 1 and that one line.
- **Text:** the row ("at any of these steps") and the doc in `main.rs`
  are now true. `TIDY.md` item 4 is marked done.

## Findings

None that changes behaviour, public API or the truth of a statement.

## Checked again at 269a6e3

- **Public surface:** unchanged since round 1. The one new item is
  `Server::end_streams_and_waits(&self)`, as its row says. It is
  idiomatic.
- **The wait:** the caller is identified and the request read before
  the race (`read.rs:112-121`). A store wait that has already returned
  is answered as it returned, because `unless_ended` polls the wait
  first. The row now says this.
- **The binary's exit statuses:**
  - An address already in use is a bind failure in `serve`. It reaches
    `failed` with status 1 after the runtime's shutdown and the store's
    close, as the row says.
  - A refused address keeps status 2, under slice B1's row
    (`MAPPING.md:424`).
- **Nothing lost on the signal thread:** a failed `forward.send` after
  the serving flow has dropped its receiver does not stop the second
  signal from exiting the process. `Signal::recv` returns `None` only
  when that thread's own runtime has gone, which cannot happen while it
  runs.
- **Deadlines:** 15 s from `StreamSettings::DEFAULT_WRITE_TIMEOUT` and
  5 s for the runtime's shutdown. Each states where its number comes
  from (`main.rs:43`, `main.rs:48`). They are unchanged.
- **Error discarded by `closed_within`:** it discards the serve future's
  `io::Result` and returns `Ended::InTime` (`shutdown.rs`). No failure is
  swallowed: axum 0.8's `WithGracefulShutdown::into_future` always
  returns `Ok(())` (`axum/src/serve/mod.rs:149-150`, `344-349`).
