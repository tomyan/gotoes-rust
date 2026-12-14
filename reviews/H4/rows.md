Commit: a6479cb4ddfdf3da99df08be0b927b0e0d7691cf
Verdict: fail

Rows-first review (founder decision 24) of slice H4: `MAPPING.md`, section
"### Shutdown (slice H4)", three new rows (`Server::end_live_requests`,
`Server::end_requests`, the `gotoes-dev-server` shutdown). The Go reference
at `d9c89c7` has no shutdown code, so items 2 and 4, and item 1 against the
Go store contract the rows lean on, are what is checked. `scripts/check`
was not run, as instructed: this is a review of text.

## 0. The commit reviewed

The rows are in `a6479cb`, whose only change from `origin/main`
(`c0d7a1d`) is the ten lines of `MAPPING.md`. This review first read them
from the index before that commit landed; the text in `a6479cb` is the
same, line for line (lines 478 to 486). `a6479cb` changes no other file, so
there is still no `TIDY.md` entry (finding 7).

## 1. `end_requests`: `store_closed` is not what a closed store returns for these routes (items 1, 2, 7)

`MAPPING.md` row `Server::end_requests` (staged line 485) answers every
request still in progress with 503 `store_closed`, and gives as the reason
"`store_closed` because the store is about to be closed and a request a
moment later would get it". That holds only for a live query. Go's store
contract says appends and historical reads go on working after `Close`:
`/home/user/gotoes/internal/testutil/store_lifecycle_contract.go:13-17`
("after Close gotoes.ErrStoreClosed. Appends and historical reads need
neither"). `ErrStoreClosed` is documented as returned "by Next on a live
stream" only (`/home/user/gotoes/errors.go:21-22`). The Rust memory store is
the same: `crates/gotoes-memorystore/src/lifecycle.rs:139-147` ("Appends and
historical reads still work"). So a request "a moment later" to an append,
a batch, `GET /v1/events/{seq}` or a historical query would not get
`store_closed`. The stated reason is false.

`PROTOCOL.md` section 10 pairs `store_closed` with Go's `ErrStoreClosed`,
and a client turns it back into that typed error (`ErrorKind::store_error_kind`,
`Refusal`'s `StoreError::kind` gives `StoreErrorKind::StoreClosed`). After
this slice, a remote append could return `StoreClosed`, which no Go store
returns for an append. That gives the wire kind a new meaning. It is a
protocol decision the port makes for itself (item 2), and it goes to the
founder with a `PROTOCOL.md` proposal, as the row already does for the
section 7 sentence. The row records only the section 7 change as a
proposal. Either take the choice of kind to the founder, or use a kind whose
documented meaning fits (for example `internal`, or a new kind, both of
which also need `PROTOCOL.md`). The row should not state a reason the store
contract contradicts.

## 2. `end_live_requests`: one shutdown state shared through the `with_` methods (item 4)

Staged line 484: "One state is shared by the server, its clones and every
server made from them by the `with_` methods". Today each `with_` method
builds a new `Shared` (`crates/gotoes-server/src/server.rs:131-145`,
`changed`), so a server made by `with_` does not share state with the one it
came from. The row adds one piece of mutable state that the `with_` methods
carry over. This is hidden coupling between values that otherwise look
independent. An application that builds two routers from one base
(`base.clone().with_authorisation(..)` for the public port and
`base.clone()` for an internal one) cannot end one without ending the
other, and the type does not show it. A builder-style `with_` method that
returns `Self` should not keep a live link to its input.

The idiomatic shapes are:
- a handle the server hands out, which states the sharing in its type
  (for example `Server::shutdown_handle(&self) -> ShutdownHandle`, `Clone`,
  with the two methods on it); or
- state shared only by `Clone` of the same `Server`, with each `with_`
  method starting a new state.

The row's argument for no new type ("no new public type") does not
outweigh behaviour that a reader of `with_limits` would not expect. If the
founder keeps the sharing, the row should give the reason, and the doc of
each `with_` method has to say it.

## 3. "live requests" includes the wait route (item 7, item 4 names)

`end_live_requests` also answers `GET /v1/events/wait/{seq}`. In
`PROTOCOL.md`, "live" names the section 7 stream ("## 7. Live stream", "A
client's live `QueryEvents`"). The wait is a section 9 operation, and the
name does not say it covers waits. A name that matches what the method
ends (long-running requests, or streams and waits), or a doc line that
says so in the first sentence, is needed. The row's text is accurate; the
name is not.

## 4. A stream or wait that arrives after the call: what it gets is left open (item 2)

Staged line 484: "Every stream or wait that arrives later is ended the same
way." For a stream this does not say whether the 200 and its headers are
sent before the connection is closed:
- if they are, the observer gets `ConnectionOpened` and then
  `ConnectionClosed`;
- if they are not, the client sees a broken connection with no response.

Both make the client reconnect, but the observations and what the client
sees differ. This also applies to a stream already in progress that has
not reached its 200 (it is waiting for the store to resolve its start).
The row has to say which happens.

## 5. `end_requests`: its message is false for a request that arrives later (item 7)

Staged line 485: requests "now and later" are answered 503 "with a message
saying that the server shut down before the request finished and that it
may have taken effect". A request that arrives after `end_requests` has
not started, so it cannot have taken effect. The message is true only for
a request that was in progress when the call was made. The row should give
the later request a message that is true, or say why one message serves
both.

## 6. The binary: the 5 s after `end_requests` assumes connections close at once (items 5, 7)

Staged line 486: "The 5 s is for the routes to answer once `end_requests`
has ended them, which they do at once". It also treats the serve future
not returning within 5 s as "routes that have not let go of the store".
Two problems:
- `axum::serve` returns when every connection has closed, not when every
  route has let go of the store.
- The 503 that `end_requests` writes, or a historical query's `store_closed`
  line, goes through `WriteTimeoutListener`. A write to a client that has
  stopped reading can take up to the write timeout of 15 s
  (`StreamSettings::DEFAULT_WRITE_TIMEOUT`) to fail.

So the routes can have let go while `serve` has not returned, and the
binary then exits 1 with a reason that is not what happened. Either the
second wait has to cover the write timeout (the row's own budget argument
allows 15 + 15 = 30 s only at the very edge of Kubernetes' 30 s default,
so this is a real trade-off for the founder), or the row has to say that
exit status 1 means "connections still open", not "routes still hold the
store".

The parenthesis "(the store is still closed)" reads as "the store stays
closed". The intended meaning seems to be "the store is closed all the
same"; the wording should say that.

## 7. The `TIDY.md` entry the rows cite does not exist (items 2, 7)

The section says "each choice is recorded in `TIDY.md` '2026-12-14, slice
H4'", and that the section 7 sentence is "a proposal for the founder in
`TIDY.md`". `TIDY.md` has no H4 entry, either in `HEAD` or in the index
(the only staged change is `MAPPING.md`). Every behaviour here is the
port's own (Go has none at `d9c89c7`), so the record for the founder is
the one place these choices go up for decision:
- the 408 for a wait;
- `RequestCancelled` as the close reason;
- `store_closed` (finding 1);
- the 15 s and 5 s;
- the exit statuses;
- the second signal.

It has to exist before the rows are approved.

## Checked and found sound

- `CloseReason::RequestCancelled` for a stream the server ends matches
  `contextCloseReason` (`/home/user/gotoes/sse/handler.go:154-162`), which
  reports `request_cancelled` for a cancelled context that is not a
  deadline.
- Closing with no final frame, so the client reconnects from its last
  `id`, is consistent with `PROTOCOL.md` section 7's client rule. Adding
  shutdown as a third case of the "closes the connection without a final
  frame" sentence is correctly recorded as a proposal (once finding 7 is
  fixed).
- `&self` with no return value fits a call that only sets state and
  cannot fail. Avoiding a `tokio-util` dependency is a fair reason not to
  take a `CancellationToken`, apart from finding 2.
- The `historical query ends with an error line` rule follows section 6's
  `{"error":{...}}` last line.
