# Handover, 2026-12-06

The lead paused the port at main 432777f with nothing in progress. Every slice session is idle. This note says where to resume. `PLAN.md` section 12 holds the decisions, `TIDY.md` the queued items.

## State

- Landed on 2026-12-05 and 06: K2, T9, T10, B1, D1, B3, T11, D1b, B2, B4, E3, TK1, and factory and docs commits up to the decisions 52 to 57 commit.
- Rough progress by phase weight: about 40% overall (A about 90%, B about 55%, C about 50%, D about 25%, E about 55%; F, G and H not started).
- The CI job `deep` has a 60-minute limit (`FACTORY.md`, "Gates"). E3's mutation gate took 27 minutes when E3 landed.

## Next, in order

1. **Ninth factoring review.** Five slices have merged since the eighth (D1b, B2, B4, E3, TK1), so `scripts/review-check` refuses a sixth until one is committed. Run the `factoring-reviewer` agent on main, commit the report under `reviews/factoring/` and a `TIDY.md` section for its findings.
2. **Slice E5, the PostgreSQL live half.** Rewrite the earlier brief with decision 57: the connect entry point and its builder are new rows for the founder first, and the TLS choice applies to the `LISTEN` connection. Run TK1's stream suites on `PostgresStore`. Before the kit's time-erasure and seq-ref repeat cases can run there, `gotoes_postgres::Error` needs `detail()` (B2 item 2, E3 item 12, TK1 item 16).
3. **A tidy session.** Decision 52 (the unused server items), decisions 54 and 55 in the server routes, factoring entries left over, TK1's lead items 5 to 13, and TK1 item 13's clock count (eight test clocks now, not five).
4. Further slices once those are under way: C3 (server authorisation), B5 (contract suites over HTTP using the kit), then E6 after E5.

## Queued items the lead now settles (decision 56)

Settle each by the recommendation already written in `TIDY.md`, recording it as a decision in `PLAN.md` section 12. These are B2 item 1; B3 items 1, 2, 9 and 10; D1 items 2 to 8; E3 items 1 to 4 and 8; TK1 items 1 to 4; B4 item 7; factoring findings 98, 99, 101, 102, 109 and 110; finding 78; C2's two items; M2's items; E2c items 1 to 7; K2 items 2 to 9 and 16; B1 items 1 to 5, 7 and 8; findings 86, 91 and 94. Bring the founder only what decision 56 keeps for them. B3 items 2 and 9 and B4 item 2 are Go findings; collect them for a report to the Go project.

Drafted on the branch `docs-decisions` (2026-12-06), for the lead to check: decisions 58 to 64 settle D1 items 2 to 6, E3 items 3, 4 and 8, TK1 items 1 to 4, B3 item 10, E2c items 5 to 7, K2 items 3 to 9 and findings 86, 98 and 99, each marked in `TIDY.md`; E2c item 2 is marked answered by decision 57. `GO-FINDINGS.md` holds every Go finding recorded so far. The other listed items go to the founder or are unclear; the lead has the list.

## How the lead works

- Work in scratch worktrees, not the founder's checkout. Land a slice with `scripts/merge-slice ID` from a `land-ID` worktree, in the background with a long timeout (the gate can take 30 minutes), then remove the worktree.
- One cloud session per slice, briefed with the needed `PROTOCOL.md` sections pasted in, reporting to the lead. When main moves under a finished slice, the session merges main, re-confirms its reviews (the adversary as a confirm only), runs `scripts/review-check` and pushes.
- At most four sessions at once, where they are independent.
