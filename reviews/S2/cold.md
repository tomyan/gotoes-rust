Commit: 3044c057e11239ac3e6921e1ea0f8bcc93a2787c
Verdict: fail

Cold review of slice S2, round 2 (confirm pass). Base b68b223. Fixes read as `git diff 45d43be 3044c05`. Sources: PROTOCOL.md at gotoes-meta a61a75a (sections 6, 7, 9) and event-storage.md at gotoes d9c89c7. TLC is the pinned jar, run with `-workers 1` in a scratch worktree. The other reviewers' runs shared the machine, so I did not run `spec/check` as a whole.

## Earlier findings

1. **Decision 86's invariant was assumed, not modelled: fixed.** `log` now holds each sequence as `"pending"` until `StoreCommit` or `StoreRollBack` ends the hold, in any order (`spec/LiveStream.tla:178-199`). A rolled-back sequence becomes `"gap"`. `Wm` is the contiguous watermark (`:123-125`). `SendNext` reads only up to it (`:264`), `from_now` starts after it (`:147`) and `from_latest_schema_type` looks at or below it (`:129-131`). The invariant is checked, not assumed. I ran four edits to confirm it:
   - Mistake 11 (`spos < Len(log)`): `YieldsSelected` breaks when the stream yields 2 while 1 is held.
   - Gap markers delivered (`SendNext` sends any non-pending selected row): `YieldsSelected`, 8 states.
   - `from_now` after the highest non-pending sequence, with `StartIsSelector` removed from the configuration: `NowStartsAtWatermark`, 7 states.
   - Mistake 12, with `StartIsSelector` removed: `NowStartsAtWatermark`, 7 states, so the row's "refuses it too" holds.

   `Wm` cannot fall, and once a sequence is at or below it, its status is fixed. So checking `YieldsSelected` as a prefix against the current `Expected` is sound. `TIDY.md` item 6 now records the history. One abstraction remains: the model's reader judges contiguity from sequence 1, where the rule says "from the reader's position". This is the shared reader's global watermark, and it only makes the server wait longer. It cannot hide a safety violation.
2. **README miscounted the selectors: fixed** (`spec/README.md:42`).
3. **Cut in the event-frame quote not marked: fixed** (`spec/README.md:94`, `[...]`).
4. **spec/check timeout gave no reason: fixed.** `spec/check:19-23` now derives 1200 s as about 3.5 times the longest run (332 s), with a stated purpose.
5. **TIDY item 4: fixed.** `TIDY.md` item 4 now names the `spec/tests/` layout and says why it was not used.

## What I checked and found to hold

- `Protocol`: no error, 7,915,195 distinct states. It took 16 min 31 s on 1 worker on the shared machine; 332 s on 4 workers is plausible.
- `BrokenServer`: no error, 16,581,799 distinct states (3 min 24 s on 1 worker).
- `Latest`: no error, 279,118 distinct states (30 s).
- `LatestStart.fails`: `Invariant YieldsSelected is violated` in 15 states. The trace is README's finding-1 table state for state: actions, store, start frames (after 0, then after 1) and the yield of 2.
- `TIDY.md` item 1, with `GiveUpQuiet` disabled: the same gap through `Drop`, in 16 states.
- The 475 s total is the sum of the four per-model times. The figures are plausible; I did not re-time them.
- All 24 rows of "Mistakes the model catches": I made each edit in a copy and ran TLC. Each reports the property its row names:
  - `YieldsSelected`: rows 1, 5, 6, 10 and 11;
  - `NoBadAccepted`: row 2;
  - `NoStoreClosed`: rows 3 and 24;
  - `StartIsSelector`: rows 4, 12, 20, 21, 22 and 23;
  - `WaitRule`: rows 7 and 15 to 18;
  - `EndEnds`: row 8;
  - "Temporal properties were violated" with no safety property broken: rows 9 and 19, which also confirms README's remark that TLC does not name the property;
  - `StoppedAtError`: rows 13 and 14.

  For safety rows I dropped `Liveness` and `WaitingReconnects` from the configuration to save time. Rows 9 and 19 kept them. The traces for rows 1, 4 and 10 are the ones described.
- None of the new properties is vacuous: each is broken by at least one row above. Fairness is weak fairness on `StoreCommit` but not on `StoreRollBack`, and nothing else is forced. Every property except `Liveness` and `WaitingReconnects` is a safety property, so fairness cannot hide a violation of them. `MaxDrops = 0` in `Latest.cfg` does what README says: with no interruption, a shutdown never leads to a second `StartStream`, so the start is resolved once.
- `StartIsSelector` matches event-storage.md "Start positions": `FromNow` after the bound; `FromLatestSchemaType` at the latest event of the type at or below the bound, or from the beginning when there is none; no selector and `FromTime` start before sequence 1, and the model shifts `FromTime` to `FromSeq - 1`, as README's table says. The new quotes at `spec/README.md:58-66` match d9c89c7, with each cut marked.

## Findings

1. **`TIDY.md` item 6 (`TIDY.md:1595`) cites the wrong gotoes-meta commit for decision 90.** It names gotoes-meta `39bcada` as the text of what decisions 87, 88 and 90 add, including "the start window that a `latest_n` start frame carries". `PLAN.md` decision 90 (`PLAN.md:285`, decided 2026-12-18) says that text is "`PROTOCOL.md` section 12, Q2 (gotoes-meta `10cf4de`)". `39bcada` is decision 88's text, written on 2026-12-17 (`PLAN.md:283`). The start window cannot be at `39bcada` unless the plan is wrong. I could not read either commit: the local gotoes-meta checkout has only `a61a75a`. Cite `39bcada` for `limit` and `10cf4de` for the start window.
2. **README row 11 describes a trace that TLC does not report.** `spec/README.md:198` says: "`Invariant YieldsSelected is violated`: the held sequence commits after the stream passed it and is never yielded". TLC's trace is 9 states (1 worker). It ends with sequence 1 still `"pending"` and the client having yielded `<<2>>`. The invariant breaks at the moment 2 is delivered above the watermark, before 1 commits. No trace of that length can show 1 committing or rolling back: either would raise `Wm` to 2, and the state would no longer violate the invariant. The text should say that the client yields 2 while 1 is still held.
3. **A file path that does not hold the method (present at 45d43be too; I missed it in round 1).** `spec/README.md:136` cites `crates/gotoes-client/src/stream/live.rs`, `Live::event`. `TIDY.md` item 2 cites `stream/live.rs`, `Live::event`. The method is defined in `crates/gotoes-client/src/stream/live/event.rs:14`, and `live.rs` holds only the type. Name `stream/live/event.rs`.

All three findings concern whether a statement is true. None changes the model's behaviour. Under the rule that a pass needs no such finding, the verdict is fail. I found no modelled rule that contradicts the quoted text, no vacuous property, and no fairness or bound that hides a violation, apart from the bounds README already states.
