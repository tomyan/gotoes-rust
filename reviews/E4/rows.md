Commit: 81ed56d2d374a528fa611a227615054f18465f0d
Verdict: fail

Rows-first review of slice E4 (founder decision 24) of `81ed56d2d374a528fa611a227615054f18465f0d`, against its parent. Reviewed: `git diff 81ed56d^ 81ed56d -- MAPPING.md TIDY.md`, which is:
- the new section "Persisted watermark (slice E4)", `MAPPING.md` lines 548-593;
- the changed rows of "Gap marker and checkpoint records (slice P4)" and "Erasure SQL and notifications (slice P8)";
- `TIDY.md` "2026-12-05, slice E4", item 1.

Go reference: `/home/user/gotoes` at `d9c89c7`: `postgresstore/persisted_watermark.go`, `watermark_checkpoint.go`, `sequence_taken.go`, `erase_expired.go` and `scan_owned.go`. Line numbers are those of `MAPPING.md` at `81ed56d`. No code was reviewed and the gate was not run. The uncommitted working tree is not part of this review.

Every item is crate-private, so decision 19 (`#[non_exhaustive]`) does not apply. Item 4 is checked only for the shape of the crate-private signatures.

Checked and found right:
- The golden-case counts in the decision 36 paragraph (lines 576-578) match `golden/postgres_records.json` and `golden/postgres_erasure.json`:
  - 38 of 110 gap markers below 1;
  - 14 of 38 checkpoints below 1;
  - 9 loads at 0;
  - the two negative loads, -5 and `i64::MIN`, with the names given;
  - 12 of 57 `erase_expired` calls and 2 of 40 `erasure_overdue` reads below 0.

  The batch-size refusals that leave with the negative-watermark cases are still covered at watermarks of 0 or more (batch sizes `i64::MIN`, -1000, -1 and 0).
- For the erasure rows, binding `None` as 0 erases nothing, as Go's `seq <= 0` does (`erase_expired.go:19,91`).
- `checkpoint_due`, `record_watermark_if_due`, `reload_persisted_watermark`, `raise` and the cache follow Go's steps and order:
  - `watermark_checkpoint.go:88-116,142-153`;
  - `persisted_watermark.go:25-86`.

  The exception is the overflow in finding 1.
- The `CheckpointError` texts for the insert, the classify join and the all-attempts case match `watermark_checkpoint.go:176,180-181`, and `sequence_taken.go:78` for `read primary key name of`.
- `watermark_of_checkpoint` returning `Option<Seq>` and refusing a claim below 0 after the id comparison follows decision 36. The new text is necessarily the port's, and the row states it.

## Findings

1. **The cadence's overflow is settled in Rust, unlike Go and without a founder decision (lines 568, 569 and 570).**
   - Go adds in `int64`, which wraps:
     - `proven >= current+checkpointInterval` and `proven > current+1` (`watermark_checkpoint.go:143,152`);
     - `proven < current+checkpointInterval` (`:94`);
     - `proven <= reloaded+1` (`:104`);
     - `proven <= reader.cachedPersistedWatermark()+1` (`:128`).
   - The `checkpoint_due` row (568) has these sums saturate at `i64::MAX`, and itself notes that Go's wrapped sum makes every check due. The rows for `record_watermark_if_due` (569) and `observe_persisted_watermark` (570) do not say what their three sums do.
   - A `current` this high comes only from a checkpoint written by direct SQL. That case is in the port's reach: line 576 keeps reading every stored checkpoint, up to `i64::MAX`.
   - `CLAUDE.md` says that where Go looks wrong, the port stops and reports it, and does not settle it in Rust. Saturation is a choice of this port. Neither `TIDY.md` "2026-12-05, slice E4" nor `DIVERGENCE.md` sends it to the founder or to Go, and `i64::wrapping_add` would match Go exactly.
   - Fix: either (a) use Go's wrapping arithmetic in all five comparisons and say so in each of the three rows; or (b) keep saturation and add it to `TIDY.md` as a founder item and a Go finding. Rows 569 and 570 must state their arithmetic either way.

2. **The connection text, the one connection, and the wait for it rest on founder items that are still open, and one text is not stated (lines 566, 567, 571 and 572).**
   - Row 567 gives `WatermarkLoadError::Connection` the text `take a connection: <cause>`, citing the append's precedent, `TIDY.md` "2026-12-05, slice E2b" item 3. That item is a founder item still unanswered: neither `PLAN.md` section 12 nor `TIDY.md` marks it answered. As written it covers only the append.
   - In Go, a pool failure surfaces inside the statement that needed the connection:
     - `load the persisted watermark: <cause>` (`persisted_watermark.go:113`, through `scan_owned.go:46`);
     - `record watermark checkpoint <w>: <cause>` (`watermark_checkpoint.go:166,176`).

     The port's texts differ from both.
   - Row 572 lists `CheckpointError::Connection { source }` but gives no `Display` for it. Its "Display gives Go's texts" covers only the load, encoding, insert and all-attempts texts, so the variant's text is undecided.
   - Row 571 runs every attempt of the insert on one connection, where Go's `ExecContext` takes one per attempt (`watermark_checkpoint.go:166`). That is the other half of E2b item 3.
   - The wait for that connection, and the waiter's wait on the async mutex (row 561, "until its own future is dropped, which is its deadline"), are waits with no deadline of the store's own. That is E2b item 4, also open; `CLAUDE.md` requires every wait to have a deadline.
   - `TIDY.md` "2026-12-05, slice E4" names none of this.
   - Fix: state `CheckpointError::Connection`'s text in row 572. Then either add to `TIDY.md` that the founder's answers to E2b items 3 and 4 cover the load and the checkpoint insert (naming Go's two texts above), or use Go's texts.

3. **What a dropped load or insert leaves on the server is not stated, and differs from Go (lines 561, 566 and 571).**
   - In Go the load and the insert run under the caller's context: `queryFirstRow` (`scan_owned.go:46`) and `ExecContext` (`watermark_checkpoint.go:166`).
   - When that context ends, lib/pq v1.10.9 sends a cancel request for the running statement (its `watchCancel` in `conn_go18.go`). This is from the lib/pq source; it is not in the Go checkout.
   - `tokio-postgres` sends no cancel when a future is dropped, so the statement runs on to its end on the server, holding the connection. With a dropped `record_watermark`, a checkpoint can still be stored, and the cache is not raised.
   - Row 561 says only that a dropped load "releases" the async mutex. Decision 7's cancel request is decided for the append alone, and is built in slice E2c.
   - Fix: state in rows 561, 566 and 571 what a drop leaves. Either say that decision 7's cancel applies to these statements when E2c builds it, or send the question to the founder in `TIDY.md` "2026-12-05, slice E4".

## Notes (do not change the verdict)

- Two builders differ from the crate's other statement builders:
  - `checkpoint::load_query` and `checkpoint::insert_statement` (rows 566 and 571) return a bare `String`;
  - `erase_expired_statement` and `erasure_overdue_statement` return a `BoundStatement` carrying their parameters.

  `load_query` binds one fixed value (the schema type), so it fits `BoundStatement`. The `_statement` suffix means a bound statement in one module and bare text in the other.
- `PersistedWatermark::raise(&self, persisted: Option<Seq>, now)` (line 562) takes an `Option` whose `None` does nothing. Taking `Seq`, with callers matching on the loaded `Option`, would say that in the type. The current form is also consistent with Go and is not wrong.
- `PersistedWatermark::value` takes `clock: &(dyn Fn() -> Instant + Sync)`, while the store's methods take `now: &(dyn Fn() -> Timestamp + Sync)`. Both are seams that `TIDY.md` E4 item 1 replaces with the store's clock; the different names could make that change harder.
