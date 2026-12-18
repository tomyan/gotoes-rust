Commit: 45d43be0d1c3eb7322fd74421e43f305e90fb756
Verdict: fail

# Slice S2: test-adversary review, round 1

Reviewed `git diff 68e104f 45d43be` (spec/LiveStream.tla, spec/models/*.cfg, spec/check). Each attempt below was one edit (or the edits shown) to a copy of `spec/LiveStream.tla` in a scratch worktree, followed by `spec/check` with TLC v1.7.4 (the pinned jar). "Caught" names the model and the property TLC reported first. The baseline passed: Protocol 464,235 states, BrokenServer 997,300, LatestStart.fails failing as expected.

Eleven wrong models of class (a) and one of class (b) passed `spec/check`. They fall into five gaps:

1. No property says the client stops after a refusal or a malformed response.
2. No property checks how the wait grows, or that only a start frame resets it.
3. The start-selector semantics (`Resolve`) are checked against the start the server itself reports.
4. `"latest"` is in no passing configuration.
5. `MaxDrops = 2` hides a client that gives up after `MaxWait + 1` failures.

## Survivors

### S-1 (a): the client reconnects after a refusal

```diff
 Refuse ==
     /\ cstate = "connecting" /\ phase = "running"
-    /\ cstate' = "stopped" /\ cerr' = "refused" /\ gDisrupted' = TRUE
+    /\ cstate' = "waiting" /\ cerr' = "refused" /\ gDisrupted' = TRUE
```

Passed (Protocol 845,168 states, BrokenServer 2,143,324). Section 7 says the client "gives up, and returns the error from the response" after a non-5xx error response. `FinalIsFinal` applies only once `cstate` is `"stopped"`, and `Refuse` sets `gDisrupted`, which turns off `Liveness`. This client would keep retrying a revoked grant for ever.
Needed: an invariant in Protocol, `RefusalStops == cerr = "refused" => cstate = "stopped"`. A ghost `gRefused` set by `Refuse` (`gRefused => cstate = "stopped"`, like `ErrorStops`) is better, because it does not depend on the client setting `cerr`.

### S-2 (a): the client reconnects after a malformed response

```diff
 StopAt(e) ==
-    /\ cstate' = "stopped" /\ cerr' = e
+    /\ cstate' = (IF e = "malformed" THEN "waiting" ELSE "stopped") /\ cerr' = e
```

Passed (BrokenServer 1,664,891 states). Section 7 says the client "does not reconnect after" a malformed response. Because `MaxFaults = 1`, the reconnect reaches a server that keeps the rules, and every property still holds. (Ignoring the malformed frame and reading on, attempt C-1 below, is caught.)
Needed: in BrokenServer, a ghost `gMalformed` set when `OnStart` or `OnEvent` takes the malformed branch, with the invariant `gMalformed => cstate = "stopped"`. A weaker alternative is `cerr # "none" => cstate = "stopped"`, which together with S-1 catches both survivors as written.

### S-3 (a): the wait never grows

```diff
-    /\ cstate' = "connecting" /\ req' = lastId /\ wait' = Min(wait + 1, MaxWait)
+    /\ cstate' = "connecting" /\ req' = lastId /\ wait' = wait
```

Passed. The client retries every 100 ms for ever.

### S-4 (a): the wait cap is one step too low

```diff
-    ... wait' = Min(wait + 1, MaxWait)
+    ... wait' = Min(wait + 1, MaxWait - 1)
```

Passed. The longest wait is 2.5 s, not 5 s. (The cap one step too high, `MaxWait + 1`, is caught by `TypeOK`.)

### S-5 (a): the 200 response resets the wait, not the start frame

```diff
 Accept ==
     /\ cstate = "connecting" /\ phase = "running"
-    /\ cstate' = "open" /\ cstarted' = FALSE
+    /\ cstate' = "open" /\ cstarted' = FALSE /\ wait' = 0
     ...
-    /\ UNCHANGED <<storeVars, cfgVars, req, lastId, wait, yielded, cerr, ghostVars>>
+    /\ UNCHANGED <<storeVars, cfgVars, req, lastId, yielded, cerr, ghostVars>>
```

Passed. Resetting back-off on a successful response is the common pattern, so this is a mistake an author is likely to make. Here it means a draining server, which answers 200 and closes, is retried at 100 ms. `StartResetsWait` only checks that a start does reset the wait. It does not check that nothing else resets it.

### S-6 (a): a heartbeat resets the wait

```diff
-OnHeartbeat == UNCHANGED <<cliVars, gAfter, gBad, gEndSeen, gErrSeen>>
+OnHeartbeat == wait' = 0 /\ UNCHANGED <<cstate, req, lastId, cstarted, yielded, cerr,
+                                        gAfter, gBad, gEndSeen, gErrSeen>>
```

Passed (the "reset on any frame" variant of S-5).

**The property S-3 to S-6 need.** README says that the model checks only the reset of the wait, so these four survive by design. They still break the rule "starting at 100 ms and doubling to at most 5 s". One action property in Protocol and BrokenServer refuses all four:

```tla
WaitRule ==
    [][ IF cstate = "waiting" /\ cstate' = "connecting"
        THEN wait' = Min(wait + 1, MaxWait)
        ELSE IF cstate' = "open" /\ ~cstarted /\ cstarted'
             THEN wait' = 0
             ELSE wait' = wait ]_vars
```

### S-7 (a), hidden by the bounds: the client gives up once the wait reaches the cap

```diff
 Reconnect ==
-    /\ cstate = "waiting"
+    /\ cstate = "waiting" /\ wait < MaxWait
```

Passed with `MaxDrops = 2`. Two interruptions take `wait` from 0 to 2 (= `MaxWait`), and the start frame then resets it, so a third consecutive failure never happens. With Protocol at `MaxDrops = 3` and nothing else changed, TLC reports `Temporal properties were violated` (`Liveness`). This is the retry-count cap that clients often carry by mistake. The model uses a single value of `MaxDrops`, not a range, so the exemption for bounds does not apply.
Needed: Protocol with `MaxDrops >= MaxWait + 1` (3 here). Alternatively, a liveness property that a waiting client eventually reconnects (`[](cstate = "waiting" => <>(cstate = "connecting"))`, which the fairness on `Reconnect` should give).

### S-8 (a): a start selector resolved wrongly by the server

```diff
-           [] mode = "time"   -> [after |-> FromSeq - 1, id |-> None]
+           [] mode = "time"   -> [after |-> FromSeq, id |-> None]
```

Passed: `from_time` skips the event at its own time.

```diff
-           [] mode = "now"    -> [after |-> Len(log), id |-> Len(log)]
+           [] mode = "now"    -> [after |-> 0, id |-> 0]
```

Passed: `from_now` replays the whole store.

```diff
-           [] mode = "since"  -> [after |-> SinceSeq, id |-> SinceSeq]
+           [] mode = "since"  -> [after |-> SinceSeq + 1, id |-> SinceSeq + 1]
```

Passed as well.

`YieldsSelected`, `EndedComplete` and `Liveness` measure what the client yields against `gAfter`. `gAfter` is the ghost `after` field of the first start frame, which the server fills in from `Resolve`. The same operator therefore defines both what the server does and what the properties expect, so any wrong resolution that stays stable on resume passes. (Resolutions that differ between first connection and resume, such as `s03` and `s08` below, are caught.)
Needed: an invariant that states each selector's start without using `Resolve`. For example, a ghost `gSelAfter` set at the first `StartStream` of a request with no Last-Event-ID to `0`, `SinceSeq`, `Len(log)`, `FromSeq - 1` or `LatestOf(LatestType) - 1` (clamped at 0) according to `mode`, and `StartIsSelector == gAfter # None => gAfter = gSelAfter`.

### S-9 (a): `from_latest_schema_type` starts after the latest event instead of at it

```diff
-                [after |-> IF LatestOf(LatestType) = 0 THEN 0
-                           ELSE LatestOf(LatestType) - 1,
+                [after |-> LatestOf(LatestType),
```

Passed. `"latest"` appears only in `LatestStart.fails.cfg`, which passes whenever `YieldsSelected` is violated somehow, and the mutant still violates it. No passing configuration exercises `"latest"`.
Needed: a passing configuration with `Modes = {"latest"}` and `MaxDrops = 0` (no reconnect before the first event, so finding 1 cannot occur) that checks `YieldsSelected`, `EndedComplete`, `Liveness` and `StartIsSelector` from S-8. S-8's ghost alone would not catch this in that configuration, because `gAfter` comes from the same `Resolve`.

### S-10 (b): the client reports `store_closed` as a plain error

```diff
-    /\ StopAt(IF f.kind = "store_closed" THEN "store_closed" ELSE "error")
+    /\ StopAt("error")
```

Passed. On its own it changes results only when a server ends a stream with `store_closed`, which the model's server never does once the shutdown order holds. The problem is that `NoStoreClosed` reads the client's `cerr`. With this edit in place, mistake 3 of README (closing the store before the streams) also passes, because the shutdown order is checked only through the client's mapping.
Needed: `NoStoreClosed` stated over the server, with a ghost set in `SendStoreClosed`. The client's mapping would then be checked separately, in a configuration where the store may close outside a shutdown.

## Attempts that were caught

| # | Wrong model (edit) | Caught by |
|---|---|---|
| C-1 | `StopAt`: a malformed frame is ignored and reading goes on (`cstate' = (IF e = "malformed" THEN cstate ELSE "stopped")`, `cerr` likewise) | BrokenServer, `EndedComplete` |
| C-2 | Wait cap one step too high, `Min(wait + 1, MaxWait + 1)` | Protocol and BrokenServer, `TypeOK` |
| C-3 | A heartbeat clears the last id (`OnHeartbeat == lastId' = None /\ ...`) | Protocol `EndedComplete`; BrokenServer `YieldsSelected` |
| C-4 | Treats 0 as no last id when checking the start id: `lastId > 0 /\ f.id # lastId` | BrokenServer, `NoBadAccepted` |
| C-5 | Does not send `Last-Event-ID: 0`: `req' = (IF lastId = 0 THEN None ELSE lastId)` | Protocol, `Liveness` |
| C-6 | Accepts a start id above the last id: `f.id < lastId` in place of `f.id # lastId` | BrokenServer, `NoBadAccepted` |
| C-7 | `OnClosed` discards unread frames (no `net = <<>>` guard, `net' = <<>>`) | Protocol, `Liveness` |
| C-8 | Reconnect resends the first request's Last-Event-ID: `req' = (IF req = None THEN lastId ELSE req)` | Protocol, `Liveness` |
| C-9 | An event frame updates `lastId` only when it was None | Protocol and BrokenServer, `YieldsSelected` |
| C-10 | No `cstarted' = FALSE` in `Accept`, `AcceptWhileDraining`, `OnClosed` or `GiveUpQuiet` (all four) | Protocol `Liveness`; BrokenServer `NoBadAccepted` |
| C-11 | Server sends `gotoes.stream_end` once caught up with the store (`spos >= Limit`) rather than at `to_sequence` | Protocol and BrokenServer, `EndedComplete` |
| C-12 | Resumed stream ignores `to_sequence` (`slei # None` bypasses the limit in `SendNext`; `SendEnd` only when `slei = None`) | Protocol and BrokenServer, `YieldsSelected` |
| C-13 (s03) | Resume restarts from sequence 0 with id `lei`: `[after \|-> 0, id \|-> lei]` | Protocol, `Liveness` (the client stops on the repeated event) |
| C-14 | Unselected events sent (`SendNext` appends every event) | BrokenServer, `YieldsSelected` |
| C-15 | Shutdown sends `gotoes.stream_end` instead of closing silently | Protocol and BrokenServer, `EndedComplete` |
| C-16 | `Drop` may also lose a frame from the middle of `net` | Protocol `YieldsSelected`; BrokenServer `NoBadAccepted` |
| C-17 | `to_sequence` off by one (`spos < toSeq - 1` in `SendNext`, `spos >= toSeq - 1` in `SendEnd`) | Protocol and BrokenServer, `EndedComplete` |
| C-18 (s08) | `from_now` re-applied on resume (`IF lei # None /\ mode # "now"`) | Protocol, `Liveness` |

## Attempts equivalent to the model (not survivors)

- Removing `cstarted' = FALSE` from only one of `Accept`, `OnClosed` or `GiveUpQuiet`. `Accept` resets it on every new connection, so the reset in each of the other actions is redundant. Removing it everywhere is caught (C-10).
- Checking the start id against `req` (the Last-Event-ID sent) rather than `lastId`. When the start frame arrives they are always equal: `Reconnect` sets `req' = lastId`, and `lastId` changes only through `OnStart` or `OnEvent`, both of which need a start frame first (the `cstarted` check comes first).
- An empty id leaving a known last id unchanged (`lastId' = IF f.id = None THEN lastId ELSE f.id`). An empty id is sent only to a request with no Last-Event-ID, where `lastId` is `None`. A broken server's empty id on a resumed stream already fails `f.id # lastId`.
- `AcceptWhileDraining` opening a normal stream (`sphase' = "resolving"`, not closed). `EndStream` then closes it, which section 7 allows.

## Bounds

- `MaxDrops = 2` hides S-7. Protocol at `MaxDrops = 3` catches it, with about 79k states explored before the violation.
- `MaxFaults = 1` with a reconnect after the fault is why S-2 passes: one broken frame, then a correct server. S-2 needs the property, not a larger bound.
- "latest" in no passing configuration hides S-9 (a coverage gap rather than a bound).
- Not tried: `MaxEvents` above 3, two heartbeats per connection, two selected types. None of the survivors depends on them.

## Class (c) variants

None. Every survivor above is a mistake an author could make without meaning to.
