Commit: ae047942ed7f055aa889ea6286f5ed6e2600eaad
Verdict: pass

# Fidelity review, slice E0 (Go reference moved from 9bdd029 to d9c89c7; driver check)

Base: 97b2588. Commits reviewed: d2d5384 (golden/SOURCE, PLAN.md status line, three LEDGER.md rows) and ae04794 (PLAN.md section 4, the driver check). Neither changes Rust code or a Rust test. Go range: `git -C /home/user/gotoes diff 9bdd029 d9c89c7`, two commits (986e375, merge d9c89c7), 30 files.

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

## Observations (not blocking)

1. **Ledger row 3 leaves one test change out.** It names `RunStartPositionContract` and `AwaitReaderCaughtUp`, but not the matching one-line change to `runLatestNOrderingCases` in `stream_ordering_live_cases.go`. The stream ordering contract is not ported, so A8 will take it from Go as it stands then. Naming the file in row 3 would make the ledger complete.
2. **Ledger row 2 assigns the whole change to E4.** The change touches `observePersistedWatermark` (E4) and `reportCheckpointLag`, which MAPPING.md line 273 places "with the shared reader, slice E5". The row also has "Rust needs it: No" while its Done column stays empty, so it remains an open entry for `postgresstore` until E4 closes it. This is harmless, but "E4, E5", or marking it done with "No", would be more accurate.
3. **Ledger row 1 summarises the not-ready bound as "the persisted watermark".** Go is more specific. The bound comes from the store's `boundEndpoint`, which is the primary, or on a read-only store its replica. When that endpoint is up, the value is read through the one-second cache. When it is down, the cached value is taken with no query, which is 0 for a store that has been down since Start, so the stream starts at the beginning. That is lead decision 2026-10-19, option b, and the changed `unreachable_recovery_test.go` asserts it. Separately, a live `FromLatestSchemaType` stream now resolves its boundaries at its first `Next`, so a failure to resolve them is returned from `Next`, not from `QueryEvents` (CHANGELOG "Upgrading"). The row points to `live_start.go`, which is enough for E5 to find both, so this is only a note for whoever ports E5.
4. **`internal/testutil` is not in the "Ported from" table.** A4 ported `runStartSelectorRejectionContract` from `start_position_contract.go`. It is unchanged here, but listing it would make the ledger's "in step" rule apply to it.
