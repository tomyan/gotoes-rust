Commit: 9976f045607acdbcae0eee43474b2251c2f0a843
Verdict: pass

# Fidelity review of slice S2, round 4

Base `b68b223`, commit `9976f04`. Round 3 reviewed `c3c9601` and passed it. This round reads `git diff c3c9601 9976f04 -- spec TIDY.md` and checks each rule's place in the model and its recorded reason again. Section 7 is read from gotoes-meta `PROTOCOL.md` at `a61a75a` (the "Client" paragraph read again: it lists three malformed frames). PLAN.md decisions 78, 80, 82 and 83 and the Go reference for the stream ordering invariant (`gotoes` `docs/design/event-storage.md`) are unchanged since round 3.

The slice has no Rust code and ports no Go tests. The table lists rules, not Go tests. Each rule is one of: modelled (the action or property that holds it); not modelled, with the reason recorded in `spec/README.md`; missing.

No rule is missing, and no rule lost its part of the model or its recorded reason in this change. The diff touches only `gMustStop`, `Refuse`, `Receive`, the comment on `Malformed`, `ErrorStops`, README's `ErrorStops` row, the mistake count, the mistake table's preamble and row 30, and TIDY S2's count and item 7. No action that holds a rule below lost a conjunct.

## What changed, checked

| Change | Check | Result |
|---|---|---|
| `gMustStop` is now the cause of a stop (`"none"`, `"error"`, `"store_closed"`, `"malformed"`, `"refused"`), the first one recorded | `Init` sets `"none"`; `Refuse` sets `"refused"` only when `"none"`; `Receive` keeps an existing cause, else `"store_closed"` / `"error"` for a `gotoes.error` by kind, `"malformed"` when `Malformed(f)`, else `"none"`. Every other action still lists it as unchanged (grep of the model). The values are the same strings `StopAt` and `Refuse` write to `cerr`, and `OnError` maps the kind to `cerr` exactly as `Receive` maps it to `gMustStop`. | correct |
| `ErrorStops == gMustStop # "none" => cstate = "stopped" /\ cerr = gMustStop` | Strictly stronger than round 3's form: still holds rules 25, 26 and 32a (the client does not reconnect), and now also that it records the cause. Mistakes 13, 14, 25, 26 still caught (25 reproduced). It is consistent with the committed model: `Latest` passes with it. | correct |
| Comment on `Malformed` and README's `ErrorStops` row | Now say that three of `Malformed`'s conditions are section 7's (event frame before the start frame, decision 83; second start frame and start frame whose `id` is not the last `id`, decision 80) and the fourth, an event frame whose `id` is not above the last `id`, is the Rust client's, recorded in README "Findings" 2 and TIDY S2 item 2. Matches section 7's "Client" paragraph at `a61a75a`. The conditions themselves are unchanged and still identical to those of `OnStart` and `OnEvent`. | correct; round 3's description of `Malformed` as "a frame section 7 calls malformed" is corrected |
| README mistake 30, preamble, count 29 to 30; TIDY count 24 to 30 | Row 30 reproduced (below). TIDY's earlier "24" was stale since round 2; 30 matches README. | consistent |
| TIDY S2 item 7 | R-5 (class (b), `store_closed` read as another error) is still left; README "What the model does not check" still records why (no configuration sends `store_closed`; `NoStoreClosed` holds the server's side; the Rust client's tests hold the reading). Item 7 notes `ErrorStops` would now check the kind whenever such a frame is read, which is what the model says. | a recorded reason, not a missing rule |

## Section 7: the request and the response

| # | Rule | Status | Where |
|---|---|---|---|
| 1 | Request: `GET /v1/events/stream?query=`; `QueryEvents` with `Stream`; `from_primary` and `at_least_sequence` refused | not modelled, reason recorded | README: they are refused before any stream exists. The query is `mode`, `toSeq` and `Selected`, fixed at `Init`. |
| 2 | Resuming: `Last-Event-ID` replaces every start selector and `latest_n` with `since_sequence`, and keeps `to_sequence` and the filters | modelled | `Resolve(lei)`; `toSeq` and `Selected` are constants. Mistake 6. |
| 2a | A malformed `Last-Event-ID` is refused with 400 | not modelled, reason recorded | README: the client never sends one. |
| 3 | Response: 200 with the three headers | 200 modelled; headers not modelled, reason recorded | `Accept`; README paragraph after the quote (F1 above). |
| 4 | Start frame with an `id`, once the start is resolved, before any event frame; the sequence the stream starts after, for every caller; a resume from it yields what the original would have | modelled | `StartStream` after `Accept`, before `SendNext` can run; `Resolve` for `"now"` uses `Wm` over every row, not only `Selected`; `YieldsSelected` against `gAfter`; `StartIsSelector` (new, written apart from `Resolve`). |
| 5 | Empty `id` for `from_time`, `from_interval`, `from_latest_schema_type`; a reconnect before the first event repeats the request with no `Last-Event-ID` | modelled | `Resolve` gives `None` for `"time"` and `"latest"`; `OnStart`; `Reconnect`. Mistake 1. `Latest.cfg` (new) checks a `"latest"` start with no interruption; `LatestStart.fails.cfg` records finding 1 (reproduced: `Invariant YieldsSelected is violated`). |
| 6 | A client must not yield the start frame | modelled | `OnStart` leaves `yielded` unchanged; `YieldsSelected`. |
| 7 | Heartbeats may come before the start frame | modelled | `SendHeartbeat` while `Serving`, which includes `"resolving"`. |
| 8 | The first frame that is not a comment is the start frame or `gotoes.error` | modelled | In `"resolving"` the server's actions are `StartStream`, `SendError`, `SendStoreClosed`, `Drop`, `EndStream` (and `EventFirst`/`WrongStartId` only for a broken server). |
| 9 | Event frames, one per event, in strictly increasing order | modelled | `SendNext` (`spos + 1`); `YieldsSelected`. Schema type and data lines: not modelled, reason recorded (per-frame check, no state). |
| 10 | Control frames: `event:` with no `id:`; told apart by the `id:` line | not modelled, reason recorded | README: per frame; frames have a kind. |
| 11 | `gotoes.stream_end` at `to_sequence`, then close | modelled | `SendEnd`; `EndedComplete`; `EndEnds`. |
| 12 | `gotoes.error` when the store's stream returns an error after the 200, then close | modelled | `SendError`, `SendStoreClosed`; `ErrorStops` (over the ghost `gMustStop`, set by `Receive` on any `gotoes.error` to `"error"` or `"store_closed"` by kind; the client must record that cause); `StoppedAtError`; `FinalIsFinal`. The client's reading of the error's kind is not checked, reason recorded (README, "What the model does not check"; R-5). |
| 13 | Schema type with CR or LF: `gotoes.error` `internal` and close | modelled by subsumption, now recorded | `SendError` at any point; README, control-frames paragraph. |
| 14 | Heartbeat at the interval; first frame promptly after the 200 | modelled, time not modelled (reason recorded) | `SendHeartbeat`; `GiveUpQuiet`; README heartbeat paragraph. |
| 15 | Close with no final frame on write timeout | modelled | `Drop`, losing unwritten frames (`SubSeq`). Mistake 4. |
| 16 | Close with no final frame at the maximum duration | modelled | `Drop`. |
| 17 | Close with no final frame at shutdown | modelled | `BeginShutdown`, `EndStream`. |
| 18 | Shutdown closes each stream's connection before the store; no `store_closed` | modelled | `CloseStore` (`~Serving`); `NoStoreClosed`, now on the server's side (`sphase # "store_closed"`). Mistakes 3 and 24. |
| 19 | A stream arriving during shutdown may be answered 200 and closed before any frame | modelled | `AcceptWhileDraining`. |
| 20 | Authorisation resolved at each connection; the maximum duration bounds a revoked grant | modelled; a narrowed scope not modelled, reason recorded | `Refuse` with `Drop`; README (N2 above). |

## Section 7: the client

| # | Rule | Status | Where |
|---|---|---|---|
| 21 | Reconnect after a close with neither final frame | modelled | `OnClosed`, `GiveUpQuiet`, `Reconnect`; `Liveness`, `WaitingReconnects` (new). Mistakes 9 and 19. |
| 22 | `Last-Event-ID` is the last `id` received, or none after an empty-`id` start with no event since | modelled | `Reconnect` `req' = lastId`; `OnStart`, `OnEvent`. Mistakes 1 and 4 (mistake 4 is now caught by `StartIsSelector`). |
| 23 | Yield each event once | modelled | `YieldsSelected`; `EndedComplete`. Mistake 10. |
| 24 | On `gotoes.stream_end`, end | modelled | `OnEnd`; `EndEnds`; `FinalIsFinal`. Mistake 8. |
| 25 | On `gotoes.error`, return it and do not reconnect | modelled | `OnError` via `StopAt`; `ErrorStops` over `gMustStop`, set apart from the client's handling, now checking `cerr` equals the cause; `StoppedAtError`; `FinalIsFinal`. Which kind is returned (`store_closed` or another): not checked, reason recorded (README, "What the model does not check"; no configuration lets a server send `store_closed`, and `NoStoreClosed` holds the server's side). |
| 26 | Give up on a non-5xx error response; try again on a 5xx | modelled | `Refuse` sets `gMustStop`; `NoStream`; `ErrorStops`, `StoppedAtError`. Mistakes 13 and 25 (25 reproduced again at `9976f04`). Own edit at `9976f04`: `Refuse` records `cerr' = "error"` in place of `"refused"`: `Invariant ErrorStops is violated` (13 states), which round 3's `ErrorStops` did not check. |
| 27 | Give up when the caller cancels | not modelled, reason recorded | README: cancelling ends the stream at once and yields nothing more. |
| 28 | Waits start at 100 ms and double to at most 5 s | modelled as an index, time not modelled (reason recorded) | `Reconnect` `Min(wait + 1, MaxWait)`; `WaitRule`. `MaxWait = 2` in every configuration, so doubling is told apart from a jump to the longest and from two doublings at once. Mistakes 15 to 18, 28 and 29 (28 and 29 reproduced). Round 2's N4 is closed. |
| 29 | No frame for three heartbeat intervals means closed; `GoToES-Heartbeat-Ms` | modelled, time abstracted | `GiveUpQuiet` at any time within `MaxDrops`. |
| 30 | Malformed: an event frame before the start frame | modelled | `OnEvent` `~cstarted`; `Malformed` (`f.k = "event" /\ ~cstarted`); `EventFirst`. Mistake 5. |
| 31 | Malformed: a second start frame on one connection | modelled | `OnStart` `cstarted`; `Malformed` (`f.k = "start" /\ cstarted`); `SecondStart`; `NoBadAccepted`. Mistake 2. |
| 32 | Malformed: a start frame whose `id` is not the `Last-Event-ID` sent | modelled | `OnStart` and `Malformed`, both `lastId # None /\ f.id # lastId`. Before the start frame `lastId` is the `Last-Event-ID` sent (`Reconnect` sets `req' = lastId`, and `lastId` changes only on an accepted frame), so this is section 7's rule. `WrongStartId`; `NoBadAccepted`. Own edit (drop the id check from `OnStart`): `Invariant NoBadAccepted is violated` on `BrokenServer`. |
| 32a | After any of the three, do not reconnect | modelled | `StopAt("malformed")`; `ErrorStops` over `gMustStop` (set to `"malformed"` by `Malformed`, apart from what the client does; the client must record `"malformed"`); `StoppedAtError`; `FinalIsFinal`. Mistakes 14, 26 and 30 (30 reproduced at `9976f04`: `Invariant ErrorStops is violated`). |
| 33 | After a reconnect with no `Last-Event-ID`, accept any start frame | modelled | `OnStart` accepts when `lastId = None`. |
| 34 | A start frame, with or without a sequence, resets the wait to 100 ms | modelled | `OnStart` `wait' = 0`; `WaitRule`. Mistake 7. |
| 35 | `Online` false, `QueuedCount` 0, `Position.Sequence` | not modelled, reason recorded | README: no rule of the stream's order depends on them. |

## Decisions and the ordering invariant

| Rule | Status | Where |
|---|---|---|
| Decision 78 (empty `id` for a start not at a sequence) | modelled | `Resolve` for `"time"` and `"latest"`; `OnStart`; mistake 1; `Latest.cfg`; finding 1. |
| Decision 80 (the client's start-frame rules) | modelled | `OnStart`, rules 31 to 34. |
| Decision 82 (shutdown order; a stream during shutdown) | modelled | `CloseStore`, `EndStream`, `AcceptWhileDraining`; `NoStoreClosed`; mistakes 3 and 24. Section 9 waits: not modelled, reason recorded. |
| Decision 83 (an event frame before the start frame) | modelled | `OnEvent`; `EventFirst`; mistake 5. |
| Invariant: strictly increasing sequence order | modelled | `SendNext`; `YieldsSelected`. |
| Invariant: never deliver N while a lower sequence can still commit | modelled | `SendNext` guard `spos < Wm`; `YieldsSelected` (a held sequence that commits after the stream passed it breaks the prefix). Mistake 11, reproduced. |
| Invariant: a reader advances only up to the contiguous watermark (committed row, event or gap marker) | modelled | `Wm` counts committed and `"gap"` rows, stops below the first `"pending"`. |
| "Why PostgreSQL needs it": sequences allocated at insert, committed in any order; a rollback leaves its sequence unused for ever | modelled | `StoreAppend` (held), `StoreCommit`, `StoreRollBack`, any order across sequences; a `"gap"` row never becomes anything else. |
| Detail 1: contiguity is judged over every row; filters do not change it | modelled | `Wm` over all of `log`; `Sel` applies the filter only to delivery. |
| Detail 2: gap fill with markers, the fill's wait, the append retry after a lost sequence | not modelled, reason recorded | README: they decide when a sequence stops being held, which `StoreCommit` and `StoreRollBack` already let happen at any time. The rollback outcome (a gap marker) is modelled. |
| Detail 3: gap markers and checkpoints are never returned | modelled (markers); checkpoints not modelled, reason recorded | `Sel` requires `"committed"`; `YieldsCommitted` reads the store apart from `Sel`. Mistake 27 (`Sel` itself lets `"gap"` rows through) reproduced: `Invariant YieldsCommitted is violated`. Checkpoints: README lists them as not modelled. |
| Detail 4: a reader delivers what is readable before it waits | not modelled, reason recorded | Covered by the same README sentence as detail 2 (when a sequence stops being held); fairness on `SendNext` delivers below `Wm`. |
| Persisted watermark, notifications, shared reader and buffer, erasure | not modelled, reason recorded | README lists the persisted watermark, checkpoints, erasure and the shared reader's buffer as not modelled, with the reason above; TIDY S2 item 6 repeats it. |
| Start positions: `FromNow` after the bound (contiguous watermark at open); none missed | modelled | `Resolve` `"now"` after `Wm`; `NowStartsAtWatermark`; `StartIsSelector`. Mistakes 12 and 21. |
| Start positions: `FromLatestSchemaType` at the latest event of the type at or below the bound; from the beginning when none | modelled | `LatestOf` over `1..Wm`; `StartIsSelector` with `gStartWm`. Mistake 23. |
| Start positions: `LatestN` | not modelled as a mode, reason recorded | README: its start frame carries a sequence, so its resume is that of `"since"`. Decisions 87, 88 and 90 postdate `a61a75a`; TIDY S2 item 6 records that they are not modelled. |
| Start positions: no selector or `FromTime` starts before sequence 1 | modelled | `Resolve` `"first"` (0) and `"time"` (`FromSeq - 1`, the store skipping to what it selects); `StartIsSelector`. Mistake 20. |
| Memory store: contiguous by construction | modelled | README: the case where every append commits at once (a behaviour of the model). |

## Properties and configurations

Every property in README's table is listed in a `.cfg`:

| Property | Protocol | BrokenServer | Latest |
|---|---|---|---|
| `YieldsSelected`, `YieldsCommitted`, `EndedComplete`, `NoBadAccepted`, `ErrorStops`, `NoStoreClosed`, `NowStartsAtWatermark`, `StoppedAtError`, `StartIsSelector` | yes | yes | yes |
| `EndEnds` | yes | no | yes |
| `FinalIsFinal`, `WaitRule` | yes | yes | yes |
| `WaitingReconnects`, `Liveness` | yes | no | yes |

`TypeOK` is in all three. `LatestStart.fails.cfg` lists only `YieldsSelected`, as its expected failure needs.

## Mistake table, spot-checked

Each edit applied to a copy of `spec/LiveStream.tla` from a scratch worktree at `9976f04` (detached), run with `tlc2.TLC -workers 1`, jar `spec/.tools/tla2tools.jar`. Every run stopped at the first violation, in under a second.

| Row | Edit | Model | TLC reported | Matches README |
|---|---|---|---|---|
| 30 | `OnStart` and `OnEvent`: `StopAt("error")` in place of `StopAt("malformed")` | BrokenServer | Invariant ErrorStops is violated (4,489 distinct states) | yes |
| 25 | `Refuse`: `cstate' = "waiting" /\ cerr' = "none"` | Protocol | Invariant ErrorStops is violated (13 states) | yes |
| own | `Refuse`: `cerr' = "error"` in place of `"refused"` | Protocol | Invariant ErrorStops is violated (13 states) | n/a |

Unmodified at `9976f04`: `Latest` passes ("No error has been found", 303,770 distinct states, as README says); `LatestStart.fails` fails with `Invariant YieldsSelected is violated`, as its first line asks. Full passes of `Protocol` and `BrokenServer` were not run, as the brief asked. Round 3's runs of rows 26 to 29 are not repeated: the diff does not touch `OnStart`'s guard, `Sel`, `Reconnect` or `WaitRule`, and row 26's property, `ErrorStops`, only became stronger.

## Behaviour the model asserts beyond section 7

Unchanged: an event frame whose `id` is not above the last `id` is malformed (`OnEvent` and `Malformed`). Section 7 does not list it; README "Findings" 2, `TIDY.md` S2 item 2, and now the comment on `Malformed` and README's `ErrorStops` row record it as the Rust client's rule. Recorded, not a defect.

## Notes (not failing)

- **N4 (round 2): closed** in round 3.
- **N5 (round 2): answered in part.** `YieldsCommitted` catches a `Sel` that selects a row it should not (mistake 27). A `Sel` that selects too little (for example, one that drops a committed event of the selected type) still changes the server and `Expected` alike, and `YieldsCommitted` checks only what was yielded, not that nothing was missed. README's `YieldsCommitted` row claims only the first, so this is a limit of the check, not a wrong claim.
- **N6.** `Malformed` repeats the conditions of `OnStart` and `OnEvent` word for word. It is independent of what the client does with a malformed frame (mistake 26), not of the condition itself: a mistake written into both would not be caught by `ErrorStops`. I read `Malformed` against section 7 (table above): three conditions are section 7's and the fourth is the recorded Rust rule, as the comment now says; `NoBadAccepted` and `YieldsSelected` still catch a weakened condition in `OnStart` (own edit).
- `EndEnds` is not in `BrokenServer.cfg`, unchanged since round 2; `Protocol` and `Latest` hold it.
