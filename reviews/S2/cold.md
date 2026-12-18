Commit: 9976f045607acdbcae0eee43474b2251c2f0a843
Verdict: fail

Cold review of slice S2, round 4 (confirm pass). Base b68b223. I read the changes since round 3 with `git diff c3c9601 9976f04 -- spec TIDY.md`. The commit between them, 268bc75, holds only the round-3 reports. TLC is the pinned jar (v1.7.4), run with `-workers 1 -deadlock` in a scratch worktree, one model at a time. I did not run `spec/check` as a whole or `Protocol`.

## Earlier findings (round 3, at c3c9601)

1. **TIDY said "24 mistakes": fixed.** `TIDY.md:1588` now says 30. `spec/README.md:5` says 30, and the table under "Mistakes the model catches" has 30 rows.
2. **Statements said the id rule was section 7's: fixed.**
   - The `Malformed` comment (`spec/LiveStream.tla:429-435`) now says which three rules section 7 lists and that the fourth, an event frame whose id is not above the last id, comes from the Rust client and is not in section 7 ("Findings", 2).
   - The ghost's comment (`:92-95`) now refers to `Malformed`.
   - README's `ErrorStops` row (`spec/README.md:162`) says the same as the `Malformed` comment.
   - No other text in `spec/` or `TIDY.md` says "section 7 calls malformed".

   The round-3 remark on row 26 is addressed: `spec/README.md:190` now says that row 26 makes the edit in `OnStart`, and that R-2's own edit, in `StopAt`, is refused too. I confirmed the second point in round 3.

## What I checked and found to hold

- **Results.**
  - `BrokenServer` at this commit: no error, 17,078,291 distinct states.
  - `Latest`: no error, 303,770 distinct states.

  Both match README. I did not re-run `Protocol`. Its count should not change: in every reachable state `gMustStop` is either `"none"` or equal to `cerr`, so the new string ghost adds no states beyond the old boolean's.
- **Mistake 30.** I applied the row's edit (`StopAt("error")` in both `OnStart` and `OnEvent`) and ran it against `BrokenServer`: `Invariant ErrorStops is violated`. Making the edit in `OnEvent` alone is refused the same way. The row matches the adversary's N-3 (`reviews/S2/adversary.md` at 268bc75).
- **Whether `ErrorStops` is too strong, as TLC evaluates it.** I found no case where a correct client records a different cause from `gMustStop`.
  - `cerr` is set only by `StopAt` and `Refuse`.
  - `Refuse` needs `cstate = "connecting"`. In that state `gMustStop` is `"none"`, because any cause stops the client and nothing leaves `"stopped"`. So `Refuse` sets both to `"refused"`.
  - In `Receive`, `OnError` records `"store_closed"` or `"error"` by the frame's kind, which is what the `gMustStop` `CASE` assigns.
  - `OnStart` and `OnEvent` record `"malformed"` under exactly the conditions `Malformed` tests, read on the same state before the frame.
  - Frames of kind `hb` and `end` are never `Malformed`, so they fall to `OTHER -> "none"`.
  - The first arm (`gMustStop # "none"`) can be reached only from a state that already breaks `ErrorStops`.
- **TIDY item 7** (`TIDY.md:1596`) is true:
  - verdict `capped` at 3044c05 and at c3c9601;
  - N-3 is refused by mistake 30;
  - R-5 is still left, because no configuration sends `store_closed`;
  - the Rust tests it names exist.

## Findings

1. **The `gMustStop` `CASE` relies on TLC's evaluation order. TLA+ does not give it that order.** The code is at `spec/LiveStream.tla:450-454`:

       CASE gMustStop # "none"                       -> gMustStop
         [] f.k = "error" /\ f.kind = "store_closed" -> "store_closed"
         [] f.k = "error"                            -> "error"
         [] Malformed(f)                             -> "malformed"
         [] OTHER                                    -> "none"

   - The second and third guards are both true for a `store_closed` error frame.
   - In TLA+, a `CASE` with more than one true guard is defined with `CHOOSE` among the true arms (Specifying Systems, section 16.1.4). It is not the first true arm. TLC picks the first arm, but the model's meaning is then an unspecified one of `"store_closed"` and `"error"`.
   - So the comment at `:92-95` ("`store_closed`" when it read `gotoes.error` with that kind) is not what the formula guarantees.
   - The same goes for `ErrorStops` holding for a correct client. TIDY item 7 offers "a configuration in which the store can close under a stream outside a shutdown, with the client's recorded kind checked (`ErrorStops` now checks it whenever the frame is read)" as the way to refuse R-5. Under that formula's meaning, `ErrorStops` could refuse the correct `OnError` there.
   - The first arm overlaps the others in the same way.
   - No TLC result at this commit depends on it, because no configuration sends `store_closed`.
   - `OnError` (`:424-427`) states the same choice correctly, with `IF`/`THEN`/`ELSE`.
   - Fix: make the guards exclusive, for example `f.k = "error" /\ f.kind # "store_closed" -> "error"`, or write the assignment as nested `IF`s.

   I classify this as the truth of a statement about the model. It is not a TLC-visible change in behaviour.

No other findings. The new `CASE` judges causes in the right order as TLC evaluates it. `ErrorStops` is not too strong for any correct client in the committed configurations. README's count of 30 mistakes, row 30 and TIDY item 7 are true.
