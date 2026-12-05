Commit: 9cbfb2ed4a8c3c4ad3284633db3d90aeacf21702
Verdict: pass

Confirm pass of the rows-first review of slice E4 (founder decision 24), of `9cbfb2ed4a8c3c4ad3284633db3d90aeacf21702`. The first round was of `81ed56d2d374a528fa611a227615054f18465f0d`, with verdict fail and 3 findings.

This pass checks each of those findings against `git diff 81ed56d 9cbfb2e -- MAPPING.md TIDY.md`, which changes:
- `MAPPING.md` rows 561, 563 and 567-572 of section "Persisted watermark (slice E4)";
- `TIDY.md` "2026-12-05, slice E4", which gains items 2 and 3.

Go reference: `/home/user/gotoes` at `d9c89c7`. No code was reviewed and the gate was not run. The uncommitted working tree is not part of this pass. Line numbers are those of `MAPPING.md` at `9cbfb2e`.

Under decision 24, a point sent to the founder in `TIDY.md` answers a finding when the row itself states the open choice.

## First-round findings

1. **The cadence's overflow: resolved.**
   - Row 568 (`checkpoint_due`) now has `current` plus the interval, and plus one, wrap as Go's `int64` sums do (`wrapping_add`). That matches `watermark_checkpoint.go:143,152`.
   - Row 569 (`record_watermark_if_due`) states `proven < current + CHECKPOINT_INTERVAL` and `proven <= reloaded + 1`, each wrapping. That matches `:94,104`.
   - Row 570 (`observe_persisted_watermark`) states `cached + 1` wrapping. That matches `:128`.
   - No difference from Go remains.
2. **The connection's text, the one connection and the waits: resolved, sent to the founder.**
   - Row 567: a source failure in the load now reads `load the persisted watermark: <cause>`, Go's text (`persisted_watermark.go:113`).
   - Row 572:
     - `CheckpointError::Connection` now holds `watermark: Seq`;
     - its text is stated: `record watermark checkpoint <w>: <cause>`, Go's text (`watermark_checkpoint.go:176`).
   - Row 571 names the one connection for all attempts and refers it to `TIDY.md` "2026-12-05, slice E4" item 2.
   - Row 561 states that the waits have no deadline of the store's own and refers that to item 2 as well.
   - Item 2 is a founder item tied to E2b items 3 and 4. It states Go's one connection per statement, and the waits' deadline as the caller's drop.
3. **What a dropped load or insert leaves: resolved, sent to the founder.**
   - Row 561 states that a dropped load's query runs to its end and only reads.
   - Row 571 states three things: no cancel request is sent; an insert already sent may store the checkpoint without the cache being raised; and Go's lib/pq cancels when the context ends.
   - `TIDY.md` item 3 gives the founder the choice: accept it, or send the cancel request with E2c's.

## Notes from the first round

- Note 3 (the argument's name): resolved. `PersistedWatermark::value` now takes `now: &(dyn Fn() -> Instant + Sync)` (row 563).
- Notes 1 and 2 (`load_query` and `insert_statement` returning `String`; `raise` taking `Option<Seq>`) are unchanged. They did not affect the verdict and still do not.

## New note (does not change the verdict)

- Row 567's `Display` cell names `load the persisted watermark: <cause>` twice:
  - once "for both the source's failure and the query's";
  - again "with the cause as `cause_text` writes it".

  It reads as three texts where there are two. It also leaves unclear whether the source's cause is written by `cause_text` or by its own `Display`. Worth tidying in the row when the code is written; the cold review checks the built text.
