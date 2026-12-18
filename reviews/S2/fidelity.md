Commit: 3044c057e11239ac3e6921e1ea0f8bcc93a2787c
Verdict: pass

# Fidelity review of slice S2, round 2

Base `b68b223`, commit `3044c05`. Round 1 reviewed `45d43be` and failed it on one missing rule (the response headers), with notes N1 to N3. This round reads the fixes (`git diff 45d43be 3044c05 -- spec TIDY.md`) and checks every rule again against the changed model. The Go reference is `gotoes` at `d9c89c7` (`docs/design/event-storage.md`, "Stream ordering invariant", read in full). `PROTOCOL.md` section 7 is read from gotoes-meta at `a61a75a`. PLAN.md decisions 78, 80, 82 and 83 are the same as in round 1.

The slice has no Rust code and ports no Go tests. For this slice the table lists rules, not Go tests. Each rule is recorded as one of:
- modelled: the action or property that holds it;
- not modelled, with the reason recorded in `spec/README.md`;
- missing: neither.

No rule is missing.

## Round 1 findings, checked again

| Item | Round 1 | Now |
|---|---|---|
| F1: response headers | missing | Fixed. README quotes "200 with `Content-Type: text/event-stream`, `Cache-Control: no-cache, no-transform` and `X-Accel-Buffering: no`" and gives the reason they are not modelled: they set no order of frames, and a proxy that buffered would only delay frames, which the model already allows. `Accept` is the 200. |
| N1: CR/LF rule and the "promptly" rule elided | note | Fixed. README says the CR/LF case is one case of `SendError`, and that a server that is not prompt is a quiet connection, which `GiveUpQuiet` covers at any time. |
| N2: read scope narrowed between connections | note | Fixed. README says a scope that changes without being revoked is not modelled, because `Selected` is fixed, and that section 7 states only the revoked case. |
| N3: ordering invariant assumed, not modelled | note | Fixed. The model now has held sequences (`StoreAppend` with `"pending"`), `StoreCommit` and `StoreRollBack` in any order, gap markers (`"gap"`), the contiguous watermark `Wm`, and `SendNext` reads only up to `Wm`. Rows below. |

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
| 12 | `gotoes.error` when the store's stream returns an error after the 200, then close | modelled | `SendError`, `SendStoreClosed`; `ErrorStops`; `StoppedAtError`; `FinalIsFinal`. |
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
| 25 | On `gotoes.error`, return it and do not reconnect | modelled | `OnError` via `StopAt`; `ErrorStops`; `StoppedAtError`; `FinalIsFinal`. |
| 26 | Give up on a non-5xx error response; try again on a 5xx | modelled | `Refuse`; `NoStream`; `StoppedAtError`. Mistake 13. |
| 27 | Give up when the caller cancels | not modelled, reason recorded | README: cancelling ends the stream at once and yields nothing more. |
| 28 | Waits start at 100 ms and double to at most 5 s | modelled as an index, time not modelled (reason recorded) | `Reconnect` `Min(wait + 1, MaxWait)`; `WaitRule` (replaces `StartResetsWait`): each reconnect raises the index to at most the longest, nothing but a reconnect or an accepted start frame changes it. Mistakes 15 to 18. Note N4. |
| 29 | No frame for three heartbeat intervals means closed; `GoToES-Heartbeat-Ms` | modelled, time abstracted | `GiveUpQuiet` at any time within `MaxDrops`. |
| 30 | Malformed: an event frame before the start frame | modelled | `OnEvent` `~cstarted`; `EventFirst`. Mistake 5. |
| 31 | Malformed: a second start frame on one connection | modelled | `OnStart` `cstarted`; `SecondStart`; `NoBadAccepted`. Mistake 2. |
| 32 | Malformed: a start frame whose `id` is not the `Last-Event-ID` sent | modelled | `OnStart` `lastId # None /\ f.id # lastId`; `WrongStartId`; `NoBadAccepted`. |
| 32a | After any of the three, do not reconnect | modelled | `StopAt`; `StoppedAtError`; `FinalIsFinal`. Mistake 14. |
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
| Detail 3: gap markers and checkpoints are never returned | modelled (markers); checkpoints not modelled, reason recorded | `Sel` requires `"committed"`. Own edit (`SendNext` also sends `"gap"` rows): `Invariant YieldsSelected is violated`. Checkpoints: README lists them as not modelled. |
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
| `YieldsSelected`, `EndedComplete`, `NoBadAccepted`, `NoStoreClosed`, `NowStartsAtWatermark`, `StoppedAtError`, `StartIsSelector` | yes | yes | yes |
| `EndEnds`, `ErrorStops` | yes | no | yes |
| `FinalIsFinal`, `WaitRule` | yes | yes | yes |
| `WaitingReconnects`, `Liveness` | yes | no | yes |

`TypeOK` is in all three as well. `StartResetsWait` is gone from the model and from every `.cfg`.

## Mistake table, spot-checked

Each edit applied to a copy of `spec/` from the scratch worktree at `3044c05`, run with `tlc2.TLC -workers 1 -deadlock`, jar `spec/.tools/tla2tools.jar`.

| Row | Edit | Model | TLC reported | Matches README |
|---|---|---|---|---|
| 11 | `SendNext`: `spos < Len(log)` for `spos < Wm` | Protocol | Invariant YieldsSelected is violated | yes |
| 12 | `Resolve` `"now"`: after the highest committed sequence | Protocol | Invariant StartIsSelector is violated; with `StartIsSelector` removed from the cfg, Invariant NowStartsAtWatermark is violated | yes (both claims) |
| 13 | `Refuse`: `cstate' = "waiting"` | Protocol | Invariant StoppedAtError is violated | yes |
| 14 | `StopAt`: `waiting` for `"malformed"` | BrokenServer | Invariant StoppedAtError is violated | yes |
| 17 | `Accept`: `wait' = 0` | Protocol | Action property WaitRule is violated | yes |
| 20 | `Resolve` `"time"`: `after \|-> FromSeq` | Protocol | Invariant StartIsSelector is violated | yes |
| 23 | `Resolve` `"latest"`: `LatestOf(LatestType)` for `LatestOf(LatestType) - 1` | Latest | Invariant StartIsSelector is violated | yes |
| own | `SendNext` also sends a `"gap"` row | Protocol | Invariant YieldsSelected is violated | n/a |

Unmodified: `Latest` passes ("No error has been found", 29 s); `LatestStart.fails` fails with `Invariant YieldsSelected is violated`, as its first line asks. Full passes of `Protocol` and `BrokenServer` were not rerun, as the brief asked (README: 332 s and 128 s on 4 workers).

## Behaviour the model asserts beyond section 7

Unchanged from round 1: `OnEvent` treats an event frame whose `id` is not above the last `id` as malformed. Section 7 does not list it; README "Findings" 2 and `TIDY.md` S2 item 2 record it. Recorded, not a defect.

## Notes (not failing)

- **N4.** `MaxWait` dropped from 2 to 1 in every configuration. With two wait levels, a reconnect that jumps straight to the longest wait gives the same result as `Min(wait + 1, MaxWait)`, so TLC no longer tells doubling apart from jumping to the cap. With `MaxWait = 2` it could. README gives the reason for the bound ("the least that has a cap to reach"), and time is not modelled, so this is a weaker check of rule 28 at the chosen bound, not a missing rule.
- **N5.** `Sel` is shared by `SendNext` and `Expected`, so a mistake in `Sel` itself (for example, treating a `"gap"` row as selected) would change both sides and not be caught. A mistake in the server's use of it is caught (own edit above).
