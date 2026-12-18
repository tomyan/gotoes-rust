Commit: 3044c057e11239ac3e6921e1ea0f8bcc93a2787c
Verdict: capped

# Slice S2: test-adversary review, round 2 of 2

Reviewed `spec/` at 3044c05 against round 1 (45d43be), with the fixes in `git diff 45d43be 3044c05 -- spec`. Each attempt is one edit, or the edits shown, to a copy of `spec/LiveStream.tla` in a scratch worktree, checked with TLC v1.7.4 (the pinned jar), `-workers 1 -deadlock`.

To screen attempts I used copies of `Protocol.cfg` and `BrokenServer.cfg` with `MaxEvents = 2` and nothing else changed ("P2", 977,210 distinct states; "B2", 1,842,752). Both pass on the model as committed, and so does `Latest.cfg` (279,118). A caught attempt below was caught on P2, B2 or `Latest.cfg` as named. A survivor was confirmed at the committed bounds as follows:

- R-1, R-3 and R-4: one combined copy (all three edits together) against the full `models/Protocol.cfg`. The result is given under "Full-bound confirmation" at the end.
- R-2: on its own against the full `models/BrokenServer.cfg`. It passed (23,047,602 distinct states, 5 min 21 s).
- R-3: also on its own against `models/Latest.cfg`. It passed (313,732 distinct states).

## Round-1 survivors on the new model

All ten wrong models of round 1 were applied again to the new model (only `gStartWm` had to be added to the UNCHANGED lists). Nine are now refused. Of S-10, only the part that hid mistake 3 is refused.

| Round 1 | Edit | Now caught by |
|---|---|---|
| S-1 | `Refuse`: `cstate' = "waiting"` (cerr `"refused"`) | P2, `Invariant StoppedAtError` |
| S-2 | `StopAt`: `cstate' = (IF e = "malformed" THEN "waiting" ELSE "stopped")` | B2, `Invariant StoppedAtError` |
| S-3 | `Reconnect`: `wait' = wait` | P2, `Action property WaitRule` |
| S-4 | `Reconnect`: `Min(wait + 1, MaxWait - 1)` | P2, `WaitRule` |
| S-5 | `Accept`: `wait' = 0` | P2, `WaitRule` |
| S-6 | `OnHeartbeat`: `wait' = 0` | P2, `WaitRule` |
| S-7 | `Reconnect`: guard `/\ wait < MaxWait` | P2, temporal (`WaitingReconnects`; MaxDrops is still 2) |
| S-8 | `Resolve`: `"time"` after `FromSeq`; `"now"` after 0; `"since"` after `SinceSeq + 1` | P2, `Invariant StartIsSelector` (all three) |
| S-9 | `Resolve`: `"latest"` after `LatestOf(LatestType)` | `Latest`, `StartIsSelector` |
| S-10 with mistake 3 | `OnError`: `StopAt("error")`, and `CloseStore` without `~Serving` | P2, `Invariant NoStoreClosed` |
| S-10 alone | `OnError`: `StopAt("error")` | **not caught** (P2 passes, 977,210 states). Listed again below as R-5 |

## Survivors

### R-1 (a): the client retries a refusal as if it were a 5xx

```diff
 Refuse ==
     /\ cstate = "connecting" /\ phase = "running"
-    /\ cstate' = "stopped" /\ cerr' = "refused" /\ gDisrupted' = TRUE
+    /\ cstate' = "waiting" /\ cerr' = "none" /\ gDisrupted' = TRUE
```

Passed P2 (1,012,668 states). This client puts the non-5xx response in its retry branch, and that branch records no error. It is the usual way to get S-1 wrong: a client that retries does not also keep an error. `StoppedAtError` reads the client's own `cerr`, so a client that does not set it is not checked. `Refuse` sets `gDisrupted`, so `Liveness` does not apply, and nothing else looks at the refusal. As in round 1, this client retries a revoked grant for ever.
Needed: a ghost `gRefused`, set by `Refuse`, with the invariant `RefusedStops == gRefused => cstate = "stopped"` in Protocol (round 1 suggested this as the better form).

### R-2 (a): the client treats a malformed response as a closed connection

```diff
 StopAt(e) ==
-    /\ cstate' = "stopped" /\ cerr' = e
+    /\ cstate' = (IF e = "malformed" THEN "waiting" ELSE "stopped")
+    /\ cerr' = (IF e = "malformed" THEN "none" ELSE e)
```

Passed B2 (2,551,622 states) and the full `BrokenServer.cfg` (23,047,602 states). The cause is the same as R-1: `StoppedAtError` trusts `cerr`. SSE clients often reconnect on any read or parse failure. Section 7 says the client "does not reconnect after" a malformed response. The broken frame is refused, so `gBad` stays false, and the reconnect reaches a server that keeps the rules.
Needed: a ghost `gMalformed`, set where `OnStart` or `OnEvent` takes the malformed branch, with `gMalformed => cstate = "stopped"` in BrokenServer. (If the ghost is set in `StopAt`, the mutant above moves it with the client's code. It has to be set at the decision.)

### R-3 (a): gap markers are delivered, because selection is shared by the server and the properties

```diff
-Sel(s) == log[s].st = "committed" /\ log[s].t \in Selected
+Sel(s) == log[s].st # "pending" /\ log[s].t \in Selected
```

Passed P2 (1,101,504 states) and `Latest` (313,732). This is the server that reads "every row the watermark has passed" and sends the rolled-back sequence's gap marker as an event. Detail 3 forbids that. `SendNext` (what the server sends), `Expected` (and through it `YieldsSelected`, `EndedComplete`) and `Complete` (`Liveness`) all use `Sel`. Round 1's S-8 had the same shape with `Resolve`. If only the server is changed (`SendNext` tests `log[s].st # "pending"` itself, attempt A-1 below), `YieldsSelected` catches it. That shows the gap rows are reached, and that what lets R-3 through is the shared definition.
Needed: an invariant that does not use `Sel`, for example

```tla
YieldsCommitted ==
    \A i \in 1..Len(yielded) :
        log[yielded[i]].st = "committed" /\ log[yielded[i]].t \in Selected
```

in Protocol and Latest. Checked: with `YieldsCommitted` added to P2, R-3 is refused (`Invariant YieldsCommitted is violated`, 23,610 states).

### R-4 (a): the wait grows faster than doubling, which `MaxWait = 1` cannot show

```diff
-    /\ cstate' = "connecting" /\ req' = lastId /\ wait' = Min(wait + 1, MaxWait)
+    /\ cstate' = "connecting" /\ req' = lastId /\ wait' = Min(wait + 2, MaxWait)
```

and, with the same result, `wait' = MaxWait`.

Both passed P2 with exactly the committed model's state count (977,210 states). For `wait` in `0..1` they are equal to the model, so `WaitRule` cannot tell them apart. The `+ 2` form is a client that doubles twice per attempt: 100 ms, 400 ms, 1.6 s. That happens when two code paths each double, for example the error branch and the reconnect loop. The other form waits 100 ms and then always 5 s. README says `MaxWait = 1` "is the least that has a cap to reach", but that is too few to show growth below the cap. The exemption for bounds does not apply, because one value of `MaxWait` is checked, not a range.
Needed: `MaxWait = 2` in Protocol (`MaxDrops = 2` already allows two failed attempts in a row, 0 to 1 to 2). Checked: with P2 at `MaxWait = 2`, both forms are refused (`Action property WaitRule is violated`, 80 states).

### R-5 (b): the client reads `gotoes.error` `store_closed` as a plain error (round 1's S-10, in part)

```diff
-    /\ StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE "error")
+    /\ StopAt("error")
```

Passed P2 (977,210 states, the same state count as the committed model). Round 1 asked for two things: `NoStoreClosed` stated over the server, and the client's mapping checked separately "in a configuration where the store may close outside a shutdown". The first is done (row 24: with mistake 3 added, `NoStoreClosed` now catches it). The second is not. The model's server never sends `store_closed`, so `cerr = "store_closed"` cannot be reached in any configuration. I keep round 1's class (b), because the model's server never sends this frame. A real server does send it (section 7: "the store is not started or is closed"), and the mapping could instead be left to the Rust client's per-frame tests. If that is the choice, README should say the model leaves it out.
Needed: either a configuration in which the store may close while a stream is served, outside a shutdown, with `cerr = "store_closed"` checked when that stream's `gotoes.error` is read (for example a ghost `gStoreClosedSeen => cerr = "store_closed"`), or a line in README's "not modelled" text that hands the mapping to the client's unit tests.

## Attempts that were caught

| # | Wrong model (edit) | Config | Caught by |
|---|---|---|---|
| A-1 | Server sends gap markers: in `SendNext`, `IF log[s].st # "pending" /\ log[s].t \in Selected` in place of `IF Sel(s)` | P2 | `YieldsSelected` |
| A-2 | `from_latest_schema_type` looks over every row, not up to the watermark: `LatestOf` over `1..Len(log)` | Latest | `StartIsSelector` |
| A-3 | The watermark stops at a gap marker (`Wm` counts only committed rows as contiguous) | P2 | temporal (`Liveness`) |
| A-4 | Commit-order assumption: `Wm == Cardinality({i : log[i].st # "pending"})` (the count of finished rows) | P2 | `NowStartsAtWatermark` |
| A-5 | `Wm` is the highest finished row (ignores held rows below it) | P2 | `NowStartsAtWatermark` |
| A-6 | `from_now` after the highest sequence taken (`Len(log)`, held rows included) | P2 | `NowStartsAtWatermark` |
| A-7 | The server's stream stops at a gap marker as if it were held (`SendNext` also needs `log[spos + 1].st = "committed"`) | P2 | temporal (`Liveness`) |
| A-8 | Only a start frame with an id resets the wait: `wait' = (IF f.id = None THEN wait ELSE 0)` | P2 | `WaitRule` |
| A-9 | `from_latest_schema_type` with no event of the type starts after the watermark (`THEN Wm` in place of `THEN 0`) | Latest | `StartIsSelector` |
| A-10 | `LatestOf` picks the earliest event of the type (`r >= s`) | Latest | `StartIsSelector` |
| A-11 | `LatestOf` ignores the type | Latest | `StartIsSelector` |
| A-12 | `LatestOf` counts gap markers as events of the type (`st # "pending"`) | Latest | `StartIsSelector` |
| A-13 | A malformed response ends the stream with no error (`cstate' = "ended"`, `cerr' = "none"`) | B2 | `EndedComplete` |
| A-14 | A refusal ends the stream with no error | P2 | `EndedComplete` |

Notes on the new properties:

- **`StartIsSelector`** is independent of `Resolve` for each selector, and every wrong resolution I tried was caught (S-8, S-9, A-2, A-6, A-9 to A-12). It shares `gStartWm` with the server's `Wm`. A wrong `Wm` would therefore pass it, but `NowStartsAtWatermark` and `Liveness` refuse each wrong watermark I tried (A-3 to A-5), so I found no gap there.
- **`WaitRule`** is not vacuous: it catches S-3 to S-6 and A-8. Its one weakness is the bound, R-4.
- **`WaitingReconnects`** is not vacuous: it catches S-7.
- **`StoppedAtError`** is not vacuous, but it depends on the client's own `cerr`: R-1 and R-2.
- **`NowStartsAtWatermark`** catches watermark mistakes that `StartIsSelector` cannot see, because both sides share `Wm` (A-4 to A-6).
- **The store.** A server that reads committed rows above a held one is mistake 11. I found no hole in held rows, rollbacks or the commit order, other than R-3, which comes from the shared `Sel`.

## Equivalent to the model

- In `SendNext`, reading the next row when it is no longer held (`log[spos + 1].st # "pending"`) in place of `spos < Wm`. Whenever `spos <= Wm` the two are the same. When `spos > Wm` (a `since` or `time` start above a held row), the variant is correct behaviour for that stream, and the model's `Expected` (bounded by `Wm`) would refuse it. That makes the model stricter than the protocol here, not looser. Not run.

## Class (c) variants

None.

## Full-bound confirmation

- R-1, R-3 and R-4 (the `+ 2` form) together, against the full `models/Protocol.cfg`: passed (9,578,608 distinct states, with `Liveness`, `WaitingReconnects`, `FinalIsFinal` and `WaitRule` checked, 21 min 34 s). Each of the three passed P2 on its own as well, so the combined run does not hide one edit behind another.
- R-2 against the full `models/BrokenServer.cfg`: passed (23,047,602 distinct states).
- R-3 against `models/Latest.cfg`: passed (313,732 distinct states).
- R-5 was run only on P2. It has the committed model's state count there, because the frame it changes is never sent.

## Entries for TIDY.md

- `reviews/S2/adversary.md` R-1, class (a): a client that retries a non-5xx refusal and records no error passes, because `StoppedAtError` reads the client's `cerr`. Refused by a ghost `gRefused` set in `Refuse` and the invariant `gRefused => cstate = "stopped"` in `models/Protocol.cfg`.
- `reviews/S2/adversary.md` R-2, class (a): a client that reconnects after a malformed response and records no error passes. Refused by a ghost `gMalformed` set where `OnStart` or `OnEvent` takes the malformed branch, and the invariant `gMalformed => cstate = "stopped"` in `models/BrokenServer.cfg`.
- `reviews/S2/adversary.md` R-3, class (a): a server that delivers gap markers passes when `Sel` counts any row that is not held, because `Sel` defines both what the server sends and what `YieldsSelected`, `EndedComplete` and `Liveness` expect. Refused by `YieldsCommitted` (every yielded sequence is committed and of a selected type, written without `Sel`) in `models/Protocol.cfg` and `models/Latest.cfg`.
- `reviews/S2/adversary.md` R-4, class (a): a wait that grows by two steps per attempt, or jumps to the longest, passes, because `MaxWait = 1` cannot show growth below the cap. Refused by `WaitRule` with `MaxWait = 2` in `models/Protocol.cfg`.
- `reviews/S2/adversary.md` R-5, class (b): a client that maps `gotoes.error` `store_closed` to a plain error passes, because no configuration lets the server send `store_closed`. Refused by a configuration in which the store may close under a served stream outside a shutdown, checking `cerr = "store_closed"` once that frame is read. Otherwise README should hand the mapping to the Rust client's tests.
