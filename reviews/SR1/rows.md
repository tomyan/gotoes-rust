Commit: 383a2815a19625d6684aa85935cfd653f4b92a0d
Verdict: pass

This is the confirm pass at 383a281, the fix commit after slice SR1's
first-round reviews of 9286009. `git diff 9286009 383a281 -- MAPPING.md`
changes two places in the SR1 section. Both come from `reviews/SR1/cold.md`,
findings 2 and 3.

- **The preamble and the memory-store row no longer say `live/cursor.rs`
  is moved by SR1.** They now say slice R1 had already moved it into
  `start.rs`. This is true:
  - the deletion is in R1's commit 6c65ea4;
  - at 5211ab4 (main), the memory store has `start.rs` and no
    `live/cursor.rs`;
  - at 383a281, none of `selection.rs`, `latest_schema.rs`,
    `visibility.rs`, `window.rs` or `start.rs` remains in
    `crates/gotoes-memorystore/src`.
- **The `ResolvedStart` row's `into_latest` text now says a live query
  keeps no event, only the sequence and creation time of each event in the
  window.** This matches `crates/gotoes/src/store/query_rules/start.rs` at
  383a281. `latest` collects a `WindowEnd` (`seq`, `created`) for every
  selected event of the window, and pushes the events themselves only when
  `selection.historical` holds. `into_latest`'s doc comment changed the
  same way. The earlier wording ("only the window's ends") understated what
  is kept.

No other row text changed, and no public signature changed. Earlier
findings 1 to 10 stay resolved as recorded below. No open findings.

The record of the confirm at 9286009 follows.


This is the rows-first review (founder decision 24) of "Shared query rules
for stores (slice SR1)" in `MAPPING.md`, confirmed on the merge of
origin/main, which now holds slice R1 at 5211ab4, into slice-SR1.

## What changed from the trial merge (sr1-trial faf4d68)

- **Code:** `git diff faf4d68 9286009 -- crates` is empty. My checks of
  the rows against `crates/gotoes/src/store/query_rules/start.rs` and
  `boundaries.rs`, made at the trial, still hold.
- **The SR1 section of `MAPPING.md`:** one sentence changed. The
  `ResolvedStart` row's LB1 sentence now names founder decisions 103 and
  106 and cites `TIDY.md` "2026-12-26, slice SR1" item 3. The other
  changed line in `MAPPING.md` is in R1's own section and came from main.
- **`TIDY.md` "2026-12-26, slice SR1" item 3:** reworded to cite both
  decisions.

I checked the reworded statements:
- Decision 103 is in `PLAN.md`, inside decision 92 (line 287 at 9286009),
  as cited. It resolves one boundary for the whole stream, and LB1 builds
  it.
- Item 3 says decision 106 was reported by the lead on 2026-12-26 and is
  not yet in `PLAN.md`. That is true: `PLAN.md` at 9286009 does not
  record it.
- Item 3 says today's `Selection` selects a filter's boundary event even
  when the filter's schema types refuse it, as Go and R1 do. That is true.
  `Boundaries::resolve` finds the boundary with the schema types left out,
  and `Boundaries::selects` passes the event that is the boundary
  (`Ordering::Equal`) without asking the filter.
- The rows and item 3 now say that LB1 keeps the signatures and revises
  what `accepts` and `start_after` do for `LatestOfSchemaType`. That is
  accurate.

## Findings from earlier rounds, and their outcome

From the review of 707a1eb:
1. **Read failures went through a side channel: resolved at c7c8c35.** The
   constructors now take an iterator of `Result<E, X>` and return
   `Result<_, X>`.
2. **The expiry rule and the bounds took the whole event: resolved at
   c7c8c35.** The rows now have `EventMetadata::is_expired`,
   `accepts(&EventMetadata, now)`, items `E: AsRef<EventMetadata>`, and a
   row for `impl<T> AsRef<EventMetadata> for Event<T>`.
3. **`ResolvedStart::new` took `options` beside the selection: resolved at
   c7c8c35.** The selection keeps the start, the limit and whether the
   delivery is historical.
4. **The rows cited records that did not exist: resolved at c7c8c35.** The
   `TIDY.md` entry exists, and the SQLite store's approval is attributed to
   the lead's brief, not to a recorded decision.
5. **The `into_latest` wording was unclear: resolved at c7c8c35.**
6. **A live `LatestN` stream buffered n events: resolved at c7c8c35.**
7. **The order precondition was not checked: resolved at c7c8c35 as a
   recorded decision.** The row states why the order is not checked, and
   the reason holds.

From the review of c7c8c35:

8. **The preamble claimed bare metadata is `AsRef<EventMetadata>`: resolved
   at fdf97a4.** The preamble now names `Event<()>`.

From the reviews of the R1 trial merge (5fe4b3b, then 72a2db0). At 5fe4b3b,
the R1 changes themselves matched the code:
- `position` for `LatestN` is the reported start;
- `start_after` for `LatestN` follows decision 94, and for
  `LatestOfSchemaType` follows decision 92;
- the read stops at n selected events.

Two findings were raised there:

9. **The claim that LB1 changes only the rules' internals was false:
   resolved at 72a2db0.** The `TIDY.md` heading was fixed at faf4d68, and
   the claim is restated with decisions 103 and 106 at 9286009.
10. **The decision's source was not recorded: resolved at faf4d68.** The
    doubled comma in the preamble was resolved at 72a2db0.

No open findings. The SR1 rows' Status is still "proposed". That is
correct for rows that await the founder's approval, and it is not this
review's to change.
