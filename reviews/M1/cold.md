Commit: 352e30c04e0d21066bae8c9ab7d5f6067c89e23b
Verdict: pass

This is the confirm pass of the cold review of slice M1, on 352e30c. The pass on the merge ae93b3a613e42ca6cbd2045d850bba34a7ef1504 failed on two findings, both about plan statements that founder decision 48 had made untrue. This pass checks them against `git diff ae93b3a 352e30c`. That diff changes `MAPPING.md`, `TIDY.md`, two test files and `reviews/M1`, and no library code.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

## Earlier findings

1. **Mixed-type batches: fixed.**
   - The `AddEventBatch` row (`MAPPING.md`, "Store core (slice M1)") no longer says the signature waits for the founder. It now says that decision 48 answers `TIDY.md` item 1: the traits' `add_event_batch` takes `gotoes::EventBatch`, which holds events of different payload types. It also says the slice that implements the traits on this store changes the method to take it.
   - `TIDY.md` "2026-12-05, slice M1" item 1 is marked answered, with the same text.
   - Both agree with decision 48 (`PLAN.md`, section 10) and with slice A8's `EventBatch` row on `origin/slice-A8`.

2. **The erasure scope: fixed.**
   - The `AggregateScope` row and the `EraseScopeError` row now say that decision 48 chose `gotoes::EraseScope` and `gotoes::EraseScopeError`. The `EraseScopeError` row gives the variants `Owner`, `Namespace`, `AggregateType` and `AggregateId`, as slice A8's row has them. Both rows say the slice that implements the traits on this store replaces the memory store's types.
   - `TIDY.md` item 2 is marked partly answered. It says the types are "replaced, not moved". It keeps the part still open: the margin and `erasable_before`, which still have two copies. The plan for `erase_aggregate_statement` to take `AggregateScope` is gone.
   - The public items still match their rows, and those rows now state the plan correctly.

## New tests

- **`append/seq_ref_tests.rs:376-401`.** A marker source that always gives one value is refused at the second reference in a batch, with `PrepareCause::MarkerSource`, at position 2, and nothing is stored. Go's `SeqRefMarkers.Next` keeps the markers used in the batch and refuses a repeat (`internal/store/seq_ref_markers.go:59-89`). Since `BatchContext` is made once per batch (`append.rs:103`), the refusal spans the batch as in Go.
- **`append/tests.rs:301-335`.** Each event appended without an ID is given a ULID whose time is the append's `created` time, to the millisecond. The two IDs differ. This is what `PreparedEvent::prepare` does with the batch's time (approved in `gotoes`), and the memory store passes that time as `created`.

Neither test loosens an earlier one.

No new findings.

## Note (no change asked)

- **The interval tests depend on timing.** This note stands from the earlier passes. The interval tests (`query/start_tests.rs`) use Go's 100 ms window after a 150 ms sleep.
