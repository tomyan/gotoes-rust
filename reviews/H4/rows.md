Commit: 0c6b5cc9ba89f7e35dd6f31a5204b572cc76926e
Verdict: fail

Confirm review (founder decision 24) of slice H4's rows: `MAPPING.md`
"### Shutdown (slice H4)" at `0c6b5cc`, and `TIDY.md` "2026-12-14, slice
H4", which the rows cite. The rows-first round (`a6479cb`) failed with
seven findings. `scripts/check` was not run, as instructed: this is a
review of text.

## Round-1 findings, checked against 0c6b5cc

0. **The rows were not in the named commit.** Answered. They are
   committed: `a6479cb`, then `0c6b5cc`.
1. **`end_requests` reused `store_closed` with a reason that the store
   contract contradicts.** Answered. `end_requests` is removed, and no wire
   kind takes a new meaning. The binary now ends late requests by shutting
   down its runtime, which closes their connections with no answer. Section
   6 already says a client reports a cut-off response as an error. The
   proposed section 6 sentence (`TIDY.md` H4 item 2) covers the append whose
   outcome is unknown.
2. **The shutdown state was carried through the `with_` methods.**
   Answered. Clones share the shutdown; a server made by a `with_` method
   has its own, as it has its own settings (row text, and `TIDY.md` item
   3(e)). This matches `Clone` on `Arc<Shared>` and `changed` building a
   new `Shared` (`crates/gotoes-server/src/server.rs:131-145`, 189-195).
3. **The name said "live" but the method also ends the wait.** Answered.
   It is renamed `end_streams_and_waits`, and the row says why both routes
   belong under that name.
4. **What a stream not yet open, or arriving later, gets was left open.**
   Answered. It gets its 200 and is then closed before any frame. The
   observer gets `ConnectionOpened` and then `ConnectionClosed` with
   `RequestCancelled`. A late wait gets 408 at once. `TIDY.md` item 3(b)
   records this, and item 2 proposes the `PROTOCOL.md` text for it.
5. **`end_requests`' message was false for later requests.** Moot: the
   method is gone. The wait's 408 message says the server is shutting
   down, which is true for a wait in progress and for a later one alike.
6. **The binary's 5 s did not cover connection writes, and exit status 1
   gave a reason that is not what happened.** Answered.
   - Step 3 drops every connection and route future through
     `Runtime::shutdown_timeout`. Tasks are dropped at once; the 5 s
     bounds only blocking work. Neither crate starts any: there is no
     `spawn_blocking` or `block_in_place` in `gotoes-server` or
     `gotoes-memorystore`, so "of which the routes start none" holds.
   - "(the store is still closed)" now reads "the store is closed all the
     same".
7. **The cited `TIDY.md` entry did not exist.** Answered. `TIDY.md`
   "2026-12-14, slice H4" exists. It names whose each choice is, and it
   quotes the `PROTOCOL.md` text relied on. I checked the quotes against
   `/home/user/gotoes-meta/PROTOCOL.md` (branch `ccr-db1906cb-kak5qg`,
   sections 6, 7, 9, 10 and 11); they match. It proposes the section 6, 7
   and 9 text to the founder.

## Finding

### F1. Binary row, step 4: the wait for the store's last reference has no stated deadline in one path (item 5)

`MAPPING.md`, the row of the binary at `0c6b5cc` (Shutdown section, third
table row): "4. Closes the memory store, once it holds the only reference
to it (`Arc::strong_count` is 1), that is, once every route has let go."
Exit status 1 is given only "for routes that still hold the store after
the runtime's shutdown". The runtime is shut down only "If [the serve
future] has not returned" (step 3).

The row does not say what happens in the other path:
- the serve future returns within the 15 s, the runtime is not shut down,
  and the count is above 1;
- "once" then reads as a wait with no deadline (`CLAUDE.md`: "Every wait
  has a deadline").

In practice the count should be 1 there: `axum::serve` returns after every
connection task has ended, and the store's erasure task holds a `Weak` to
its inner state, not the `Arc<MemoryStore>`. But the row is the
specification the code will be checked against, and it leaves the choice
to the code.

Fix: one clause. For example, the runtime is shut down in both paths
before step 4, or the count is checked once, with no wait, and above 1
gives exit status 1 with the store closed all the same.

## Checked and found sound

- **Idiom (item 4).** `end_streams_and_waits(&self)` with no return fits a
  call that sets state and cannot fail. The name states what it ends, does
  not stutter, and adds no new public type. The reason given for not
  taking a `CancellationToken` (no `tokio-util` dependency, no new type)
  holds.
- **Close reason.** `CloseReason::RequestCancelled` matches Go's
  `contextCloseReason` (`/home/user/gotoes/sse/handler.go:154-162`).
- **The port's own decisions (item 2) are recorded.** Every choice Go
  leaves open (Go has no shutdown at `d9c89c7`) is in `TIDY.md` H4 item 3
  for the lead, or item 2 for the founder: the 200-then-close, the 408 for
  a late wait, the deadlines, the exit statuses and the runtime shutdown.
- **No item outside the rows (item 3).** The rows add one public method
  and no other public item.

Not a finding of this review: the working tree holds uncommitted changes
in `gotoes-server` (`src/shutdown.rs`, `server.rs`, `routes.rs`, `lib.rs`,
`Cargo.toml`) made before these rows are approved.
