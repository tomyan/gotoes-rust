Commit: 6de70d97051796a58db96eca2d067791e500ee05
Verdict: fail

Cold review of slice H4 (shutdown), base c0d7a1d (origin/main), Go
reference `d9c89c7`. Go has no server binary and no shutdown code, so
the reference here is the brief, `PROTOCOL.md` (branch
`ccr-db1906cb-kak5qg`), the rows in `MAPPING.md` "### Shutdown (slice H4)"
and `TIDY.md` "## 2026-12-14, slice H4".

`scripts/check full` was run once on this commit. It exited 0 ("full gate
passed").

## Findings

### F1. A stream the shutdown overtakes before authorisation is answered 200, not 401 or 403

`crates/gotoes-server/src/routes/stream.rs:86`:

    let opened = unless_ended(open(&shared, &head, &timing), shared.shutdown.ended()).await;

`open` (`stream.rs:110-133`) does all of these steps:
- `identify(shared, head).await?`, which resolves the caller (401);
- `read_request` (400);
- `read_access(...)`, which resolves and narrows the read scope (403);
- and only then the store's `query_events`.

`unless_ended` puts the shutdown around all four. On an authorised server,
`CallerResolver` and the scope resolver are async, and an application's
resolver may wait on I/O. The race then goes like this:
- A stream request arrives after `end_streams_and_waits` on a kept-alive
  connection, or is in progress when it is called.
- Its resolver is still pending, so `open` is pending.
- The `None` arm (`stream.rs:96-100`) answers it 200, with
  `ConnectionOpened` and then `ConnectionClosed` told to the observer. The
  caller has not been identified, or the server has not decided whether
  it may read.

This breaks `PROTOCOL.md` line 34: "A server that requires identification
and cannot identify the caller must answer 401 with kind
`unauthenticated`". An unauthenticated or refused client sees 200, then a
close with no final frame, and section 7 tells it to reconnect.

The row does not ask for this. It says the 200 goes to "A stream whose
200 has not yet been sent (its store's live query not yet open)". The
method's doc (`server.rs:166-167`) and the handler's doc
(`stream.rs:64-66`) say "a stream whose 200 has not been sent yet is sent
it", which is broader than the row. The wait route gets this right: it
identifies the caller and reads the request before `unless_ended`
(`read.rs:112-121`).

No test covers it. None of the shutdown tests (`routes/shutdown_tests.rs`,
`tests/shutdown/cases.rs`) builds an authorised server.

Fix: put `unless_ended` around the store's opening only (`query_events`),
after `identify`, `read_request` and `read_access`. Add a test with a
pending caller resolver.

### F2. The binary's row and doc say a second signal "during these steps" exits at once, which is not true for steps 3 to 5

What the text says:
- `MAPPING.md`, the binary's row: "A second SIGINT or SIGTERM during these
  steps exits at once with status 1."
- `crates/gotoes-dev-server/src/main.rs:17`: "A second signal exits at
  once with status 1."

What the code does:
- The second signal is acted on only inside `closed_within`
  (`src/shutdown.rs:96-110`), which runs inside `runtime.block_on(serve(...))`.
- Then `main.rs:67` calls `runtime.shutdown_timeout(RUNTIME_DEADLINE)`,
  which can take up to 5 s. This drops the forwarding task of
  `os_signals` (`shutdown.rs:123-141`).
- Tokio's signal handler stays installed and does not restore the default
  disposition. So a SIGINT or SIGTERM from then until exit (the runtime's
  shutdown, the check and the store's close) is caught and ignored.

`TIDY.md` H4 item 4 records this window, but the row and the module doc
state the opposite. Either the code or the text must change. Item 4's own
recommendation (restore the default dispositions before the runtime's
shutdown) would make the text true.

## Checked and found consistent

- Public surface: one new item, `Server::end_streams_and_waits(&self)`
  (`server.rs:182`, `public-surface.txt`). It matches its row: `&self`,
  no return, idempotent through `watch::Sender::send_replace`. Clones
  share one `Arc<Shutdown>`, and `with_` builds a new one
  (`server.rs:65`, `server.rs:141`). It is idiomatic. No other public
  item is new. `Shutdown`, `Ended`, `StreamEnded` and `unless_ended` are
  `pub(crate)`.
- A stream that is already open: `Frames::poll_next` checks the shutdown
  before anything else and fails the body with `StreamEnded`
  (`frames.rs:194-200`). It records `CloseReason::RequestCancelled` once,
  through `close`, and `Drop` does not record it a second time because
  `observing` is taken. No final frame is sent, the store stream is
  dropped with `Frames`, and the client resumes from its last id
  (`tests/shutdown/cases.rs`, first test).
- The wait: the caller is identified and the request read first. Then
  408 `wait_timeout` comes at once, and a store wait that is already ready
  wins because it is polled first (`shutdown.rs` `unless_ended`;
  `read.rs:120-126`). This matches the row.
- Other routes are untouched. An append in progress completes, and
  `serve` returns after it (`tests/shutdown/cases.rs`, second test).
- The binary's steps match the row:
  - 15 s from `StreamSettings::DEFAULT_WRITE_TIMEOUT`, with its source
    stated (`main.rs:43`);
  - 5 s for the runtime, with its source stated (`main.rs:48`);
  - the runtime is shut down on both paths (`main.rs:67`);
  - a single `Arc::strong_count` check, then `close` whatever it found
    (`main.rs:68-69`);
  - exit 0 after a signal, including at the deadline, and 1 for a failure
    or a store still held;
  - `std::process::exit(1)` on a second signal while waiting for the
    serve future.
- `closed_within` turns `Ok(Err(_))` from the serve future into
  `Ended::InTime` (`shutdown.rs:105`). This swallows nothing:
  `WithGracefulShutdown::into_future` in axum 0.8 always yields `Ok(())`
  (`axum/src/serve/mod.rs:149-150`, `344-349`). For the same reason,
  `Ended::Failed` "before a signal" is unreachable with axum, which is
  harmless.
