Commit: aab24f32d8fe860109ce86a3786ff0efa134e654
Verdict: pass

Fourth pass of the SQ3 rows review, at aab24f32. `git diff 91dac170 aab24f32 -- MAPPING.md TIDY.md` changes one line of `TIDY.md` and nothing in `MAPPING.md`. The slice commit 8f2ec836 between them (WAL and the busy timeout, code only) is not part of this review. Go reference: /home/user/gotoes at 8fb72a1. This review covers rows only, so the gate was not run. Earlier rounds: 1edd04bd (findings 1 to 8), dabcaa3f (A, B) and 91dac170 (C).

## Earlier findings

1 to 8. **Resolved**, as recorded at dabcaa3f.

A, B. **Resolved**, as recorded at 91dac170. The rows are unchanged since then.

C. **Resolved.** `TIDY.md` "2027-01-01, slice SQ3" item 3(c) now matches the trait row. It says that `close` waits for a run in progress, which records its result as any run does, then ends the erasure problem and clears the condition, so `health` is `Ok` once `close` has returned. It also says that a `health` call made while `close` waits may see that run's report. And it names both departures from Go: Go cancels a run in flight at `Close` and never reports it, and Go's PostgreSQL store reports `Failed`/`closed` after `Close`.

## Open items for the founder (not findings)

The rows settle four behaviours that the founder decisions leave open. Each is marked "lead's proposal, for the founder" in its row and listed in `TIDY.md` "2027-01-01, slice SQ3" item 3:
- (a) WAL mode and the 1 s busy timeout on every file, and the change this makes to the reason the founder accepted in decision 107 for a lock wait with no deadline (item 1);
- (b) Go's two-failed-runs rule for `erasure_overdue`, applied to the SQLite store;
- (c) health at and after `close`;
- (d) the Durable Object store not reporting failed erasures through `health`.

Under decision 112 these go to the founder, not under the lead's standing approval.

No finding remains.
