# A TLA+ model of the live stream

An experiment the founder approved on 2026-12-17 (`PLAN.md` decision 86): a TLA+ model of the live stream of `PROTOCOL.md` section 7, checked with TLC. It is not part of the gate (`scripts/check`); `spec/check` runs it. `TIDY.md` ("2026-12-17, slice S2") says whether it should join the deep gate.

TLC was first run on 2026-12-18. Every model gives the result its file name asks for, and each of the ten mistakes under "Mistakes the model catches" was reported by TLC with a trace.

## Files

| File | What it is |
|---|---|
| `LiveStream.tla` | The model: a store, one server, one client, the connection between them. |
| `models/Protocol.cfg` | The protocol with a server that keeps its rules. Must pass. |
| `models/BrokenServer.cfg` | A server that breaks one rule of section 7 once. Must pass: the client catches it. |
| `models/LatestStart.fails.cfg` | A `from_latest_schema_type` start. Must fail with the violation its first line names; it records the hole in "Findings". |
| `check` | Runs TLC on every model with a timeout; exits non-zero when a model that must pass fails, or a model that must fail does not. |

## TLC

- Version: `tla2tools.jar` from the TLA+ release `v1.7.4`, `https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar`.
- SHA-256: `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88` (2,274,532 bytes; its manifest says `Implementation-Version: 2.0 2024-08-08`). `spec/check` refuses any other jar.
- JDK: OpenJDK 21 (`openjdk version "21.0.13.1"`, the Ubuntu 24.04 package already in the container).
- Place the jar at `spec/.tools/tla2tools.jar` (ignored by git) or name it in `TLA2TOOLS`, then run `spec/check`.
- Run time: `spec/check` took 18 s on a 4-core container (2026-12-18): `Protocol` 8 s, `BrokenServer` 9 s, `LatestStart.fails` 1 s.

## What is modelled

The text below is quoted from `PROTOCOL.md` in `gotoesdev/gotoes-meta`, branch `ccr-db1906cb-kak5qg`, at `a61a75a`, and from `docs/design/event-storage.md` in `gotoesdev/gotoes` at `d9c89c7`, because the reviewers of this repository cannot read gotoes-meta. Each rule is followed by the part of the model that holds it, or the reason it has none.

### Section 7, the request and resuming

> `GET /v1/events/stream?query=<JSON>`
>
> `query` is the URL-encoded JSON object of section 6. The stream is `QueryEvents` with `Stream` set. `from_primary` and `at_least_sequence` are refused, as the store refuses them on a live query.

The query is two constants fixed at `Init`: `mode`, the start selector, and `toSeq`, the `to_sequence` (0 for none), with the filter `Selected` (the schema types it selects). `from_primary` and `at_least_sequence` are not modelled: they are refused before any stream exists.

> **Resuming.** A `Last-Event-ID` request header holding a sequence replaces every start selector and `latest_n` with `since_sequence` set to it, and keeps `to_sequence` and the filters. A value that is not a non-negative integer is refused with 400. This is `resumeAfter` in the Go `sse` package.

`Resolve(lei)`: with a `Last-Event-ID` the stream starts after it and its start frame's id is it; `toSeq` and `Selected` are kept. A malformed header is not modelled: the client never sends one.

Section 6 gives the start selectors, of which the model has five (`Modes`):

> At most one of the start selectors (`since_sequence`, `from_time`, `from_interval_ms`, `from_now`, `from_latest_schema_type`) may be set, and none with `latest_n`.

| `mode` | Selector | Start frame |
|---|---|---|
| `"first"` | none | `id: 0` |
| `"since"` | `since_sequence` = `SinceSeq` | `id: SinceSeq` |
| `"now"` | `from_now` | `id:` the store's latest sequence when the start is resolved |
| `"time"` | `from_time`, selecting the events from `FromSeq` on | `id:` empty |
| `"latest"` | `from_latest_schema_type` = `LatestType` | `id:` empty |

`latest_n` (whose start frame carries a sequence, so its resume is that of `"since"`) and `from_interval_ms` are not separate modes. `from_interval_ms` resolves once like `"time"`; resolved again on a reconnect it moves later, as `"latest"` does (see "Findings").

The store's order, from "Stream ordering invariant":

> A stream delivers events in strictly increasing sequence order. It never delivers the event at sequence N while a lower sequence can still commit. A reader advances only up to the contiguous watermark: the highest sequence W such that every sequence from the reader's position up to W has a committed row, either an event or a gap marker.

and from "Start positions":

> On the memory store, which publishes each append under its lock, `FromNow` starts after the newest event, and `LatestN` and `FromLatestSchemaType` are resolved over every event when the stream opens. [...] With no start selector, or with `FromTime`, a stream starts before sequence 1.

The model's store is `log`, appended to at the end (`StoreAppend`), so every sequence below the latest is committed: the memory store, or the PostgreSQL store's view at or below its watermark. The server's stream reads it in order (`SendNext`). Sequences held by a transaction that has not committed, gap markers and the watermark are not modelled; the server reads only what the invariant lets it read, which is all of `log`.

### Section 7, the response

> **Start frame.** Once the store has resolved where the stream starts, the server must send one frame holding only an `id:` line, before any event frame. Its value is the sequence the stream starts after, as the store reports it, for every caller (it is not limited to events the caller may read):
>
> ```
> id: 12345
> ```
>
> A stream resumed with `since_sequence` set to that sequence yields the events the original stream would have yielded. When the stream does not start at a sequence (`from_time`, `from_interval` and `from_latest_schema_type`, which a store starts before the first sequence and skips to the events they select), the `id:` line has an empty value:
>
> ```
> id:
> ```
>
> An SSE client then holds no last event ID, so a reconnect before the first event repeats the request without `Last-Event-ID` and the start is applied again. A client must not yield the start frame as an event.
>
> Heartbeats may come before the start frame. The first frame that is not a comment is the start frame, or a `gotoes.error` frame in its place when the stream cannot start (for example, the store is not started or is closed).

`StartStream` sends the start frame after `Accept` (the 200) and before any event frame. The empty id is `None`. A start frame also carries the ghost field `after`, the sequence the server's stream starts after, so that the properties can name what the start selects when the id is empty. `SendHeartbeat` may run before or after the start frame; `SendError` may run in its place.

> **Event frames**, one per event, in strictly increasing sequence order: `id` is the sequence, `event` the schema type, `data` the event object (section 8) on one line.

`SendNext`. An event frame is its sequence; the schema type and the data are not modelled, since the client's check that they agree with the `id` and `event` lines is per frame and has no state.

> **Control frames.** [...] Version 1 has two control frames:
> - `event: gotoes.stream_end` with `data: {}`, sent when the store's stream ends because `to_sequence` was reached. The server then closes the connection.
> - `event: gotoes.error` with `data:` the error body of section 10 on one line, sent when the store's stream returns an error after the 200, before or after the start frame. The server then closes the connection. [...]

`SendEnd` (once the stream has passed `toSeq`), `SendError`, and `SendStoreClosed` (a stream whose store was closed under it). How a client tells a control frame from an event frame (by the `id:` line) is per frame and not modelled; frames have a kind.

> **Heartbeats.** A comment frame `: heartbeat` at the server's heartbeat interval [...]

`SendHeartbeat`, at most once per connection to bound the state space.

> The server closes the connection without a final frame when a write does not complete within the server's write timeout, when the connection has been open for the server's maximum connection duration, or when the server shuts down; a server that shuts down closes each stream's connection before it closes its store, so that no stream ends with `gotoes.error` `store_closed` because of the shutdown. A stream that arrives at a server that is shutting down may be answered 200 and closed the same way, before any frame. On a server with authorisation the caller is identified and its read scope resolved again at each connection, so the maximum duration bounds how long a revoked grant keeps a stream.

`Drop` (write timeout, losing the frames not yet written, or the maximum duration); the shutdown is `BeginShutdown`, `EndStream`, `CloseStore` (enabled only when no stream is being served) and `AcceptWhileDraining`. A revoked grant is `Refuse`: the next connection is answered with an error that is not 5xx.

### Section 7, the client

> **Client.** A client's live `QueryEvents` must reconnect after a connection closed without `gotoes.stream_end` or `gotoes.error`, sending the last `id` it received, from an event frame or the start frame, as `Last-Event-ID` (none after a start frame with an empty `id:` and no event since), and must yield each event once.

`OnClosed`, `Reconnect` (`req' = lastId`), `OnStart` and `OnEvent` (which set `lastId`; an empty id sets it to `None`).

> On `gotoes.stream_end` it ends the stream. On `gotoes.error` it returns that error and does not reconnect.

`OnEnd`, `OnError`.

> It gives up, and returns the error from the response, when a reconnect is answered with an error response that is not 5xx, or when its caller cancels.

`Refuse`; a 5xx is `NoStream`, after which it tries again. Cancellation by the caller is not modelled: it ends the stream at once and yields nothing more.

> Between attempts it waits, starting at 100 ms and doubling to at most 5 s.

`wait` is the index of the next wait (0 is 100 ms) and `Reconnect` raises it to at most `MaxWait`. Time is not modelled: the waits' lengths change no order of frames. The model checks only that the wait is reset (below).

> It must treat a connection with no frame for three heartbeat intervals as closed; the server states its interval in the `GoToES-Heartbeat-Ms` response header.

`GiveUpQuiet`, allowed at any time while a connection is open (within the bound on interruptions), which includes every time it is allowed in the protocol.

> It treats as a malformed response, and does not reconnect after, an event frame before the connection's start frame, a second start frame on one connection, and a start frame whose `id` is not the last `id` it received (the `Last-Event-ID` it sent, if any); after a reconnect that sent no `Last-Event-ID` it accepts any start frame. A start frame, with or without a sequence, resets the wait between attempts to 100 ms.

`OnEvent` (an event frame before the start frame: decision 83) and `OnStart` (a second start frame, a start frame whose id is not `lastId`: decision 80). `OnStart` sets `wait` to 0. `OnEvent` also stops at an event frame whose id is not above the last id received, which the Rust client does (`crates/gotoes-client/src/stream/live.rs`, `Live::event`); section 7 states strictly increasing order as the server's duty and does not list this among the client's rules (see "Findings").

> The stream state `Online` and `QueuedCount` are not carried in version 1. [...] `Position.Sequence` is the sequence of the last event yielded.

Not modelled: no rule of the stream's order depends on them.

### Section 9

Section 9's shutdown rule is for waits (`GET /v1/events/wait/{seq}`), not for streams, and is not modelled:

> A server that shuts down answers each wait in progress, and each that arrives later, with 408 and kind `wait_timeout` at once, unless the store's wait has already returned.

### Decisions

- Decision 78, the empty `id` for a start not at a sequence: `Resolve` for `"time"` and `"latest"`, and `OnStart`, which leaves `lastId` at `None`.
- Decision 80, the client's start-frame rules: `OnStart`.
- Decision 82, the shutdown order: `CloseStore` is enabled only once no stream is served; `AcceptWhileDraining`.
- Decision 83, an event frame before the start frame: `OnEvent`.

## Properties

| Property | Kind | Says |
|---|---|---|
| `YieldsSelected` | invariant | What the client has yielded is a prefix of the events, after the start its first start frame reported, that the query selects, up to `to_sequence`: each once, in sequence order, with no gap, and no other event. |
| `EndedComplete` | invariant | A client that ended at `gotoes.stream_end` yielded every such event. |
| `EndEnds`, `ErrorStops` | invariant | After `gotoes.stream_end` the client has ended; after `gotoes.error` it has stopped. |
| `NoBadAccepted` | invariant | The client never accepts a frame a broken server sent against section 7. |
| `NoStoreClosed` | invariant | No stream ends with `gotoes.error` `store_closed` (in the model, only a shutdown closes the store). |
| `FinalIsFinal` | action | Once ended or stopped, the client yields nothing more and does not reconnect. |
| `StartResetsWait` | action | Accepting a start frame resets the wait to the first. |
| `Liveness` | temporal | With fairness, unless the stream was disrupted (a shutdown, `gotoes.error`, a refusal) or the server broke a rule, the client eventually yields every event the store appends that its start selects; with `to_sequence`, it ends. |

Fairness is weak fairness on appending, answering 200, the start frame, each next sequence, `gotoes.stream_end`, reading a frame, noticing a closed connection and reconnecting. Interruptions are bounded by `MaxDrops`, so that a client is not cut off for ever.

### A broken server

`models/BrokenServer.cfg` lets the server break one rule once: `SecondStart`, `EventFirst`, `WrongStartId` (only on a resumed connection: on a first connection the client accepts any start frame, as section 7 says, so a wrong id there cannot be told), `RepeatEvent`. `YieldsSelected` and `NoBadAccepted` must still hold: the client stops at a malformed response rather than yielding a wrong event. `SkipEvent`, a selected event passed over with no frame, is in the model but in no passing configuration: nothing on the wire shows it, so no client rule can catch it; the client trusts the server for the selection and for completeness.

## Bounds

`MaxEvents = 3`, two schema types with one selected, `SinceSeq = 1`, `FromSeq = 2`, `to_sequence` none or 2, at most two interruptions (one with a broken server), one heartbeat per connection, `MaxWait = 2`. Distinct states: `Protocol` 464,235 (with `Liveness`, `FinalIsFinal` and `StartResetsWait` checked over them), `BrokenServer` 997,300.

## Mistakes the model catches

Each was made in a copy of the model, checked with TLC on 2026-12-18, and reverted: the committed model has none of them. Each row names the property TLC reported first.

| # | Mistake | Edit | Model | TLC reported |
|---|---|---|---|---|
| 1 | The client resumes from the start frame of an empty-id start as if it were `id: 0`. | In `OnStart`, `lastId' = (IF f.id = None THEN 0 ELSE f.id)`. | `Protocol` | `Invariant YieldsSelected is violated`. Trace: a `"time"` stream (`FromSeq = 2`) reads its start frame with an empty id; the client gives up on the quiet connection; the store appends sequence 1; the client reconnects with `Last-Event-ID: 0`, and yields 1, which `from_time` does not select. |
| 2 | The client accepts a second start frame on one connection. | In `OnStart`, `IF (lastId # None /\ f.id # lastId)`, without `cstarted \/`. | `BrokenServer` | `Invariant NoBadAccepted is violated`. |
| 3 | The server closes the store before the streams at shutdown. | In `CloseStore`, `/\ phase = "draining"`, without `/\ ~Serving`. | `Protocol` | `Invariant NoStoreClosed is violated`: the stream ends with `gotoes.error` `store_closed`. |
| 4 | A reconnect sends the id of an event not yet yielded: the last event the server wrote, which the connection lost. | In `Reconnect`, `req' = (IF slast # None THEN slast ELSE lastId)`. | `Protocol` | `Invariant EndedComplete is violated`. Trace: a `"time"` stream with `to_sequence` 2; the server writes the event at 2; the client gives up on the connection before reading it, reconnects with `Last-Event-ID: 2`, reads the start frame and `gotoes.stream_end`, and ends having yielded nothing. |
| 5 | The client accepts an event frame before the connection's start frame (what the Rust client did from slice K2 until slice B8 built decision 83). | In `OnEvent`, `IF (lastId # None /\ f.id <= lastId)`, without `~cstarted \/`. | `BrokenServer` | `Invariant YieldsSelected is violated`. Trace: a `"since"` stream; the server sends the event at 1 before any start frame, and the client yields it, before it has read a start at all. |
| 6 | The server resumes after `Last-Event-ID + 1`. | In `Resolve`, `[after \|-> lei + 1, id \|-> lei]`. | `Protocol` | `Invariant YieldsSelected is violated` (a gap). |
| 7 | A start frame does not reset the wait. | In `OnStart`, `UNCHANGED wait` in place of `wait' = 0`. | `Protocol` | `Action property StartResetsWait is violated`. |
| 8 | The client reconnects after `gotoes.stream_end`. | In `OnEnd`, `cstate' = "waiting"`. | `Protocol` | `Invariant EndEnds is violated`. |
| 9 | The client stops, with no error, when a connection closes, instead of reconnecting. | In `OnClosed`, `cstate' = "stopped"`. | `Protocol` | `Temporal properties were violated`: `Liveness`, with no safety property broken. |
| 10 | The client does not check that an event frame's id is above the last id received (the rule of finding 2). | In `OnEvent`, `IF ~cstarted`, without the id check. | `BrokenServer` | `Invariant YieldsSelected is violated`: the repeated frame of `RepeatEvent` is yielded twice (`yielded` = `<<1, 1>>`). |

## Findings

Recorded in `TIDY.md` ("2026-12-17, slice S2"):

1. **A reconnect before the first event re-applies a `from_latest_schema_type` or `from_interval_ms` start, which can then start later.** The start frame of such a stream has an empty `id` (decision 78), so a client cut off after the start frame and before its first event reconnects with no `Last-Event-ID`, and the server resolves the start again. For `from_time` the second resolution selects what the first did. For `from_latest_schema_type` it starts at the latest event of the type when the reconnect arrives, and for `from_interval_ms` at that moment less the interval; an event the first resolution selected and the stream had not yet delivered is never yielded. TLC's trace for `models/LatestStart.fails.cfg` (`Invariant YieldsSelected is violated`, 13 states), with the empty id written `None`:

   | State | Action | Store | Client |
   |---|---|---|---|
   | 2 | `StoreAppend` | `a` at 1 | connecting |
   | 3 | `Accept` | | open |
   | 4 | `StartStream` | | start frame sent: id `None`, after 0 (the latest `a` is 1) |
   | 5 | `StoreAppend` | `a` at 2 | |
   | 6 | `Receive` | | start frame read; `lastId` `None` |
   | 7 | `GiveUpQuiet` | | waiting (the quiet connection is treated as closed) |
   | 8 | `Reconnect` | | connecting, no `Last-Event-ID` |
   | 9, 10 | `Accept`, `StartStream` | | start frame sent: id `None`, after 1 (the latest `a` is now 2) |
   | 11 to 13 | `SendNext`, `Receive`, `Receive` | | yields 2 |

   Sequence 1, which the first start selected, is never yielded.
2. **Section 7 does not list an event frame whose id is not above the last id as a malformed response.** The Rust client refuses one; the model's `RepeatEvent` (in `BrokenServer`) needs the rule: without it the repeated frame is yielded twice (mistake 10).
3. **A skipped event cannot be caught.** `SkipEvent` passes every client rule; this is a limit of any client, recorded and not a hole.
