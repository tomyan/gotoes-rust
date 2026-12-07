Commit: fbde8dc77cbe303cd101a5bc510676b334c8c536
Verdict: fail

Rows review (founder decision 24) of slice C3's proposed rows, at fbde8dc (base 4937d00): `MAPPING.md` area S, the section "Authorisation, the observer and the write timeout (slice C3)" (`:438-462`); the area S rows changed to point to it (`:377`, `:379`, `:382`, `:421`); area C's row of `WriteGrant::authorise` and `EmptyOriginActor` (`:303`); and `TIDY.md` "2026-12-07, slice C3" (`:885-899`). Go reference: gotoesdev/gotoes d9c89c7, `sse/config.go`, `sse/handler.go`, `sse/writer.go`, `sse/observability.go`, `authorise/client.go`, `authorise/filters.go`, `authorise/filter_map.go` and the tests of `sse` and `authorise`. No code is reviewed, and the gate was not run.

"Compiled" below means I compiled the rows' signatures in a stand-in crate (`/tmp/claude-0/s/463686210341/scratchpad/c3rows`: edition 2024; axum 0.8.9 with `http1` and `tokio`; `http` 1; tokio with `time`, `net`, `rt`, `macros`; path dependencies on `gotoes` and `gotoes-authorise`; `private_bounds` and `private_interfaces` set to deny). These compiled without warnings:
- `caller_fn` and `impl CallerResolver for CallerFn<F>`, written as the row gives them. `Fut`, `C` and `E` are constrained through `F`'s and `Fut`'s projections. A closure `|parts: &Parts| { let h = parts.headers.get(..).cloned(); async move { .. } }` is accepted, and its `C` unifies with `read_scope_fn`'s `&String`.
- `Server::with_authorisation` with the row's bounds, storing a crate-private `Arc<dyn Erased>` built from a generic holder, with no private-bounds lint.
- `impl<L: axum::serve::Listener> axum::serve::Listener for WriteTimeoutListener<L>` with `Io = WriteTimeoutIo<L::Io>` (holding an `Option<Pin<Box<tokio::time::Sleep>>>`, so `Unpin + Send + 'static`), passed to `axum::serve` with a `TcpListener`.
- `tokio::io::AsyncRead` and `AsyncWrite` need no tokio feature (`tokio-1.54.1/src/io/mod.rs:209-216`); `duplex` needs `io-util`. The dependencies row (`:462`) is correct.

I could not read `PROTOCOL.md` either. The rows' statements about section 3 (401 and 403) and section 9 (health outside authorisation; an event outside the read scope answered as one that does not exist) are unverified here, as `TIDY.md` C3 item 1 says. The lead must check them.

## Findings

### F1. The write timeout restarts on any progress and is not capped by the connection's maximum duration (behaviour differs from Go; `:458`)

The row (`:458`) says: "`WriteTimeoutIo` fails a write or flush that has waited `timeout` without completing ... A wait counts from the first poll that could not write, and ends when a write completes."

Go sets one absolute deadline per frame: `deadline := time.Now().Add(timeout)`, capped by the stream context's deadline (`sse/writer.go:13-17`). The whole `Write` and `Flush` of the frame must finish before that deadline (`:22-31`). Go documents the cap: "The deadline is also capped by MaxConnectionDuration" (`sse/config.go:36-39`). A `net.Conn` deadline is absolute, so a partial write does not extend it.

Under the row, a partial `poll_write` that completes ends the wait. A client that reads a few bytes in each interval shorter than `write_timeout` therefore never trips it. While `hyper`'s write buffer is full it does not poll the body, so the route's own check of `max_connection_duration` (on a poll, or by a timer whose wake leads to no body poll) does not run either. Such a client holds the connection and the store's stream with no bound. Go's per-frame deadline closes it within `write_timeout`, and never later than `MaxConnectionDuration`.

The row also states, as a choice, that "a stalled connection past `max_connection_duration` ends at the write timeout and reports `MaxDuration`". That is a second difference from Go's cap. `TIDY.md` C3 item 9 does not name either difference.

What to change:
- Make the row's deadline match Go's: it runs from the first write that could not complete, and is not reset until the data handed to the connection has been flushed (`poll_flush` returns `Ready(Ok)`). A partial write must not reset it.
- State how the cap at `max_connection_duration` is kept, or record its absence as a founder item in `TIDY.md` C3 item 9, together with the per-frame and per-connection difference.

### F2. One Go setting becomes two independent values (public API shape; `:457`, `:458`, `:459`, `:418`)

Go has one `Config.WriteTimeout`. The rows give it two homes:
- `WriteTimeoutListener::new(listener, timeout)` enforces it (`:458`).
- `StreamSettings::write_timeout` is read only to infer the close reason `WriteTimeout` (`:457`).

Nothing ties the two together. The development binary passes `StreamSettings::DEFAULT_WRITE_TIMEOUT` (`:459`), not the server's `stream_settings().write_timeout`. `TIDY.md` C3 item 9 accepts that an application whose listener timeout differs gets the wrong reason, but that misreport comes only from this API shape.

What to change: take the timeout from the one place it is configured. For example, build the listener from the settings (`WriteTimeoutListener::new(listener, &StreamSettings)`), or have `Server` make it. The development binary's row then follows. If the founder wants the two kept apart, say why in the row.

### F3. `EventSent` and `HeartbeatSent` count frames handed to `hyper`, not frames written, and this is not put to the founder (behaviour differs from Go; `:456`)

Go observes `EventSent` and `HeartbeatSent` only after `writeFrame` returns with no failure, which is after the write and the flush (`sse/handler.go:99-103`, `:122-126`). The row says the port observes them "when the frame is handed to the HTTP server".

`TIDY.md` C3 item 10 says `hyper` buffers up to 16 frames before it stops polling the body. In the slow-reader case (`TestHandler_GivenSlowReader_...`), the port therefore reports up to 16 `EventSent` for frames that never reached the client. Go reports none for them. This changes what an application's metrics count.

The row records the difference, but `TIDY.md` C3 item 9 puts only the close-reason inference and `WriteError` to the founder. What to change: add this difference to item 9, or a new founder item. In the row, state that `EventSent` and `HeartbeatSent` count frames buffered for writing, not frames delivered.

### F4. `WriteGrant::authorise` is named for a check it does not make (idiom and truth; `:303`, `:446`)

The method does not decide whether the parameters are allowed by the grant. It refuses an empty origin actor and otherwise overwrites the owner, the origin and the namespace. The C3 section itself calls this "stamps the event" (`:446`). The method was crate-private until now, so its name was not public API. Making it public makes the name part of the API.

What to change: name it for what it does, for example `WriteGrant::stamp`. Change the rows that name it (`:303`, `:446`) and `TIDY.md` C3 to match.

### F5. `WriteTimeoutIo`'s impls are bounded by both I/O traits (idiom; `:458`)

The row gives `AsyncRead` (passed through) and `AsyncWrite` together "for `T: AsyncRead + AsyncWrite + Unpin`". A wrapper's `AsyncRead` impl should need only `T: AsyncRead + Unpin`, and its `AsyncWrite` impl only `T: AsyncWrite + Unpin`, as tokio's own wrappers are bounded. Compiled: with split bounds, the type still meets `Listener::Io`.

What to change: state the two bounds separately.

### F6. Rows this slice supersedes still say the work is for later (truth of statements)

These rows will be false once the slice is built, and the rows commit does not change them:
- `:418` (`with_stream_settings`): "`write_timeout` is not read until phase C ports Go's writer". Slice C3 reads it (`:457`).
- `:422` (Go's tests of `sse`): "Not ported, phase C: the rest of `handler_authorisation_test.go`, `handler_hardening_test.go` ... and `config_test.go`'s cases for a missing resolver". `:461` now ports them.
- `:378` (`sse.NewHandler` ...): "the observer and the close reasons are phase C; ... the authorisation and hardening tests are phase C".

What to change: point each of them to slice C3's section, as `:377`, `:379`, `:382` and `:421` now do.

## Checked and not reported

- `CallerResolver`, `caller_fn` and `CallerFn` match slice C2's resolvers and adapters in shape, derives and `Debug`. The associated `Caller` type and its `'static + Send + Sync` bounds are justified in the row. The closure's future cannot borrow `&Parts`, the same limit as C2's adapters, whose module documentation states it.
- `with_authorisation` takes all four resolvers or none, so Go's run-time "resolver is required" checks have no form. The order of the steps (401, then 400 and 413, then 403) matches `sse/handler.go:38-66` for the stream. Its text, `subscriber authentication failed`, is Go's (`:40`).
- The read path's texts and the "cannot occur" claim for `invalid effective scope` hold against `authorise/client.go:63-76`, `authorise/filters.go:75-100` and slice I4's `narrow` row (`:275`).
- `GET /v1/events/{seq}` under a grant follows `client.go:139-160`: the check of a sequence below 1 first, `since = seq - 1` and `to = seq`, `FromPrimary`, and a not-found answer for an event that is not delivered.
- `POST /v1/events` follows `client.go:96-126`; batch follows `:134-136`; the wait follows `:163-168`. The open choices are `TIDY.md` C3 items 2 to 4 and 11.
- `EmptyOriginActor` is `#[non_exhaustive]` and mirrors `EmptyScope`, and the absence of an `Error` variant is explained. `WriteTimeoutListener` and `WriteTimeoutIo` have private fields, and the row states why they are exhaustive.
