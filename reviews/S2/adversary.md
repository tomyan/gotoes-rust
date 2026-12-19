Commit: 6f80b7a325ba6ce347c99bf0e7c1392a24a1c99f
Verdict: capped

# Slice S2: test-adversary review, confirm pass at 6f80b7a (round 2's rules)

Reviewed `spec/` at 6f80b7a (base b68b223). The previous pass, at 9976f04, was `capped` with one survivor, R-5, class (b), recorded in TIDY.md item 7. The only change since then outside `reviews/` (`git diff 9976f04 6f80b7a -- spec`): in `Receive`, the ghost `gMustStop` is set by nested `IF/THEN/ELSE` in place of a `CASE`, in this order: keep an earlier cause; else a `gotoes.error` frame gives `"store_closed"` or `"error"` by its kind; else a frame `Malformed` judges malformed gives `"malformed"`; else `"none"`. Rounds are capped at two, so round 2's verdict rules apply.

How I checked: each attempt is one edit to a copy of `spec/LiveStream.tla` from a scratch worktree at 6f80b7a, run with TLC (the pinned jar, `spec/.tools/tla2tools.jar`), `-workers 1 -deadlock`, one model per run. Every run used screening copies of `models/Protocol.cfg` and `models/BrokenServer.cfg` in which only `MaxEvents = 2` is changed ("P2" and "B2"). No run used the committed bounds, and `spec/check` was not run as a whole. The model as committed passes both: B2 with 1,907,332 distinct states and P2 with 1,233,830, the same counts as at 9976f04. The `CASE` and the nested `IF`s give the same ghost on every state reached.

## Earlier survivors and earlier wrong clients

| Id | Edit | Config | Result |
|---|---|---|---|
| N-3 (a) | `OnStart` and `OnEvent`: `THEN StopAt("error")` in place of `THEN StopAt("malformed")` | B2 | caught: `Invariant ErrorStops is violated` (3,597 distinct states) |
| W-1 | `OnError`: `StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE "malformed")` | P2 | caught: `ErrorStops` (358) |
| W-2 | `Refuse`: `cerr' = "error"` in place of `cerr' = "refused"` | P2 | caught: `ErrorStops` (13) |
| W-3 | `OnStart` only: `THEN StopAt("error")` | B2 | caught: `ErrorStops` (4,089) |
| W-4 | `OnEvent` only: `THEN StopAt("error")` | B2 | caught: `ErrorStops` (3,597) |
| W-6 | `Refuse`: `cerr' = "malformed"` | P2 | caught: `ErrorStops` (13) |
| W-7 | `OnError`: `StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE IF ~cstarted THEN "malformed" ELSE "error")` | P2 | caught: `ErrorStops` (358) |
| R-5 (b) | `OnError`: `StopAt("error")` in place of `StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE "error")` | P2 | **still passes** (1,233,830 distinct states, the committed count) |

There was no W-5 in the earlier pass. Every number matches the 9976f04 report. N-3 and W-1 to W-7 are refused. R-5 still passes for the reason already recorded: no configuration lets the server send `gotoes.error` `store_closed` (`NoStoreClosed` holds), so `ErrorStops`'s `cerr = "store_closed"` clause is never tested.

## The nested IFs' order

Can a frame be both malformed and a `gotoes.error`? No. `Malformed(f)` has two disjuncts, guarded by `f.k = "start"` and `f.k = "event"`, and an error frame has `k = "error"` (`ErrorFrame`). So it does not matter that the `IF` tests `f.k = "error"` before `Malformed(f)`. No frame can match both branches. That overlap was what the cold review found in the old `CASE`'s guards. It was not reachable, which is why TLC's results did not change.

Can a first cause be overwritten? No. The outer `IF gMustStop # "none" THEN gMustStop` keeps the first cause in `Receive`, and `Refuse` keeps it in the same way (`IF gMustStop = "none" THEN "refused" ELSE gMustStop`). A correct client also stops when it records a cause, and `Receive` (`cstate = "open"`) and `Refuse` (`cstate = "connecting"`) cannot fire once it has stopped. A wrong client that does not stop at the first cause leaves `cstate # "stopped"` while `gMustStop # "none"`. `ErrorStops` refuses that in the same step, before any second cause can arrive. The two new attempts below are clients of that kind.

| # | Wrong model | Diff | Config | Result |
|---|---|---|---|---|
| X-1 | A `gotoes.error` read before the connection's start frame is ignored like a heartbeat. The client keeps reading, so the ghost's first cause (`"error"`) is left behind while the client reads on | `OnError(f) ==` gains a first line `IF ~cstarted THEN UNCHANGED <<cliVars, gAfter, gStartWm, gBad, gEndSeen>> ELSE` | P2 | caught: `ErrorStops` (358 distinct states) |
| X-2 | An event frame whose id is not above the last id is skipped as a duplicate instead of stopping the client, which then reads later frames | `OnEvent`: `IF ~cstarted \/ (lastId # None /\ f.id <= lastId) THEN StopAt("malformed")` becomes `IF cstarted /\ lastId # None /\ f.id <= lastId THEN UNCHANGED <<cliVars, gAfter, gStartWm, gBad>> ELSE IF ~cstarted THEN StopAt("malformed")` | B2 | caught: `ErrorStops` (124,842 distinct states) |

Both are refused. X-2 is the README "Findings" 2 case, the frame section 7 does not list. `ErrorStops` requires a stop at `"malformed"` for it, as recorded before. That is a known finding about section 7, not a new strength.

## Class (c) variants

- Changing the ghost and the client together, for example swapping the inner `IF f.kind = "store_closed"` in `Receive` to give `"error"` together with R-5 in `OnError` (not run). Or reordering the ghost so that `Malformed(f)` is tested first and changing a client to match. These edits change the ghost, not only the client, and no test inside the model can refuse an edit to its own ghost. Swapping the order of the ghost's two inner tests alone changes nothing, since no frame matches both.

## Entries for TIDY.md

- `reviews/S2/adversary.md` R-5, class (b): a client that maps `gotoes.error` `store_closed` to a plain error passes every configuration, because none lets the server send `store_closed` (the shutdown order forbids it, and `NoStoreClosed` holds). This is already TIDY item 7, and nothing changed. It would be refused by a configuration in which the store can close under a served stream outside a shutdown, since `ErrorStops` already checks `cerr = "store_closed"` once that frame is read. The Rust client's tests of section 10's kinds (`crates/gotoes-client/tests/client/errors.rs`, `tests/client/live_empty_start.rs`) cover it for the code.
