Commit: 1e0d8efe10f69c6d4586d82ec72f73982942c6b7
Verdict: pass

# Slice E0: cold review, round 2 (confirm)

Reviewed: `git diff ae04794 1e0d8ef` (LEDGER.md and PLAN.md, 6 lines each way) and the amended message of 1e0d8ef, against `git diff 9bdd029 d9c89c7` in gotoesdev/gotoes (read only; that checkout was not changed) and the E0 spike report.

## Gate

`scripts/check full`: exit 0 ("full gate passed"). It ran in the worktree at ee836b1, whose only difference from 1e0d8ef is three files under `reviews/E0/` (`git diff --stat 1e0d8ef ee836b1`), plus an uncommitted change to `reviews/E0/adversary.md`. No code, script or golden file differs from 1e0d8ef.

## Earlier findings

1. **LEDGER.md:7 incomplete: resolved.** The entry now names the following, and each matches Go at d9c89c7:
   - The ready reader's watermark (`live_start.go` `fixOpenBound`, `s.shared.current()`).
   - Before the reader is ready, the persisted watermark of the endpoint through the one-second cache. While the endpoint is up this sends a query whose failure fails the open (`persistedWatermarkValue`; `store.go` `createLiveStream` returns `NewErrorStream`).
   - While the endpoint is down, the cached value. Go's comment in `live_start.go` argues this is 0, and `markDown` is called only at Start's check and in the reconnect loop (`endpoint_checks.go:125`, `endpoint_reconnect.go:37`). `boundEndpoint` and `readerEndpoint` are the same function at d9c89c7 (`endpoint.go:129`), so "its endpoint" is true.
   - `ToSequence` lowered to the bound (`live_start.go` `startLive`, `ordered_reader.go` `startLive(ctx, selector)`).
   - Boundaries resolved at the first `Next`, so their errors come from `Next` (`store.go:203-207`).
   - The four test files named are all changed or added in the diff. Slices E5 and E8 fit PLAN.md phase E items 5 and 8 (E8 covers the unreachable-start and recovery fixtures).
2. **LEDGER.md:8 slice: resolved.** The row now names E4 and E5, and says which function each slice ports. This matches MAPPING.md:353 (`observePersistedWatermark`, E4) and MAPPING.md:273 (`reportCheckpointLag`, E5). The diffs of `shared_reader_buffer.go`, `watermark_checkpoint.go` and `export_test.go` replace the inline locked read with `cachedPersistedWatermark()` and change nothing else.
3. **PLAN.md:76 `simple_query`: resolved.** The line now says "the simple-query protocol (`simple_query`, or `batch_execute`, which sends the same message)". This agrees with the report and with tokio-postgres 0.7.18 `src/simple_query.rs`.
4. **PLAN.md:80 proposal stated as settled: resolved.** The line now reads "as the check proposed and not yet settled", "would fail, not skip" and "It was not tried in CI". This agrees with the report's "Proposal" section (lines 152-174, "this was not checked from here"). Adopting the arrangement is left to slice E1 in FACTORY.md.
5. **Commit message "24 tests against a PostgreSQL 16 cluster": resolved.** It now reads "(one cluster for the run, and their own for the two tests that stop a server)". "Compiling this repository's schema.rs and gap_marker.rs unchanged" matches report line 34: the spike compiled the files through `#[path]` without modifying them. They came from c2b67a7. `gap_marker.rs` is identical at 1e0d8ef. `schema.rs` only gains the `RETIRED_COLUMNS` constant, and `create_table_sql` is unchanged.

Earlier notes:
- The PLAN.md:3 status line now says "Slices are built and merged as `LEDGER.md` and `reviews/` record". That is true.
- LEDGER.md:9 now names the extra `AwaitReaderCaughtUp` calls. They match `stream_ordering_live_cases.go` (`runLatestNOrderingCases`) and `start_position_contract.go`.

## New findings

None that change behaviour, public API or the truth of a statement.

Minor, no change required: the message's last paragraph lists the E5 entry and the slices owed as the ledger corrections. It does not mention the A8 entry (LEDGER.md:9), which was also extended. That is an omission, not a false statement.
