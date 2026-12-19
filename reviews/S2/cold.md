Commit: 6f80b7a325ba6ce347c99bf0e7c1392a24a1c99f
Verdict: pass

Cold review of slice S2, round 5 (confirm pass). Base b68b223. I read the changes since round 4 with `git diff 9976f04 6f80b7a -- spec TIDY.md`. The commit between them, d09bee8, holds only the round-4 reports. The only change is `spec/LiveStream.tla:449-453`: the `CASE` that set `gMustStop` in `Receive` is now nested `IF`/`THEN`/`ELSE`. `TIDY.md` is unchanged. I ran TLC (pinned jar v1.7.4, `-workers 1 -deadlock`) in a scratch worktree on `Latest` only: no error, 303,770 distinct states, which matches README. I did not run `spec/check` as a whole, `Protocol` or `BrokenServer`. For the rest of the results I rely on the run the lead reported: the README counts, and mistakes 13, 14, 25, 26 and 30 reporting `ErrorStops`.

## Earlier finding (round 4, at 9976f04)

1. **The `gMustStop` `CASE` relied on TLC's evaluation order: fixed.** The new formula is:

       IF gMustStop # "none" THEN gMustStop
       ELSE IF f.k = "error"
            THEN IF f.kind = "store_closed" THEN "store_closed" ELSE "error"
            ELSE IF Malformed(f) THEN "malformed" ELSE "none"

   - **One value for every frame and state.** An `IF` has exactly one value whenever its condition is a boolean. Every frame is built by `Frame` (`:108-109`), so every frame has the fields `k`, `kind` and `id`. That makes each condition a boolean in every reachable state.
   - **The order of causes.** A cause already recorded is kept. That is "the first such cause" in the comment at `:92-95`, and it is the same rule `Refuse` uses (`:242`).
   - Within one frame, an error frame gives `"store_closed"` exactly when its kind is `store_closed`, and `"error"` otherwise. That is the choice `OnError` makes (`:424-427`).
   - The causes cannot clash within one frame: `Malformed` (`:436-438`) is true only for `start` and `event` frames, so an error frame is never also malformed. The `"malformed"` branch is reached only for non-error frames.
   - **TIDY item 7.** Its statement, "`ErrorStops` now checks it whenever the frame is read" (`TIDY.md`, 2026-12-17, item 7), is now what the formula guarantees. Reading a `store_closed` error frame, with no earlier cause, sets `gMustStop` to `"store_closed"`. `ErrorStops` (`:535`) then requires `cerr = "store_closed"`, so a client that recorded it as another error would be refused.

## Other CASEs in spec/LiveStream.tla

I checked each of the three that remain. None has overlapping guards.

- **`:148-155`:** the guards are `mode = "first" / "since" / "now" / "time" / "latest"`. These are distinct constants, so at most one guard is true.
- **`:444-448`:** the guards are `f.k = "hb" / "start" / "event" / "end" / "error"`. These are exclusive, and they cover every frame: the five constructors at `:110-114` are the only places frames are built.
- **`:574-582`:** the guards are on `mode` again, with the same five distinct values.

## Findings

None.
