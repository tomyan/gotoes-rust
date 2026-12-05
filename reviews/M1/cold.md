Commit: ae93b3a613e42ca6cbd2045d850bba34a7ef1504
Verdict: fail

This is the confirm pass of the cold review of slice M1, on the merge of origin/main (2b013f6: slices E2b and I7, and founder decision 48) into the slice. The pass at 9f51a75982ba8f07deee78a7fb599e6934914c16 had no findings, and its verdict was pass. This pass checks two things:
- the memory store's diff, `git diff 9f51a75 ae93b3a -- crates/gotoes-memorystore`;
- whether the slice's `MAPPING.md` rows and its `TIDY.md` section still hold against what main now holds.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

## The memory store's diff: correct

- **`append.rs:103-106`.** The append now builds one `gotoes::BatchContext::new(DEFAULT_OWNER, batch.now, self.markers())` per batch and calls `PreparedEvent::prepare(position, params, &mut context)`. `BatchContext::new` (`crates/gotoes/src/prepare/context.rs:54-61`) holds the same three values that were passed before: the default owner, the time, and the markers wrapped in `SeqRefMarkers::new`. It is still made once per batch, so the markers' state still spans the batch. The behaviour does not change, and the `AddEventBatch` row's description ("`PreparedEvent::prepare` with the default owner `default`, the time read once for the batch ..., and the store's marker source") is still true.
- **`append.rs:225`.** It now uses `ErasureConfig::at(expires_at)`, which is `ErasureConfig { expires_at: Some(expires_at) }` (`crates/gotoes/src/event.rs:237-241`). The same value is built.
- **The tests.** The same substitution is made in five test files and nothing else changes. No assertion is removed or loosened.

## Findings

The merge brings in founder decision 48 (`PLAN.md`, section 10). It accepts slice A8's shape of the store traits, including "`EventBatch` holding events of different payload types" and "erasure taking an `EraseScope`". The rows behind that shape are on `origin/slice-A8` and not yet on main. Two of slice M1's statements describe questions that decision 48 has now settled. Both are statements about the plan, not the code.

1. **The batch row says the founder has not yet answered whether a batch can mix payload types; decision 48 has answered it.**
   - In `MAPPING.md:136`, the `Store.AddEventBatch` row says: "The signature is provisional until the founder answers that item: the form chosen there (for example decision 45's constructor for an encoded payload) may replace `P`."
   - `TIDY.md`, "2026-12-05, slice M1", item 1 is still an open question for the founder ("Founder, with slice A8").
   - Decision 48 answered it: a batch is `EventBatch` and holds events of different payload types. On `origin/slice-A8` that type is `gotoes::EventBatch`, with `push<P: Payload + Send + 'static>`, and `EventStore::add_event_batch` takes it.
   - The row and the item should say the question is decided, that `add_event_batch` will take `EventBatch` once slice A8's `gotoes` code is merged, and which slice makes the change. Until then they state something that is no longer true.

2. **The plan for `AggregateScope` contradicts decision 48.**
   - In `MAPPING.md:141`, the `AggregateScope` row says it "belongs in `gotoes` with the erasure rules ..., where `gotoes-postgres`'s `erase_aggregate_statement` can take it too".
   - `TIDY.md` item 2 asks to "Move them to `gotoes`, with `EraseScopeError` and `AggregateScope` public there (and `erase_aggregate_statement` taking `AggregateScope`)".
   - Decision 48 accepted the opposite: "erasure taking an `EraseScope`". On `origin/slice-A8`, `gotoes::EraseScope` is an owned type with private fields and a checked constructor, `EraseScope::new(...) -> Result<Self, EraseScopeError>`, and `gotoes::EraseScopeError`'s variants are named `Owner`, `Namespace`, `AggregateType` and `AggregateId`.
   - So the memory store's public `AggregateScope` and its `EraseScopeError` (`OwnerRequired`, ...) are not what will move to `gotoes`. They will be replaced. The memory store's `EraseScopeError` and A8's `gotoes::EraseScopeError` are two public types of one name with different variant names.
   - The row and the item should say that decision 48 settles the erasure argument as `gotoes::EraseScope`. They should also say that `erase_aggregate_events`, `AggregateScope` and the crate's `EraseScopeError` will change to it, and in which slice.
   - The public items themselves stay as their approved rows describe. What is untrue is the stated plan for them.

## Rows that still hold

- **Unchanged by the merge.** Every other row of "Store core (slice M1)" names items that the merge does not change: the `MemoryStore` row, `query_events`, `event_by_seq`, `erase_expired_events`, `EraseScopeError`'s texts, and `Error` with its texts and kinds. The opening paragraph's "the store traits, which slice A8 is writing in `gotoes`" is still true on main, where slice A8's code is not yet merged.
- **The test rows.** None of the merge's changes touch them.

## Note (no change asked)

- **The interval tests depend on timing.** This note stands from the earlier passes. The interval tests (`query/start_tests.rs`) use Go's 100 ms window after a 150 ms sleep.
