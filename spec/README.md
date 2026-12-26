# A TLA+ model of the live stream

An experiment the founder approved on 2026-12-17 (`PLAN.md` decision 86): a TLA+ model of the live stream of `PROTOCOL.md` section 7, checked with TLC. It is not part of the gate (`scripts/check`); `spec/check` runs it. `TIDY.md` ("2026-12-17, slice S2") says whether it should join the deep gate.

TLC was first run on 2026-12-18. Every model gives the result its file name asks for, and each of the 30 mistakes under "Mistakes the model catches" was reported by TLC with a trace.

## Files

| File | What it is |
|---|---|
| `LiveStream.tla` | The model: a store, one server, one client, the connection between them. |
| `models/Protocol.cfg` | The protocol with a server that keeps its rules. Must pass. |
| `models/BrokenServer.cfg` | A server that breaks one rule of section 7 once. Must pass: the client catches it. |
| `models/Latest.cfg` | A `from_latest_schema_type` start with no interruption, so that its start is resolved once. Must pass. |
| `models/LatestStart.fails.cfg` | A `from_latest_schema_type` start. Must fail with the violation its first line names; it records the hole in "Findings". |
| `check` | Runs TLC on every model with a timeout; exits non-zero when a model that must pass fails, or a model that must fail does not. |

## TLC

- Version: `tla2tools.jar` from the TLA+ release `v1.7.4`, `https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar`.
- SHA-256: `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88` (2,274,532 bytes; its manifest says `Implementation-Version: 2.0 2024-08-08`). `spec/check` refuses any other jar.
- JDK: OpenJDK 21 (`openjdk version "21.0.13.1"`, the Ubuntu 24.04 package already in the container).
- Place the jar at `spec/.tools/tla2tools.jar` (ignored by git) or name it in `TLA2TOOLS`, then run `spec/check`.
- Run time: `spec/check` took 600 s on a 4-core container (2026-12-18): `Protocol` 444 s, `BrokenServer` 140 s, `Latest` 12 s, `LatestStart.fails` 4 s. The first version, before the stream ordering invariant and the properties the reviews asked for, took 18 s.

## What is modelled

The text below is quoted from `PROTOCOL.md` in `gotoesdev/gotoes-meta`, branch `ccr-db1906cb-kak5qg`, at `a61a75a`, and from `docs/design/event-storage.md` in `gotoesdev/gotoes` at `d9c89c7`, because the reviewers of this repository cannot read gotoes-meta. Each rule is followed by the part of the model that holds it, or the reason it has none.

### Section 7, the request and resuming

> `GET /v1/events/stream?query=<JSON>`
>
> `query` is the URL-encoded JSON object of section 6. The stream is `QueryEvents` with `Stream` set. `from_primary` and `at_least_sequence` are refused, as the store refuses them on a live query.

The query is two constants fixed at `Init`: `mode`, the start selector, and `toSeq`, the `to_sequence` (0 for none), with the filter `Selected` (the schema types it selects). `from_primary` and `at_least_sequence` are not modelled: they are refused before any stream exists.

> **Resuming.** A `Last-Event-ID` request header holding a sequence replaces every start selector and `latest_n` with `since_sequence` set to it, and keeps `to_sequence` and the filters. A value that is not a non-negative integer is refused with 400. This is `resumeAfter` in the Go `sse` package.

`Resolve(lei)`: with a `Last-Event-ID` the stream starts after it and its start frame's id is it; `toSeq` and `Selected` are kept. A malformed header is not modelled: the client never sends one.

Section 6 gives the start selectors. The model has five starts (`Modes`): four of the selectors, and `"first"`, a query with no selector:

> At most one of the start selectors (`since_sequence`, `from_time`, `from_interval_ms`, `from_now`, `from_latest_schema_type`) may be set, and none with `latest_n`.

| `mode` | Selector | Start frame |
|---|---|---|
| `"first"` | none | `id: 0` |
| `"since"` | `since_sequence` = `SinceSeq` | `id: SinceSeq` |
| `"now"` | `from_now` | `id:` the contiguous watermark when the start is resolved |
| `"time"` | `from_time`, selecting the events from `FromSeq` on | `id:` empty |
| `"latest"` | `from_latest_schema_type` = `LatestType` | `id:` empty |

`latest_n` (whose start frame carries a sequence, so its resume is that of `"since"`) and `from_interval_ms` are not separate modes. `from_interval_ms` resolves once like `"time"`; resolved again on a reconnect it moves later, as `"latest"` does (see "Findings").

The store's order, from "Stream ordering invariant", in `docs/design/event-storage.md`:

> A stream delivers events in strictly increasing sequence order. It never delivers the event at sequence N while a lower sequence can still commit. A reader advances only up to the contiguous watermark: the highest sequence W such that every sequence from the reader's position up to W has a committed row, either an event or a gap marker.

> `seq` is an identity column. PostgreSQL allocates the identity value when a row is inserted, not when its transaction commits. Transaction A can insert sequence 1, transaction B can insert sequence 2 and commit, and a reader can then see 2 while 1 is uncommitted. A reader that moves past 2 at that point never returns to 1 after A commits. A transaction that rolls back leaves its sequence unused for ever, so a missing sequence cannot be told apart from an in-flight one by looking at the table.

> 3. **Gap markers and watermark checkpoints are internal.** Streams, historical queries, `GetEventBySeq` and the snapshot passed to `AppendEventFromSnapshot` never return a gap marker [...]

and from "Start positions":

> On PostgreSQL, a live stream whose start depends on what the table holds (`FromNow`, `LatestN`, `FromLatestSchemaType`) fixes a bound when it opens: the shared reader's contiguous watermark, read from memory. Opening sends no database query. Every event appended after the open is above that watermark, so the stream does not miss one (founder decision 2026-10-19, "Streaming must never have a gap"). `FromNow` starts after the bound. [...] With no start selector, or with `FromTime`, a stream starts before sequence 1.

The model's store is `log`: `StoreAppend` takes the next sequence and holds it (`"pending"`), and `StoreCommit` and `StoreRollBack` end the hold, in any order across sequences. A rolled-back sequence is a gap marker (`"gap"`): it counts for contiguity and is never delivered. How a reader fills it (the marker `INSERT`, its wait for the holding transaction, the retry of an append that loses its sequence to a marker), the persisted watermark, checkpoints, erasure and the shared reader's buffer are not modelled: they decide when a sequence stops being held, which `StoreCommit` and `StoreRollBack` already let happen at any time. `Wm` is the contiguous watermark. The server's stream reads only up to it (`SendNext`), `from_now` starts after it, and `from_latest_schema_type` looks for its event at or below it. The memory store, which commits each append as it takes its sequence, is the case where every append commits at once. `YieldsSelected` checks the first sentence of the rule as the client sees it, and `NowStartsAtWatermark` checks that a `from_now` stream starts where no lower sequence can still commit. Mistakes 11 and 12 below break the rule and are caught.

### Section 7, the response

> **Response.** 200 with `Content-Type: text/event-stream`, `Cache-Control: no-cache, no-transform` and `X-Accel-Buffering: no`. Frames take these forms:

`Accept` is the 200. The three headers are not modelled: they tell the client how to read the body and proxies not to cache or buffer it, and fix no order of frames. A proxy that buffered the stream would delay frames, which the model already allows, since any action may wait.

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

> **Event frames**, one per event, in strictly increasing sequence order: [...] `id` is the sequence, `event` the schema type, `data` the event object (section 8) on one line.

`SendNext`. An event frame is its sequence; the schema type and the data are not modelled, since the client's check that they agree with the `id` and `event` lines is per frame and has no state.

> **Control frames.** [...] Version 1 has two control frames:
> - `event: gotoes.stream_end` with `data: {}`, sent when the store's stream ends because `to_sequence` was reached. The server then closes the connection.
> - `event: gotoes.error` with `data:` the error body of section 10 on one line, sent when the store's stream returns an error after the 200, before or after the start frame. The server then closes the connection. [...]

`SendEnd` (once the stream has passed `toSeq`), `SendError`, and `SendStoreClosed` (a stream whose store was closed under it). The cut text says a server that reads a stored event whose schema type contains CR or LF sends `gotoes.error` with kind `internal`; that is one case of `SendError`, which may run at any point of a stream. How a client tells a control frame from an event frame (by the `id:` line) is per frame and not modelled; frames have a kind.

> **Heartbeats.** A comment frame `: heartbeat` at the server's heartbeat interval [...]

`SendHeartbeat`, at most once per connection to bound the state space. The cut text asks the server to send its first frame promptly after the 200; a server that does not is, to the client, a quiet connection, which `GiveUpQuiet` covers at any time.

> The server closes the connection without a final frame when a write does not complete within the server's write timeout, when the connection has been open for the server's maximum connection duration, or when the server shuts down; a server that shuts down closes each stream's connection before it closes its store, so that no stream ends with `gotoes.error` `store_closed` because of the shutdown. A stream that arrives at a server that is shutting down may be answered 200 and closed the same way, before any frame. On a server with authorisation the caller is identified and its read scope resolved again at each connection, so the maximum duration bounds how long a revoked grant keeps a stream.

`Drop` (write timeout, losing the frames not yet written, or the maximum duration); the shutdown is `BeginShutdown`, `EndStream`, `CloseStore` (enabled only when no stream is being served) and `AcceptWhileDraining`. A revoked grant is `Refuse`: the next connection is answered with an error that is not 5xx. A read scope that changes between connections without being revoked (narrowed or widened) is not modelled: it changes which events the query selects from one connection to the next, and the filter `Selected` is fixed. Section 7 states only the revoked case.

### Section 7, the client

> **Client.** A client's live `QueryEvents` must reconnect after a connection closed without `gotoes.stream_end` or `gotoes.error`, sending the last `id` it received, from an event frame or the start frame, as `Last-Event-ID` (none after a start frame with an empty `id:` and no event since), and must yield each event once.

`OnClosed`, `Reconnect` (`req' = lastId`), `OnStart` and `OnEvent` (which set `lastId`; an empty id sets it to `None`).

> On `gotoes.stream_end` it ends the stream. On `gotoes.error` it returns that error and does not reconnect.

`OnEnd`, `OnError`.

> It gives up, and returns the error from the response, when a reconnect is answered with an error response that is not 5xx, or when its caller cancels.

`Refuse`; a 5xx is `NoStream`, after which it tries again. Cancellation by the caller is not modelled: it ends the stream at once and yields nothing more.

> Between attempts it waits, starting at 100 ms and doubling to at most 5 s.

`wait` is the index of the next wait (0 is 100 ms) and `Reconnect` raises it to at most `MaxWait`. Time is not modelled: the waits' lengths change no order of frames. `WaitRule` checks that each reconnect doubles the wait up to the longest, that a start frame resets it, and that nothing else changes it; `MaxWait = 2` (three waits: the first, one doubled, and the longest) is the least that tells doubling from a jump to the longest, or from two doublings at once (the second adversary review's R-4, which `MaxWait = 1` let through). `WaitingReconnects` checks that a waiting client reconnects.

> It must treat a connection with no frame for three heartbeat intervals as closed; the server states its interval in the `GoToES-Heartbeat-Ms` response header.

`GiveUpQuiet`, allowed at any time while a connection is open (within the bound on interruptions), which includes every time it is allowed in the protocol.

> It treats as a malformed response, and does not reconnect after, an event frame before the connection's start frame, a second start frame on one connection, and a start frame whose `id` is not the last `id` it received (the `Last-Event-ID` it sent, if any); after a reconnect that sent no `Last-Event-ID` it accepts any start frame. A start frame, with or without a sequence, resets the wait between attempts to 100 ms.

`OnEvent` (an event frame before the start frame: decision 83) and `OnStart` (a second start frame, a start frame whose id is not `lastId`: decision 80). `OnStart` sets `wait` to 0. `OnEvent` also stops at an event frame whose id is not above the last id received, which the Rust client does (`crates/gotoes-client/src/stream/live/event.rs`, `Live::event`); section 7 states strictly increasing order as the server's duty and does not list this among the client's rules (see "Findings").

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
| `EndEnds` | invariant | After `gotoes.stream_end` the client has ended. |
| `ErrorStops` | invariant | After `gotoes.error`, a malformed frame, or a refusal, the client has stopped and recorded that cause (`"error"`, `"store_closed"`, `"malformed"`, `"refused"`) as its error. `Malformed`, written apart from `OnStart` and `OnEvent`, judges the frames: the three section 7 lists and an event frame whose id is not above the last id, which it does not ("Findings", 2). |
| `YieldsCommitted` | invariant | Every event the client yielded is a committed event of a selected type, read from the store apart from `Sel`. |
| `NoBadAccepted` | invariant | The client never accepts a frame a broken server sent against section 7. |
| `NoStoreClosed` | invariant | The server never ends a stream with `gotoes.error` `store_closed` (in the model, only a shutdown closes the store). Stated on the server's side, so that a client that reads the error's kind wrongly cannot hide it. |
| `StoppedAtError` | invariant | A client that recorded an error has stopped. |
| `NowStartsAtWatermark` | invariant | A `from_now` stream starts where no lower sequence can still commit, so it misses no event appended after it opened. |
| `StartIsSelector` | invariant | The first start the client accepted is the one its selector names, written apart from `Resolve`: 0 with no selector, `SinceSeq`, the watermark when the start was resolved (`gStartWm`), `FromSeq - 1`, or just before the latest event of `LatestType` at or below that watermark (0 when there is none). |
| `FinalIsFinal` | action | Once ended or stopped, the client yields nothing more and does not reconnect. |
| `WaitRule` | action | Each reconnect doubles the wait, to at most the longest; accepting a start frame resets it to the first; nothing else changes it. |
| `WaitingReconnects` | temporal | A client waiting to reconnect reconnects. |
| `Liveness` | temporal | With fairness, unless the stream was disrupted (a shutdown, `gotoes.error`, a refusal) or the server broke a rule, the client eventually yields every event the store appends that its start selects; with `to_sequence`, it ends. |

Fairness is weak fairness on appending, committing (a rollback is never forced), answering 200, the start frame, each next sequence, `gotoes.stream_end`, reading a frame, noticing a closed connection and reconnecting. Interruptions are bounded by `MaxDrops`, so that a client is not cut off for ever.

### What the model does not check

`gotoes.error` frames carry only a kind, `store_closed` or another. In every configuration the store closes only at a shutdown, after the streams, so no server sends `store_closed`, and how the client reads the kind of an error body is not checked here (the second adversary review's R-5, class (b)): it is the Rust client's tests that check it, against section 10.

### A broken server

`models/BrokenServer.cfg` lets the server break one rule once: `SecondStart`, `EventFirst`, `WrongStartId` (only on a resumed connection: on a first connection the client accepts any start frame, as section 7 says, so a wrong id there cannot be told), `RepeatEvent`. `YieldsSelected` and `NoBadAccepted` must still hold: the client stops at a malformed response rather than yielding a wrong event. `SkipEvent`, a selected event passed over with no frame, is in the model but in no passing configuration: nothing on the wire shows it, so no client rule can catch it; the client trusts the server for the selection and for completeness.

## Bounds

`MaxEvents = 3` (three sequences, each committed or rolled back), two schema types with one selected, `SinceSeq = 1`, `FromSeq = 2`, `to_sequence` none or 2, at most two interruptions (one with a broken server, none in `Latest`), one heartbeat per connection, `MaxWait = 2`. Distinct states: `Protocol` 9,931,871 (with `Liveness`, `WaitingReconnects`, `FinalIsFinal` and `WaitRule` checked over them), `BrokenServer` 17,078,291, `Latest` 303,770.

## Mistakes the model catches

Each was made in a copy of the model, checked with TLC on 2026-12-18 against the model as committed, and reverted: the committed model has none of them. Each row names the property TLC reported first (TLC v1.7.4 reports a broken temporal property as "Temporal properties were violated" without naming which). Rows 25 to 29 are those the second review (round 2 at 3044c05) found passing; `ErrorStops` over the ghost `gMustStop`, `YieldsCommitted` and `MaxWait = 2` were added to refuse them (row 26 makes the edit in `OnStart`'s malformed branch; the review's own edit, in `StopAt`, is refused by `ErrorStops` too). Row 30 is the one the review of c3c9601 found passing; `ErrorStops` now also checks the error the client recorded. Rows 13 to 24 are the wrong models the first test-adversary review (`reviews/S2/adversary.md`, round 1 at 45d43be) found passing; `StoppedAtError`, `StartIsSelector`, `WaitRule`, `WaitingReconnects`, the server-side `NoStoreClosed` and `models/Latest.cfg` were added to refuse them.

| # | Mistake | Edit | Model | TLC reported |
|---|---|---|---|---|
| 1 | The client resumes from the start frame of an empty-id start as if it were `id: 0`. | In `OnStart`, `lastId' = (IF f.id = None THEN 0 ELSE f.id)`. | `Protocol` | `Invariant YieldsSelected is violated`: a `"time"` stream (`FromSeq = 2`) reconnects with `Last-Event-ID: 0` and yields sequence 1, which `from_time` does not select. |
| 2 | The client accepts a second start frame on one connection. | In `OnStart`, `IF (lastId # None /\ f.id # lastId)`, without `cstarted \/`. | `BrokenServer` | `Invariant NoBadAccepted is violated`. |
| 3 | The server closes the store before the streams at shutdown. | In `CloseStore`, `/\ phase = "draining"`, without `/\ ~Serving`. | `Protocol` | `Invariant NoStoreClosed is violated`. |
| 4 | A reconnect sends the id of an event not yet yielded: the last event the server wrote, which the connection lost. | In `Reconnect`, `req' = (IF slast # None THEN slast ELSE lastId)`. | `Protocol` | `Invariant StartIsSelector is violated`. Trace: a stream with no selector; the server writes its start frame and the event at 1; the client gives up on the connection before reading either, reconnects with `Last-Event-ID: 1`, and accepts the start after 1 as its first: the event at 1 is never yielded. |
| 5 | The client accepts an event frame before the connection's start frame (what the Rust client did from slice K2 until slice B8 built decision 83). | In `OnEvent`, `IF (lastId # None /\ f.id <= lastId)`, without `~cstarted \/`. | `BrokenServer` | `Invariant YieldsSelected is violated`: the event sent before any start frame is yielded. |
| 6 | The server resumes after `Last-Event-ID + 1`. | In `Resolve`, `[after \|-> lei + 1, id \|-> lei]`. | `Protocol` | `Invariant YieldsSelected is violated` (a gap). |
| 7 | A start frame does not reset the wait. | In `OnStart`, `UNCHANGED wait` in place of `wait' = 0`. | `Protocol` | `Action property WaitRule is violated`. |
| 8 | The client reconnects after `gotoes.stream_end`. | In `OnEnd`, `cstate' = "waiting"`. | `Protocol` | `Invariant EndEnds is violated`. |
| 9 | The client stops, with no error, when a connection closes, instead of reconnecting. | In `OnClosed`, `cstate' = "stopped"`. | `Protocol` | `Temporal properties were violated` (`Liveness`), with no safety property broken. |
| 10 | The client does not check that an event frame's id is above the last id received (finding 2). | In `OnEvent`, `IF ~cstarted`, without the id check. | `BrokenServer` | `Invariant YieldsSelected is violated`: the repeated frame of `RepeatEvent` is yielded twice. |
| 11 | The server's stream reads past a sequence still held by an append (the reader that "moves past 2" in "Why PostgreSQL needs it"). | In `SendNext`, `spos < Len(log)` in place of `spos < Wm`. | `Protocol` | `Invariant YieldsSelected is violated`: the client yields 2 while 1 is still held, which the stream has passed, so 1 can never be yielded in order. |
| 12 | `from_now` starts after the highest committed sequence, not the contiguous watermark (the defect decision 77 removed). | In `Resolve`, `"now"` starts after the highest committed sequence. | `Protocol` | `Invariant StartIsSelector is violated` (`NowStartsAtWatermark` refuses it too). |
| 13 | The client reconnects after a refusal. | In `Refuse`, `cstate' = "waiting"`. | `Protocol` | `Invariant ErrorStops is violated` (`StoppedAtError` refuses it too). |
| 14 | The client reconnects after a malformed response. | In `StopAt`, `cstate' = (IF e = "malformed" THEN "waiting" ELSE "stopped")`. | `BrokenServer` | `Invariant ErrorStops is violated`. |
| 15 | The wait never grows. | In `Reconnect`, `wait' = wait`. | `Protocol` | `Action property WaitRule is violated`. |
| 16 | The longest wait is one step short. | In `Reconnect`, `Min(wait + 1, MaxWait - 1)`. | `Protocol` | `Action property WaitRule is violated`. |
| 17 | The 200 resets the wait. | In `Accept`, `wait' = 0`. | `Protocol` | `Action property WaitRule is violated`. |
| 18 | A heartbeat resets the wait. | In `OnHeartbeat`, `wait' = 0`. | `Protocol` | `Action property WaitRule is violated`. |
| 19 | The client stops reconnecting once the wait reaches the longest. | In `Reconnect`, `/\ wait < MaxWait` added to the guard. | `Protocol` | `Temporal properties were violated` (`WaitingReconnects`). |
| 20 | `from_time` starts after the first event it selects. | In `Resolve`, `[after \|-> FromSeq, id \|-> None]`. | `Protocol` | `Invariant StartIsSelector is violated`. |
| 21 | `from_now` replays from the beginning. | In `Resolve`, `"now"` gives `[after \|-> 0, id \|-> 0]`. | `Protocol` | `Invariant StartIsSelector is violated`. |
| 22 | `since_sequence` starts one late. | In `Resolve`, `[after \|-> SinceSeq + 1, id \|-> SinceSeq + 1]`. | `Protocol` | `Invariant StartIsSelector is violated`. |
| 23 | `from_latest_schema_type` starts after the latest event of the type, not at it. | In `Resolve`, `LatestOf(LatestType)` in place of `LatestOf(LatestType) - 1`. | `Latest` | `Invariant StartIsSelector is violated`. |
| 24 | The client reads `gotoes.error` `store_closed` as another error, together with mistake 3. | In `OnError`, `StopAt("error")`; and mistake 3's edit. | `Protocol` | `Invariant NoStoreClosed is violated`. |
| 25 | The client retries a refusal like a 5xx and records no error. | In `Refuse`, `cstate' = "waiting" /\ cerr' = "none"`. | `Protocol` | `Invariant ErrorStops is violated`. |
| 26 | The client treats a malformed start frame as a closed connection and reconnects. | In `OnStart`, the malformed branch goes to `"waiting"` with no error. | `BrokenServer` | `Invariant ErrorStops is violated`. |
| 27 | Gap markers are delivered, in the server and in what the client is measured against. | `Sel(s) == log[s].st # "pending" /\ ...`. | `Protocol` | `Invariant YieldsCommitted is violated`. |
| 28 | Each reconnect doubles the wait twice. | In `Reconnect`, `Min(wait + 2, MaxWait)`. | `Protocol` | `Action property WaitRule is violated`. |
| 29 | Each reconnect jumps to the longest wait. | In `Reconnect`, `wait' = MaxWait`. | `Protocol` | `Action property WaitRule is violated`. |
| 30 | The client stops at a malformed response but records it as another error. | In `OnStart` and `OnEvent`, `StopAt("error")` in place of `StopAt("malformed")`. | `BrokenServer` | `Invariant ErrorStops is violated`. |

## Findings

Recorded in `TIDY.md` ("2026-12-17, slice S2"):

1. **A reconnect before the first event re-applies a `from_latest_schema_type` or `from_interval_ms` start, which can then start later.** The start frame of such a stream has an empty `id` (decision 78), so a client cut off after the start frame and before its first event reconnects with no `Last-Event-ID`, and the server resolves the start again. For `from_time` the second resolution selects what the first did. For `from_latest_schema_type` it starts at the latest event of the type when the reconnect arrives, and for `from_interval_ms` at that moment less the interval; an event the first resolution selected and the stream had not yet delivered is never yielded. TLC's trace for `models/LatestStart.fails.cfg` (`Invariant YieldsSelected is violated`, 15 states), with the empty id written `None`:

   | State | Action | Store | Client |
   |---|---|---|---|
   | 2, 3 | `StoreAppend` twice | sequences 1 and 2 held, both of type `a` | connecting |
   | 4 | `StoreCommit` | 1 committed; the watermark is 1 | |
   | 5, 6 | `Accept`, `StartStream` | | start frame sent: id `None`, after 0 (the latest `a` at or below the watermark is 1) |
   | 7 | `StoreCommit` | 2 committed; the watermark is 2 | |
   | 8 | `Receive` | | start frame read; `lastId` `None` |
   | 9 | `GiveUpQuiet` | | waiting (the quiet connection is treated as closed) |
   | 10 | `Reconnect` | | connecting, no `Last-Event-ID` |
   | 11, 12 | `Accept`, `StartStream` | | start frame sent: id `None`, after 1 (the latest `a` is now 2) |
   | 13 to 15 | `SendNext`, `Receive`, `Receive` | | yields 2 |

   Sequence 1, which the first start selected, is never yielded.

   **Closed for the Rust server and client by founder decisions 92 and 94 (slice R1).** The start frame of a `from_latest_schema_type` stream whose filters one sequence can resume (at most one filter, whose `schema_types` is empty or holds the type) has the sequence below the latest event of the type as its `id`, so a reconnect sends it as `Last-Event-ID`. The start frame of a `from_time` or `from_interval_ms` stream has the time the stream starts from on its `data:` line (`{"from_time":T}`), and the client reconnects with `from_time` set to it. A `latest_n` stream that selects nothing starts at the highest sequence, as `from_now` does. A `from_latest_schema_type` stream whose filters one sequence cannot resume still has an empty `id`, and the hole remains for it (`TIDY.md`, "2026-12-23, slice R1", item 1) until slice LB1 builds founder decision 103 (2026-12-26): one boundary for the whole stream, which one sequence resumes when every filter's schema types are empty or hold the type; otherwise, when no filter that matches the boundary event accepts it with its schema types, the boundary event is delivered and a resume from one below it does not select it again, which is open for the founder before LB1 (`TIDY.md`, "2026-12-23, slice R1", item 1). The model is unchanged: it still describes the empty `id` of decision 78, and `models/LatestStart.fails.cfg` still fails as above.
2. **Section 7 does not list an event frame whose id is not above the last id as a malformed response.** The Rust client refuses one; the model's `RepeatEvent` (in `BrokenServer`) needs the rule: without it the repeated frame is yielded twice (mistake 10). **Closed by founder decision 93:** section 7 now lists such a frame as a malformed response (gotoes-meta, section 12 Q3), which the Rust client already refused.
3. **A skipped event cannot be caught.** `SkipEvent` passes every client rule; this is a limit of any client, recorded and not a hole.
