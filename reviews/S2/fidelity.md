Commit: 45d43be0d1c3eb7322fd74421e43f305e90fb756
Verdict: fail

# Fidelity review of slice S2, round 1

Base `68e104f`, commit `45d43be`. Go reference `gotoes` at `d9c89c7`; `PROTOCOL.md` section 7 read from gotoes-meta at `a61a75a`. The slice has no Rust code and ports no Go tests. It adds a TLA+ model (`spec/`). For this slice the table lists rules, not Go tests. Each rule of section 7, decisions 78, 80, 82 and 83, and the stream ordering invariant is recorded as one of:
- modelled: the action or property that holds it;
- not modelled, with the reason recorded in `spec/README.md`;
- missing: neither.

One rule is missing: the response headers. The fix is one sentence in `spec/README.md`.

## Section 7: the request and the response

| # | Rule | Status | Where |
|---|---|---|---|
| 1 | Request: `GET /v1/events/stream?query=`; `QueryEvents` with `Stream`; `from_primary` and `at_least_sequence` refused | not modelled, reason recorded | README "the request and resuming": they are refused before any stream exists. The query is `mode`, `toSeq` and `Selected`, fixed at `Init`. |
| 2 | Resuming: `Last-Event-ID` replaces every start selector and `latest_n` with `since_sequence`, and keeps `to_sequence` and the filters | modelled | `Resolve(lei)`; `toSeq` and `Selected` are constants. Mistake 6 (resuming after `lei + 1`) is caught by `YieldsSelected`. |
| 2a | Resuming: a malformed `Last-Event-ID` is refused with 400 | not modelled, reason recorded | README: the client never sends one. |
| 3 | Response: 200 with `Content-Type: text/event-stream`, `Cache-Control: no-cache, no-transform`, `X-Accel-Buffering: no` | **missing** | `Accept` models the 200; its comment says "200 and the stream's headers". The three headers are not represented, and the README neither quotes this sentence (its quote of "the response" starts at "**Start frame.**") nor gives a reason for leaving them out. |
| 4 | Start frame with an `id`: sent once the start is resolved, before any event frame, holding the sequence the stream starts after, for every caller; a resume from it yields what the original would have yielded | modelled | `StartStream` (after `Accept`, before `SendNext` can run); `Resolve` (`"now"` uses `Len(log)` over every type, not only `Selected`, so the start is not limited to what the caller may read); `YieldsSelected` against `gAfter` of the first start frame. |
| 5 | Empty `id` for `from_time`, `from_interval` and `from_latest_schema_type`; a reconnect before the first event repeats the request with no `Last-Event-ID` | modelled | `Resolve` gives `None` for `"time"` and `"latest"`. `OnStart` sets `lastId` to `None`. `Reconnect` sets `req' = lastId`. Mistake 1 is caught (spot-checked). `from_interval` is covered by `"time"` and `"latest"` (README). `LatestStart.fails.cfg` records the hole (finding 1). |
| 6 | A client must not yield the start frame as an event | modelled | `OnStart` leaves `yielded` unchanged; `YieldsSelected`. |
| 7 | Heartbeats may come before the start frame | modelled | `SendHeartbeat` is enabled while `Serving`, which includes `"resolving"`. |
| 8 | The first frame that is not a comment is the start frame, or `gotoes.error` in its place | modelled | The server's actions only allow `StartStream`, `SendError` or `SendStoreClosed` in `"resolving"` (and `EventFirst` only for a broken server). `SendError` before the start frame can be reached (checked with an `Assert` in a scratch copy). |
| 9 | Event frames, one per event, in strictly increasing sequence order | modelled | `SendNext` (`spos + 1`); `YieldsSelected` (in order, no gap, each once). The schema type and data lines are not modelled; README gives the reason (the check is per frame and has no state). |
| 10 | Control frames: `event:` with no `id:`; told apart by the `id:` line; no reserved prefix | not modelled, reason recorded | README: this is decided per frame and is not modelled; frames have a kind. |
| 11 | `gotoes.stream_end` when `to_sequence` is reached, then close | modelled | `SendEnd`; `EndedComplete`; `EndEnds`. |
| 12 | `gotoes.error` when the store's stream returns an error after the 200, before or after the start frame, then close | modelled | `SendError`, `SendStoreClosed`; `ErrorStops`; `FinalIsFinal`. |
| 13 | A schema type containing CR or LF is not written; `gotoes.error` `internal` and close | modelled by subsumption | Schema-type text is not modelled. The rule's effect on the wire, a `gotoes.error` and a close at any point while serving, is `SendError`, which can run at any time. The README quote elides this sentence with "[...]" and does not say that `SendError` covers it. Note N1. |
| 14 | Heartbeat at the server's interval; the first heartbeat or frame comes promptly after the 200 | modelled, time not modelled (reason recorded) | `SendHeartbeat`, at most once per connection, which bounds the state space. README: "Time is not modelled". `GiveUpQuiet` may run at any time, which covers a server that is late. The README quote elides the "promptly" sentence. Note N1. |
| 15 | Close with no final frame on write timeout | modelled | `Drop`, which loses the frames not yet written (`SubSeq(net, 1, n)`). Mistake 4 relies on this. |
| 16 | Close with no final frame at the maximum connection duration | modelled | `Drop`. |
| 17 | Close with no final frame at shutdown | modelled | `BeginShutdown`, `EndStream`. |
| 18 | Shutdown order: close each stream's connection before the store, so no `store_closed` | modelled | `CloseStore` (`~Serving`); `NoStoreClosed`. Mistake 3 is caught (spot-checked). In the correct model `SendStoreClosed` is never reached (checked with an `Assert`), as it should be. |
| 19 | A stream arriving during shutdown may be answered 200 and closed before any frame | modelled | `AcceptWhileDraining`, which can be reached (checked with an `Assert`). |
| 20 | Authorisation resolved again at each connection; the maximum duration bounds a revoked grant | modelled | `Refuse` (a revoked grant gives a non-5xx at the next connection) with `Drop` (maximum duration). A grant that is narrowed but not revoked, so that `Selected` changes between connections, is not modelled. Section 7's stated consequence is about revocation. Note N2. |

## Section 7: the client

| # | Rule | Status | Where |
|---|---|---|---|
| 21 | Reconnect after a close with neither `stream_end` nor `gotoes.error` | modelled | `OnClosed`, `GiveUpQuiet`, `Reconnect`; `Liveness`. Mistake 9 is caught (spot-checked: "Temporal properties were violated"). |
| 22 | `Last-Event-ID` is the last `id` received from an event or start frame, or none after an empty-`id` start with no event since | modelled | `Reconnect` `req' = lastId`; `OnStart` and `OnEvent` set `lastId`. Mistakes 1 and 4 are caught. |
| 23 | Yield each event once | modelled | `YieldsSelected`; `EndedComplete`. Mistake 10 is caught. |
| 24 | On `gotoes.stream_end`, end | modelled | `OnEnd`; `EndEnds`; `FinalIsFinal`. Mistake 8 is caught. |
| 25 | On `gotoes.error`, return it and do not reconnect | modelled | `OnError` via `StopAt`; `ErrorStops`; `FinalIsFinal`. |
| 26 | Give up on a non-5xx error response; try again on a 5xx | modelled | `Refuse` (stopped, `cerr = "refused"`); `NoStream` (waiting, then `Reconnect`). |
| 27 | Give up when the caller cancels | not modelled, reason recorded | README: cancelling ends the stream at once and yields nothing more. |
| 28 | Waits between attempts start at 100 ms and double to at most 5 s | partly modelled, reason recorded | `wait` index, `Min(wait + 1, MaxWait)` in `Reconnect`; `TypeOK` bounds it. README: time is not modelled, because the waits' lengths change no order of frames. |
| 29 | No frame for three heartbeat intervals means closed; `GoToES-Heartbeat-Ms` header | modelled, time abstracted | `GiveUpQuiet`, which may run at any time within `MaxDrops` and so includes every time section 7 allows. The header value is time, which README records as not modelled. |
| 30 | Malformed: an event frame before the connection's start frame | modelled | `OnEvent` `~cstarted`; `EventFirst` in `BrokenServer`. Mistake 5 is caught (spot-checked: `YieldsSelected`). |
| 31 | Malformed: a second start frame on one connection | modelled | `OnStart` `cstarted`; `SecondStart`; `NoBadAccepted`. Mistake 2 (claimed). |
| 32 | Malformed: a start frame whose `id` is not the `Last-Event-ID` sent | modelled | `OnStart` `lastId # None /\ f.id # lastId`. On the start frame of a connection `lastId` equals `req`, since nothing changes `lastId` between `Reconnect` and that frame. `WrongStartId`; `NoBadAccepted`. Removing the check fails `BrokenServer` with `NoBadAccepted` (my own edit, not in the README table). |
| 32a | After any of the three, do not reconnect | modelled | `StopAt` gives `stopped`; `FinalIsFinal`. |
| 33 | After a reconnect with no `Last-Event-ID`, accept any start frame | modelled | `OnStart` accepts when `lastId = None`. Requiring `f.id = lastId` even then fails `Protocol` on `Liveness` (my own edit). |
| 34 | A start frame, with or without a sequence, resets the wait to 100 ms | modelled | `OnStart` `wait' = 0`; `StartResetsWait`. Mistake 7 is caught (spot-checked). |
| 35 | `Online` false, `QueuedCount` 0, `Position.Sequence` the last event yielded | not modelled, reason recorded | README: no rule of the stream's order depends on them. |

## Decisions and the ordering invariant

| Rule | Status | Where |
|---|---|---|
| Decision 78 (empty `id` for a start not at a sequence) | modelled | `Resolve` for `"time"` and `"latest"`; `OnStart`; mistake 1; finding 1 (`LatestStart.fails.cfg`). |
| Decision 80 (the client's start-frame rules) | modelled | `OnStart`, rules 31 to 34. |
| Decision 82 (shutdown order; a stream during shutdown) | modelled | `CloseStore`, `EndStream`, `AcceptWhileDraining`; `NoStoreClosed`; mistake 3. Section 9 waits and section 6 appends are outside the live stream; README records that section 9 is not modelled. |
| Decision 83 (an event frame before the start frame) | modelled | `OnEvent`; `EventFirst`; mistake 5. |
| Stream ordering invariant (`event-storage.md`): strictly increasing order | modelled | `SendNext`; `YieldsSelected`. |
| Stream ordering invariant: never deliver N while a lower sequence can still commit; read only up to the contiguous watermark | not modelled, reason recorded | README: `log` is appended at the end, so every sequence below the latest is committed (the memory store, or PostgreSQL at or below its watermark). Uncommitted sequences, gap markers and the watermark are not modelled. Note N3. |

## Properties and configurations

All ten properties in the README table appear in a `.cfg`. `Protocol.cfg` lists all ten: `TypeOK`, `YieldsSelected`, `EndedComplete`, `EndEnds`, `ErrorStops`, `NoBadAccepted`, `NoStoreClosed`, `FinalIsFinal`, `StartResetsWait`, `Liveness`. `BrokenServer.cfg` lists `TypeOK`, `YieldsSelected`, `EndedComplete`, `NoBadAccepted`, `NoStoreClosed` and `FinalIsFinal`. `NoBadAccepted` holds trivially in `Protocol`, where `MaxFaults = 0`, and does real work in `BrokenServer`.

`spec/check` at the commit, using the pinned jar (SHA-256 checked by the script), exit 0:
- `BrokenServer`: 997,300 distinct states, 9 s.
- `LatestStart.fails`: fails as expected (`Invariant YieldsSelected is violated`), 1 s.
- `Protocol`: 464,235 distinct states, 8 s.

These match the README.

### Edits applied in a scratch copy and checked with TLC

| Edit | Model | TLC reported | Matches README |
|---|---|---|---|
| Mistake 1: `lastId' = (IF f.id = None THEN 0 ELSE f.id)` in `OnStart` | Protocol | Invariant YieldsSelected is violated | yes |
| Mistake 3: `CloseStore` without `/\ ~Serving` | Protocol | Invariant NoStoreClosed is violated | yes |
| Mistake 5: `OnEvent` without `~cstarted \/` | BrokenServer | Invariant YieldsSelected is violated | yes |
| Mistake 7: `UNCHANGED wait` in `OnStart` | Protocol | Action property StartResetsWait is violated | yes |
| Mistake 9: `OnClosed` sets `cstate' = "stopped"` | Protocol | Temporal properties were violated | yes |
| Own: `OnStart` without the wrong-id check (`IF cstarted`) | BrokenServer | Invariant NoBadAccepted is violated | n/a |
| Own: `OnStart` requires `f.id = lastId` even with no `Last-Event-ID` | Protocol | Temporal properties were violated | n/a |
| Own: reachability `Assert`s in `AcceptWhileDraining` and in `SendError` before the start frame | Protocol | Assert reached (both can be reached) | n/a |
| Own: reachability `Assert` in `SendStoreClosed` | Protocol | not reached (as the shutdown order requires) | n/a |

Five of the ten claimed mistakes were reproduced, each with the property the README names.

## Behaviour the model asserts beyond section 7

`OnEvent` treats an event frame whose `id` is not above the last `id` as malformed. Section 7 does not list this among the client's rules, though the Rust client does it. The README ("Findings" 2) and `TIDY.md` (S2 item 2) record it and propose adding it to section 7. Recorded, not a defect.

## Findings

- **F1 (missing): the response headers (rule 3).** `spec/README.md` neither quotes nor accounts for "200 with `Content-Type: text/event-stream`, `Cache-Control: no-cache, no-transform` and `X-Accel-Buffering: no`". Fix: quote the sentence and state that the header values are not modelled, giving the reason (for example, they set no order of frames; `Accept` is the 200).

## Notes (not failing)

- **N1.** The README quotes elide two rules with "[...]": the CR/LF rule, and the server's duty to send the first frame promptly. The model covers each by subsumption (`SendError` at any time; `GiveUpQuiet` at any time and "time is not modelled"), but the README does not say so. One clause each would make the record complete.
- **N2.** Authorisation: only a revoked grant (`Refuse`) is modelled. A read scope narrowed between connections, which changes the selection on a resume, is not modelled and has no recorded reason. Section 7 states only the revocation consequence, so this is not counted as missing.
- **N3.** Decision 86 asks for a model "of the stream ordering invariant". The model assumes the watermark part of that invariant: the server reads all of `log`, and every sequence in it is committed. It checks only the client-visible consequence (in order, no gap). The README records this. Whether that satisfies decision 86 is for the lead or the founder to judge, not this review.
