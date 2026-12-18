Commit: c3c96012cad9d8017b7546bebcd4a062dcee381c
Verdict: fail

Cold review of slice S2, round 3 (confirm pass). Base b68b223. Changes since round 2 read as `git diff 3044c05 c3c9601 -- spec TIDY.md`. Sources: PROTOCOL.md at gotoes-meta a61a75a (sections 6, 7, 9, 10) and event-storage.md at gotoes d9c89c7. TLC is the pinned jar (v1.7.4), run with `-workers 1 -deadlock` in a scratch worktree, one model at a time. I did not run `spec/check` as a whole.

## Earlier findings (round 2, at 3044c05)

1. **TIDY item 6 cited the wrong gotoes-meta commit for decision 90: fixed.** `TIDY.md` item 6 now names `39bcada` for decision 88 and `10cf4de` for decision 90, as `PLAN.md` decisions 88 and 90 do.
2. **README row 11 described a trace TLC does not report: fixed.** `spec/README.md:203` now says the client yields 2 while 1 is still held. I re-ran the edit: `Invariant YieldsSelected is violated`.
3. **`stream/live.rs` named where the method is in `stream/live/event.rs`: fixed** in `spec/README.md:136` and `TIDY.md` item 2. `Live::event` is defined in `crates/gotoes-client/src/stream/live/event.rs`.

## What I checked and found to hold

- **Results and state counts.** `Protocol`: no error, 9,931,871 distinct states (19 min 13 s on 1 worker on the shared machine). `BrokenServer`: no error, 17,078,291 (3 min 58 s). `Latest`: no error, 303,770 (26 s). `LatestStart.fails`: `Invariant YieldsSelected is violated` in 15 states, with the action sequence of README's finding-1 table. The README and TIDY figures match. The 600 s total is 444 + 140 + 12 + 4. I did not re-time the 4-worker runs, but their ratios are plausible. `spec/check:19-20` calls 1200 s "about two and a half times" 444 s. It is 2.7 times, which is close enough.
- **All 29 rows of "Mistakes the model catches".** I made each edit in a copy and ran TLC against the row's model with the committed configuration. Each reports the property its row names:
  - `YieldsSelected`: rows 1, 5, 6, 10 and 11;
  - `NoBadAccepted`: row 2;
  - `NoStoreClosed`: rows 3 and 24;
  - `StartIsSelector`: rows 4, 12, 20 to 23;
  - `EndEnds`: row 8;
  - `ErrorStops`: rows 13, 14, 25 and 26;
  - `YieldsCommitted`: row 27;
  - `WaitRule`: rows 7, 15 to 18, 28 and 29;
  - "Temporal properties were violated": rows 9 and 19.

  The secondary claims hold too. With `ErrorStops` removed, row 13 gives `StoppedAtError`. With `StartIsSelector` removed, row 12 gives `NowStartsAtWatermark`. The new invariants come before the old ones in configuration order only where they should: no earlier row now reports a different property.
- **The adversary's survivors.**
  - R-2, exactly as the adversary wrote it (in `StopAt`, `"waiting"` and `cerr' = "none"` for `"malformed"`): `ErrorStops` refuses it in `BrokenServer`. So does the same edit on `OnEvent`'s malformed branch.
  - R-1 is row 25, R-3 is row 27, and R-4 is rows 28 and 29. All are refused, as listed above.
- **`Malformed` against `OnStart`, `OnEvent` and section 7.** `Malformed` (`spec/LiveStream.tla:432-434`) tests the same conditions as the guards of `OnStart` (`:397`) and `OnEvent` (`:408`), and it is evaluated in `Receive` on the state before the frame (`:445`). Because it does not depend on the client's branch, a client that takes the malformed branch wrongly still has `gMustStop` set. The start-frame rule reads `lastId` where section 7 says "the `Last-Event-ID` it sent". The two are equal: the start frame is the first frame of a connection, and `req' = lastId` at `Reconnect`. `gMustStop` is assigned once per step. `OnHeartbeat` and `OnEnd` no longer list it as unchanged, so there is no conflicting assignment.
- **Vacuity, fairness and bounds.** `ErrorStops` and `YieldsCommitted` are each broken by the rows above, so neither is vacuous. Fairness is unchanged and cannot hide a safety violation. With `MaxWait = 2` and `MaxDrops = 2` in `Protocol`, `wait` can reach 0, 1 and 2 without a start frame between. So README's claim at `spec/README.md:128` holds: this is the least value that tells doubling from a jump to the longest wait or from two doublings at once.
- **"What the model does not check"** (`spec/README.md:176-178`) is true. `CloseStore` needs `~Serving`. After it, `phase = "stopped"`, so neither `Accept` nor `AcceptWhileDraining` is enabled, and `SendStoreClosed` is never enabled. The Rust client's tests do check a live stream's `gotoes.error` `store_closed` (`crates/gotoes-client/tests/client/live_empty_start.rs:150-158`), and they check section 10's kinds in `tests/client/errors.rs`. TIDY item 7 says the same and is true.

## Findings

1. **`TIDY.md:1588` still says "24 mistakes are each caught (`spec/README.md`)".** README now lists 29 and says so (`spec/README.md:5`). TIDY item 7 refers to mistakes 25 to 29, so the section contradicts itself. This was not changed in c3c9601.
2. **`Malformed` and `ErrorStops` are described as judging what "section 7 calls malformed", but they also judge a rule section 7 does not state.**
   - The comment at `spec/LiveStream.tla:427-431` reads "Whether section 7 calls frame f malformed, read now: ... or an event frame whose id is not above the last id received". The ghost's comment at `:92-93` and README's `ErrorStops` row at `spec/README.md:162` ("a frame section 7 calls malformed (judged by `Malformed` ...)") say the same.
   - Section 7's list of malformed responses (`PROTOCOL.md:250`, gotoes-meta a61a75a) has only three entries: an event frame before the start frame, a second start frame, and a start frame whose id is not the last id. It does not include an event frame whose id is not above the last id.
   - The model's own records say so: README finding 2 (`spec/README.md:243`, "Section 7 does not list an event frame whose id is not above the last id as a malformed response") and `TIDY.md` item 2.
   - The behaviour is the slice's declared choice (the Rust client's rule, raised to the founder). The fault is that these three statements attribute it to section 7. They should say "a frame section 7 calls malformed, or an event frame whose id is not above the last id received (Findings, 2)".

Not a finding, a remark: `spec/README.md:190` says rows 25 to 29 are "those the second review ... found passing". Row 26's edit (`OnStart`'s branch) is not R-2's edit (in `StopAt`). It is the same mistake in another place, and I confirmed that R-2's own edit is refused by `ErrorStops`.

Neither finding changes the model's behaviour. Both concern whether a statement is true, and under the rule that a pass needs no such finding, the verdict is fail. I found no modelled rule that contradicts the quoted text, no vacuous property, and no fairness or bound that hides a violation beyond those README states.
