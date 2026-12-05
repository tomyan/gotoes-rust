Commit: fba54fa1a7ea205d27a68cd4c154be4d048eba34
Verdict: pass

Cold review of slice A8, confirm pass on the merge commit fba54fa. Its parents are 789a3a1 (slice-A8) and 2b013f6 (origin/main, with slices E2b and I7 and founder decision 48). The previous pass was on 6d59a54 and is committed at 1a7334f. Go is at d9c89c7.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` on fba54fa exited 0: "full gate passed", 1156 tests run, 1156 passed, in 10.2 s.

A first run, made while another agent's test run was loading the machine (load average 8.6), was stopped by the gate's 30 s limit on the test run. Four `gotoes-postgres` tests were stopped by SIGTERM mid-run and 278 tests were not run. None of the tests that ran failed. I reran the gate once that load had ended, and that run is the result above.

## The merge's resolution

- **`prepare.rs`.** Against origin/main (`git diff 2b013f6 fba54fa -- crates/gotoes/src/prepare.rs`), the only differences are A8's:
  - the `encode` module;
  - `prepare_at` made `pub(crate)` and bounded by `EncodePayload`;
  - the payload read through `written_references`, `encode_with` and `schema_type`.

  E2b's `BatchContext` is kept: `prepare_at` reads the default owner, the time and the markers from it (`batch.default_owner()`, `batch.now()`, `batch.markers()`), in Go's order as before. The public `PreparedEvent::prepare` keeps E2b's signature, `P: Payload` and `&mut BatchContext<'_, S>`.
- **`EventBatch::prepare`** (`crates/gotoes/src/batch.rs:121-145`) now takes `batch: &'a mut BatchContext<'_, S>` in place of the three arguments. It still prepares one event per advance and ends after a refusal, so both earlier findings stay resolved.
- **The back-off.** `BackoffOptions::backoff` is unchanged from 6d59a54.
- **Tests.** The tests follow with the same assertions: `batch/tests.rs`, `store/tests.rs` and `tests/public_api_store.rs`. The marker-draw test still shows that the third event is not prepared before it is asked for.
- **Rows.**
  - The row at `MAPPING.md:144` gives the signature the code has.
  - `public-surface.txt` matches.
  - `TIDY.md` "2026-12-05, slice A8" item 7 is marked done and says what was done.
  - The other A8 rows are as at 6d59a54.
  - The MAPPING and TIDY merge kept origin/main's rows and A8's section side by side, with nothing dropped.
- **Public items.** No public item was added outside the rows: `BatchContext` is E2b's, in its own approved row.

## Earlier findings

1. **The back-off cap:** resolved at 6d59a54, unchanged here.
2. **`EventBatch::prepare` preparing the whole batch at once:** resolved at 6d59a54, kept through the merge with the `BatchContext` argument.

## Findings

None.
