Commit: c3c96012cad9d8017b7546bebcd4a062dcee381c
Verdict: capped

# Slice S2: test-adversary review, round 2 confirm pass

Reviewed `spec/` at c3c9601 (base b68b223), the final commit after round 2 (3044c05, verdict `capped`, survivors R-1 to R-5). The changes since round 2 (`git diff 3044c05 c3c9601 -- spec TIDY.md`): `ErrorStops` reads a ghost `gMustStop`, set in `Receive` from a separate operator `Malformed`, on `gotoes.error`, and in `Refuse`; a new invariant `YieldsCommitted`, which reads the store apart from `Sel`; `MaxWait = 2`. This is round 2's confirm pass, so round 2's verdict rules apply.

Each attempt is one edit, or the edits shown, to a copy of `spec/LiveStream.tla` in a scratch worktree, checked with TLC v1.7.4 (the pinned jar), `-workers 1 -deadlock`. To screen attempts I used copies of `Protocol.cfg` and `BrokenServer.cfg` with only `MaxEvents = 2` changed ("P2" and "B2"). P2 passes on the model as committed (1,233,830 distinct states). The one new survivor was confirmed at the committed bounds against the full `models/BrokenServer.cfg`.

## Round-2 survivors on the new model

| Round 2 | Edit | Config | Result |
|---|---|---|---|
| R-1 (a) | `Refuse`: `cstate' = "waiting" /\ cerr' = "none"` | P2 | caught: `Invariant ErrorStops is violated` (13 states) |
| R-2 (a) | `StopAt`: `"waiting"` and `cerr' = "none"` when `e = "malformed"` | B2 | caught: `Invariant ErrorStops is violated` (3,597 states) |
| R-3 (a) | `Sel(s) == log[s].st # "pending" /\ log[s].t \in Selected` | P2 | caught: `Invariant YieldsCommitted is violated` (23,760 states) |
| R-4 (a) | `Reconnect`: `wait' = Min(wait + 2, MaxWait)` | P2 | caught: `Action property WaitRule is violated` (80 states) |
| R-4 (a), second form | `Reconnect`: `wait' = MaxWait` | P2 | caught: `Action property WaitRule is violated` (80 states) |
| R-5 (b) | `OnError`: `StopAt("error")` | P2 | **still passes** (1,233,830 states, the committed model's count: the frame is never sent) |

R-1 to R-4 are refused. R-5 is unchanged. README "What the model does not check" now records it and hands the mapping to the Rust client's tests. Under the rule, a class (b) survivor still keeps the verdict at `capped`.

## New attempts aimed at the changes

### N-3 (a), survivor: the client reports a malformed response as a plain error

```diff
 OnStart(f) ==
     IF cstarted \/ (lastId # None /\ f.id # lastId)
-    THEN StopAt("malformed")
+    THEN StopAt("error")
 ...
 OnEvent(f) ==
     IF ~cstarted \/ (lastId # None /\ f.id <= lastId)
-    THEN StopAt("malformed")
+    THEN StopAt("error")
```

Passed B2 (1,894,452 states) and the full `models/BrokenServer.cfg` (16,972,235 distinct states, 3 min 48 s). The client stops, so `ErrorStops`, `StoppedAtError` and `NoBadAccepted` hold. `ErrorStops` is written to accept "whatever error it recorded" (README), and no property reads `cerr = "malformed"`. This is the same gap as R-5, but here the frame is reachable: `BrokenServer` sends every malformed frame that `Malformed` judges. A client that returns its generic error variant for a protocol violation is an easy mistake to make, and an application that tells a broken or version-skewed server apart from a server-side `gotoes.error` gets the wrong answer. Class (a).
Needed: in `BrokenServer`, `gMalformedSeen => cerr = "malformed"`, with the ghost set in `Receive` from `Malformed(f)` (not in `StopAt`, the same reason as `gMustStop`). Or, as for R-5, a line in README "What the model does not check" that hands the error kind of a malformed response to the Rust client's tests.

### Caught

| # | Wrong model (edit) | Aimed at | Config | Caught by |
|---|---|---|---|---|
| N-1 | Wait wraps at the cap (overflow): `wait' = IF wait = MaxWait THEN 0 ELSE wait + 1` | `WaitRule` at `MaxWait = 2` | P2 | `Action property WaitRule` (55,785 states). A third failure in a row is reachable |
| N-2 | Cap one too high: `wait' = Min(wait + 1, MaxWait + 1)` | `WaitRule` at `MaxWait = 2` | P2 | `Invariant TypeOK` (55,785 states) |
| N-5 | A heartbeat counts as the stream's start: in `OnHeartbeat`, `IF ~cstarted THEN cstarted' = TRUE /\ wait' = 0 ...` (this dodges `WaitRule`'s reset clause) | a frame `Malformed` does not judge | P2 | temporal (`Liveness`): the real start frame is then judged a second start, and the client stops with no disruption |
| N-6 | The client skips a repeated event and carries on: `f.id < lastId` is malformed, `f.id = lastId` is read and dropped | `Malformed` independent of `OnEvent` | B2 | `Invariant ErrorStops` (124,842 states) |
| N-9 | The store commits a row it rolled back: `StoreCommit` on `st # "committed"` | `YieldsCommitted`, store side | P2 | `Invariant YieldsSelected` |
| N-10 | The store rolls back a committed row: `StoreRollBack` on `st # "gap"` | `YieldsCommitted`, store side | P2 | `Invariant YieldsSelected` (TLC reports the first broken invariant. The prefix can only break when a yielded row became a gap, which `YieldsCommitted` also refuses. Not run on its own) |

### Equivalent to the model

- N-4: `OnClosed` leaves `cstarted` as it is (`cstarted' = FALSE` removed). P2 passed (1,369,442 states). `Accept` and `AcceptWhileDraining` both set `cstarted' = FALSE` before the client next reads a frame, and nothing reads `cstarted` while the client is waiting or connecting. The edit cannot change behaviour, so it is not a survivor.

### Notes on the changes

- **`gMustStop` and `Malformed`.** `Malformed` reads the client's `cstarted` and `lastId`. A client that gets those wrong would make both sides agree. Each such mistake I could think of (a stale `lastId`, a `cstarted` set early as in N-5) breaks `YieldsSelected` or `Liveness` instead. Removing `gMustStop' = TRUE` from `Refuse` along with the client edit would dodge `ErrorStops`, but that edits the ghost, so it is class (c).
- **`YieldsCommitted`.** It shares only the constant `Selected` with `Sel`. I found no wrong server or store that gets past it and `YieldsSelected` together.
- **`MaxWait = 2`.** Three levels let `WaitRule` refuse a wait that grows too fast (R-4), wraps (N-1) or passes the cap (N-2).

## Class (c) variants

- Removing `gMustStop' = TRUE` from `Refuse` together with R-1's edit (not run). It changes the ghost, not the client. A test would need the refusal to be recorded outside the action in which the client reacts. The model joins the two in one action.

## Entries for TIDY.md

- `reviews/S2/adversary.md` R-5, class (b): a client that maps `gotoes.error` `store_closed` to a plain error passes, because no configuration lets the server send `store_closed`. README "What the model does not check" already hands the mapping to the Rust client's tests (TIDY item 7). Refused by a configuration in which the store may close under a served stream outside a shutdown, checking `cerr = "store_closed"` once that frame is read.
- `reviews/S2/adversary.md` N-3, class (a): a client that stops at a malformed response but records `"error"` in place of `"malformed"` passes `models/BrokenServer.cfg`, because `ErrorStops` accepts any recorded error and no property reads `cerr = "malformed"`. Refused by a ghost `gMalformedSeen`, set in `Receive` from `Malformed(f)`, and the invariant `gMalformedSeen => cerr = "malformed"` in `models/BrokenServer.cfg`. Otherwise README "What the model does not check" should hand the error kind of a malformed response to the Rust client's tests.
