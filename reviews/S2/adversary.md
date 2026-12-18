Commit: 9976f045607acdbcae0eee43474b2251c2f0a843
Verdict: capped

# Slice S2: test-adversary review, confirm pass at 9976f04 (round 2's rules)

Reviewed `spec/` at 9976f04 (base b68b223). The previous pass, at c3c9601, was `capped` with two survivors: R-5, class (b), and N-3, class (a). The change since then (`git diff c3c9601 9976f04 -- spec TIDY.md`): the ghost `gMustStop` now records why the client must stop, as `"none"`, `"error"`, `"store_closed"`, `"malformed"` or `"refused"`, keeping the first cause. `ErrorStops` became `gMustStop # "none" => cstate = "stopped" /\ cerr = gMustStop`. Comments, README (mistake 30) and TIDY item 7 were corrected. Rounds are capped at two, so round 2's verdict rules apply.

How I checked: each attempt is one edit to a copy of `spec/LiveStream.tla` in a scratch worktree, run with TLC v1.7.4 (the pinned jar), `-workers 1 -deadlock`, one model at a time. Every run used screening copies of `models/Protocol.cfg` and `models/BrokenServer.cfg` in which only `MaxEvents = 2` is changed ("P2" and "B2"). No run used the committed bounds. On the model as committed, B2 passes (1,907,332 distinct states). P2 also passes at that commit: R-5 does not change any state P2 reaches, and it passed with 1,233,830 distinct states, the same count the earlier pass recorded for the committed model.

## Earlier survivors

| Id | Edit | Config | Result |
|---|---|---|---|
| N-3 (a) | In `OnStart` and `OnEvent`, `THEN StopAt("error")` in place of `THEN StopAt("malformed")` | B2 | caught: `Invariant ErrorStops is violated` (3,597 distinct states) |
| R-5 (b) | In `OnError`, `StopAt("error")` in place of `StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE "error")` | P2 | **still passes** (1,233,830 distinct states, the committed count) |

N-3 is refused. R-5 still passes, as expected. `SendStoreClosed` needs `~storeOpen` while the stream is being served, and no configuration reaches that state (`NoStoreClosed` holds). So no client ever reads the frame, and `ErrorStops`'s new `cerr = "store_closed"` clause is never tested. TIDY item 7 records this.

## New attempts aimed at the change

Each is a wrong client that tries to stop with the wrong recorded cause.

| # | Wrong model | Diff | Config | Result |
|---|---|---|---|---|
| W-1 | A `gotoes.error` other than `store_closed` is recorded as malformed | `OnError`: `... THEN "store_closed" ELSE "malformed")` | P2 | caught: `ErrorStops` (358 distinct states) |
| W-2 | A refusal is recorded as a plain error | `Refuse`: `cerr' = "error"` in place of `cerr' = "refused"` | P2 | caught: `ErrorStops` (13 distinct states) |
| W-3 | Only the start-frame branch records malformed as error (second start, wrong start id) | `OnStart`: `THEN StopAt("error")` | B2 | caught: `ErrorStops` (4,089 distinct states) |
| W-4 | Only the event-frame branch records malformed as error (event first, repeated event) | `OnEvent`: `THEN StopAt("error")` | B2 | caught: `ErrorStops` (3,597 distinct states) |
| W-6 | A refusal is recorded as malformed | `Refuse`: `cerr' = "malformed"` | P2 | caught: `ErrorStops` (13 distinct states) |
| W-7 | A `gotoes.error` read before the start frame is recorded as malformed. A client that treats anything before the start frame as a protocol violation would do this | `OnError`: `... THEN "store_closed" ELSE IF ~cstarted THEN "malformed" ELSE "error")` | P2 | caught: `ErrorStops` (358 distinct states) |

All six are refused, so neither a wrong client that records `"malformed"` for a `gotoes.error` nor one that records a refusal as `"error"` gets past `ErrorStops`. The ghost in `Receive` and `Refuse` is set from the frame and the action, not from `StopAt`. A client edit therefore cannot move the ghost with it.

## Is the new `ErrorStops` too strong?

No finding. The client sets `cerr` only in `StopAt` (from `OnStart`, `OnEvent` and `OnError`) and in `Refuse`. Each of those sets the same cause the ghost records in the same step. The ghost's `CASE` checks `f.k = "error"` before `Malformed(f)`, and `Malformed` only judges start and event frames, so no frame matches two causes. Once the client has stopped, `Receive` and `Refuse` cannot fire, so "the first cause" never meets a second one. The committed model passes B2 and P2 (above), and the commit records all models passing at full bounds. One caveat is already recorded (README "Findings", 2; TIDY item 2): `Malformed` also judges an event frame whose id is not above the last id, which section 7 does not list. `ErrorStops` therefore requires `"malformed"` for that frame. This is a known finding about section 7, not a new strength introduced by this change.

## Class (c) variants

- Changing the ghost and the client together, for example mapping `store_closed` to `"error"` in both `OnError` and the `CASE` in `Receive`, or removing the ghost update from `Refuse` together with W-2 (not run). These edits change the ghost, not only the client. No test inside the model can refuse an edit to its own ghost.

## Entries for TIDY.md

- `reviews/S2/adversary.md` R-5, class (b): a client that maps `gotoes.error` `store_closed` to a plain error passes every configuration, because none lets the server send `store_closed` (the shutdown order forbids it, and `NoStoreClosed` holds). This is already TIDY item 7. It would be refused by a configuration in which the store can close under a served stream outside a shutdown: `ErrorStops` already checks `cerr = "store_closed"` once that frame is read. The Rust client's tests of section 10's kinds (`crates/gotoes-client/tests/client/errors.rs`, `tests/client/live_empty_start.rs`) cover it for the code.
