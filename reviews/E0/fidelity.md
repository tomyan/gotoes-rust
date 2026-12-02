Commit: 1e0d8efe10f69c6d4586d82ec72f73982942c6b7
Verdict: pass

# Fidelity review, slice E0 (Go reference moved from 9bdd029 to d9c89c7; driver check)

Base: 97b2588. Commits reviewed: d2d5384 (golden/SOURCE, PLAN.md status line, three LEDGER.md rows) and 1e0d8ef (PLAN.md section 4, the driver check; amended from ae04794, which this report first reviewed). Neither changes Rust code or a Rust test. Go range: `git -C /home/user/gotoes diff 9bdd029 d9c89c7`, two commits (986e375, merge d9c89c7), 30 files.

The question for this slice: did any Go test, or Go source a Rust test was ported from, change between 9bdd029 and d9c89c7 so that a Rust test should now mirror it, and does LEDGER.md name every such change with the slice that owes it?

## Method

- Read the whole Go diff, tests and source.
- Compared each changed Go file with the "Ported from" table of LEDGER.md, the `// Go:` comments in `crates/`, and MAPPING.md.
- Regenerated every reference table from an exported copy of the Go tree at d9c89c7, made with `git archive` into the scratchpad, so the user's checkout was not touched. That covers `golden/gen/main.go` and the ten hand-run `*_gen_test.go.txt` generators. I compared the output byte for byte with `golden/`.
- Ran `cargo test --workspace` with a 300 s timeout.

## Reference tables at d9c89c7

| Table | Result |
|---|---|
| events, filter_contract, health, idempotency, json_equality, json_equality_deep, query_options, reserved_keys, seq_ref, sse, times (`main.go`) | byte-identical |
| postgres_append, postgres_buffer, postgres_erasure, postgres_names, postgres_query, postgres_reader_error, postgres_schema_check, read_filters, sse_internal | byte-identical |
| postgres_records | Differs only in the 38 `direct row` / `direct message` gap-marker cases. Those fields hold Go's clock and a random ULID (`now`, `ulid`, `id`, `created`, `data`, `message`). In all 38, `kind`, `table`, `seq`, `processor` and `aggregate_id` are equal. The 72 `composed` cases and every other section are identical. |

This matches the claim in the commit message. Rust tests: all suites pass (217, 228, 52, 44, 42, 32 and smaller; 0 failed).

## Changed Go tests and source, against what is ported

| Go file (change) | Ported here? | Rust test to mirror now | Ledger |
|---|---|---|---|
| `internal/testutil/start_position_contract.go`: `RunStartPositionContract` gains two live cases (LatestN and FromLatestSchemaType with appends before the first Next); `AwaitReaderCaughtUp` added before the existing live LatestN case; helper `nextContractIDs` | Only `runStartSelectorRejectionContract` was ported (A4, `given_two_start_selectors_when_validated_then_it_is_refused`). It is unchanged at d9c89c7. | none now; the new cases need a store | row 3, A8 |
| `internal/testutil/reader_position.go` (new: `AwaitReaderCaughtUp`, `newestSequence`) | no | none | row 3, A8 |
| `internal/testutil/stream_ordering_live_cases.go`: `AwaitReaderCaughtUp` before the live LatestN stream in `runLatestNOrderingCases` | no (the stream ordering contract is not ported) | none | not named (observation 1) |
| `postgresstore/live_start.go` (new), `from_now.go` (removed), `live_stream.go`, `ordered_reader.go`, `store.go`, `shared_reader.go`, `endpoint_checks.go`, `endpoint_reconnect.go`: the live start bound; the reconnect's tip read removed | no (live streams, the ordered reader, endpoint checks and reconnect are E1, E3, E5 and E8) | none | row 1, E5 |
| `postgresstore/live_start_rule_test.go`, `live_start_not_ready_test.go` (new); `from_now_reader_test.go` (`TestFromNow_GivenAStartedStoreWhoseDatabaseStopsReplying...` becomes the three-case table `TestLiveOpen_...`) | no | none | covered by row 1, E5 |
| `postgresstore/unreachable_recovery_test.go`: a FromNow stream opened while the primary was down now delivers the earlier events (`before`) first; two FromNow-tip tests removed; the tip-read tests become role-check tests (`roleCheckFrozen`, `pg_is_in_recovery()`) | no (E8 failure fixtures) | none | the behaviour is covered by row 1; the fixture renames need no row |
| `postgresstore/endpoint_check_wait_internal_test.go` `TestAwaitCheck_...`: the fixture result changes from `tip: 7` to `role.inRecovery`, because `endpointCheck.tip` is gone | no (`awaitCheck` is E1/E8) | none | none needed; `awaitCheck` is unchanged |
| `postgresstore/persisted_watermark.go`: `cachedPersistedWatermark` added | P4 ported only the reading of a stored checkpoint (`loadPersistedWatermark`'s decoding), which is unchanged | none | row 2 |
| `postgresstore/watermark_checkpoint.go` `observePersistedWatermark`; `shared_reader_buffer.go` `reportCheckpointLag`; `export_test.go`: the cached read replaced by the new function | No. Neither function is ported (no `observe`/`checkpoint_lag` in `crates/`). The P4 and P7 parts of these files are unchanged; `postgres_records` and `postgres_buffer` regenerate as above. | none | row 2 (observation 2) |
| `postgresstore/buffer_cost_test.go`, `context_error_test.go` | no; comment change only (`from_now.go` → `live_start.go`) | none | none needed |
| `CHANGELOG.md`, `docs/`, `llm.txt`, `Makefile`, `STORE_TOPOLOGY_PLAN.md` | documentation | none | — |

No file under `internal/event`, `internal/store`, `internal/filtercontract`, `internal/health`, `internal/system`, `authorise`, `sse` or the root `health.go` changed. The same holds for the ported `postgresstore` files: `append_statement_sql.go`, `query_builder.go`, `reader_error_class.go`, `endpoint_reachability.go`, `table_name.go`, `schema.go`, `schema_check.go`, `retired_columns.go`, `notification_channel.go`, `erase_*.go`, `reader_error.go`, `shared_reader_failure.go`, `health_evaluate.go`, `shared_reader_erasure.go`, `buffer*.go`, `gap_fill.go` and `query_match.go`. For `watermark_checkpoint.go` and `persisted_watermark.go`, only the unported functions above changed.

Result: no Go test that a Rust test was ported from changed. No Go change between 9bdd029 and d9c89c7 needs a ported Rust test to be added, removed or changed now. Nothing is missing or weakened. No Rust test asserts behaviour that Go no longer supports: the `// Go:` and "at 9bdd029" comments in `filter_sql/tests.rs` and `append_statement_sql/keyword_and_shape_tests.rs` name code that is unchanged at d9c89c7.

## Recheck of the amendment (ae04794 to 1e0d8ef)

`git diff ae04794 1e0d8ef` changes only LEDGER.md (the three `d9c89c7` rows) and PLAN.md (the status line, the simple-query bullet, the PostgreSQL-tests bullet). No Rust code or Rust test changed, so the results above stand. Each changed statement, checked against Go at d9c89c7:

| Statement | Go source | Result |
|---|---|---|
| Row 1: on a ready reader the bound is the shared reader's watermark | `live_start.go` `fixOpenBound`: `s.shared.current()` when `isReady()` | true |
| Row 1: before a not-ready reader's startup, the persisted watermark of its endpoint through the one-second cache, a query that can fail the open, while the endpoint is up | `fixOpenBound`: `boundEndpoint()`, then `persistedWatermarkValue(ctx)`, whose error is returned from the open | true |
| Row 1: 0 while the endpoint is down | `fixOpenBound` takes `ep.cachedPersistedWatermark()` with no query; the comment in `live_start.go` and CHANGELOG say this is 0 because an endpoint is down only when it has been down since Start | true as Go states it (observation 3) |
| Row 1: `LatestN` resolved with `ToSequence` lowered to the bound | `startLive`: `bounded.ToSequence` lowered to `openBound`, used for `LatestN` and `FromLatestSchemaType` | true (observation 3) |
| Row 1: a live `FromLatestSchemaType` stream resolves its boundaries at its first `Next`, so their errors come from `Next`, not `QueryEvents` | `startLive` runs at the first `Next`; CHANGELOG "Upgrading" | true |
| Row 1: the owed tests are `live_start_rule_test.go`, `live_start_not_ready_test.go`, `unreachable_recovery_test.go`, `from_now_reader_test.go`; slices E5, E8 | These are the four `postgresstore` test files whose behaviour changed. `unreachable_recovery_test.go` uses the failure fixtures, which are PLAN step 8 (E8). | true |
| Row 2: `observePersistedWatermark` (E4) and `reportCheckpointLag` (E5); slices E4, E5 | MAPPING.md line 353 (`Store.observePersistedWatermark`, slice E4) and line 273 (`reportCheckpointLag`, slice E5) | true; closes observation 2 |
| Row 3: `AwaitReaderCaughtUp` in `reader_position.go`, also called in the existing live `LatestN` case and in `runLatestNOrderingCases` (`stream_ordering_live_cases.go`) | `reader_position.go:22`; `start_position_contract.go:154` (existing case) and 172, 188 (the two new cases); `stream_ordering_live_cases.go:98`; no other caller in the tree | true; closes observation 1 |
| PLAN.md: `batch_execute` sends the same simple-query message | tokio-postgres `batch_execute` uses the simple-query protocol | true; no Go test involved |
| PLAN.md: status line and the PostgreSQL-tests bullet | process statements; no Go test involved | no fidelity bearing |

Go test changes between 9bdd029 and d9c89c7 not named in a ledger row: `endpoint_check_wait_internal_test.go` (`TestAwaitCheck_...` fixture changes from `endpointCheck.tip` to `role.inRecovery` because the tip is gone, which row 1 records as "the reconnect's tip removed"); `export_test.go` (`CachedPersistedWatermark` calls the new function, row 2); `buffer_cost_test.go` and `context_error_test.go` (comments only); the helper `nextContractIDs` in `start_position_contract.go` (used only by the two new cases in row 3). None of these is ported, none asserts new behaviour that the rows leave out, and each will be ported from Go as it stands when its slice comes. Nothing Go-tested is unrecorded.

## Observations (not blocking)

1. Closed by 1e0d8ef: row 3 now names `runLatestNOrderingCases` in `stream_ordering_live_cases.go`.
2. Closed by 1e0d8ef: row 2 now names E4 and E5, with the function each owes. Its "Rust needs it: No" with an empty Done column is still an open entry until E4 and E5 close it, which is correct.
3. **Row 1, two wording points for whoever ports E5.** (a) "0 while it is down": Go does not use a literal 0; it reads the endpoint's cached value (`cachedPersistedWatermark()`), which is 0 under Go's stated rule that an endpoint is down only when it has been down since Start. Go's CHANGELOG uses the same wording as the row, so the row is true, but the port should read the cache, not write 0. (b) "`LatestN` is resolved with `ToSequence` lowered to the bound": Go lowers `ToSequence` for `FromLatestSchemaType` too (both go through `bounded` in `startLive`). The row is true but names only one of the two.
4. **`internal/testutil` is still not in the "Ported from" table.** A4 ported `runStartSelectorRejectionContract` from `start_position_contract.go`. It is unchanged at d9c89c7, but listing it would make the ledger's "in step" rule apply to it.
