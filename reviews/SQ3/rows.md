Commit: 91dac1701ba22a5001edd20958b65292476755f0
Verdict: fail

Third pass of the SQ3 rows review: `git diff dabcaa3f 91dac170 -- MAPPING.md`, with the changed rows and the `TIDY.md` section they point to read in full at 91dac170. Go reference: /home/user/gotoes at 8fb72a1. No code exists yet, so the gate was not run. Earlier rounds: 1edd04bd (findings 1 to 8) and dabcaa3f (findings A and B).

## Earlier findings

1 to 8. **Resolved**, as recorded at dabcaa3f; nothing in this change reopens them.

A. **Resolved.** The `start`/`close` row (Area Q) now says "A run in progress when `close` is called finishes first (`close` waits for it), and `close` then clears its report (the trait row)". The trait row says the same: `close` waits for the run, which holds the lifecycle lock, then ends the erasure problem and clears the condition. So `health` is `Ok` once `close` has returned, and no run is made or recorded after it. The two rows agree, and the row states what a caller may see meanwhile: a `health` call made while `close` waits may see what that last run recorded. This departs from Go in one case: Go cancels a run in flight at Close and does not report it (`postgresstore/shared_reader_erasure.go:69-75`), and its health stops tracking at once (`health.go:86-96`). Here a failed run that finishes while `close` waits can show `Degraded` until `close` clears it. The row says so, so it is a stated choice, and it sits under the rule already marked for the founder. With this wording no closing mark is needed.

B. **Resolved.** `since` is now "written as Go's `time.RFC3339` writes it: to the second, with no fraction, in the store clock's offset". That matches `postgresstore/health_details.go:39-40`.

## New finding

C. **`TIDY.md` "2027-01-01, slice SQ3" item 3(c) still has the old wording, which the rows no longer state.** It says "After `close`, the SQLite store's health is `Ok` again and a run in progress at `close` is not recorded". The rows now say the opposite: the run is recorded, and `close` then clears its report, so a `health` call during `close` can see it. This item is the list of choices that go to the founder, so the founder would be asked to approve a behaviour the rows do not have. Fix: reword item 3(c) to match the trait row: "`close` waits for a run in progress, then clears its report, so `health` is `Ok` once `close` has returned; a `health` call made while `close` waits may see that run's report, where Go does not report a run in flight at `Close`; Go's PostgreSQL store reports `Failed`/`closed` after `Close`".

No other finding. Once item 3(c) is reworded, the rows pass.
