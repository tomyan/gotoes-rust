Commit: 0ea0c80cd42ad2c727f0913a0fc2db6f7fef1751
Verdict: pass

Second confirm pass of the rows-first review (founder decision 24) of slice B2. The rows were first reviewed at c4992f3 and then at c2ae08d; this pass reviews 0ea0c80 (`git diff c2ae08d 0ea0c80 -- MAPPING.md`). Go at d9c89c7. Read from commits only. Only documents change, so `scripts/check full` was not run.

## Findings of the first review (c4992f3)

1. **`gotoes_memorystore::Error`'s row not changed.** Resolved at c2ae08d, and still resolved.
2. **What `gotoes-client` gives from `detail()` was left open.** Resolved at c2ae08d. The choice that differs from Go is `TIDY.md` "2026-12-05, slice B2" item 1, for the founder.
3. **The `held_store_error` row overstated its effect.** Resolved at c2ae08d.
4. **Stale sentences in changed rows.** Resolved at c2ae08d.

## Findings of the first confirm pass (c2ae08d)

1. **`Refusal::existing_seq` would lose the sequence of a conflict with a reason that is not one of Go's two.** Resolved.
   - The `gotoes_client::Refusal` row (`MAPPING.md` line 878) now lists `existing_seq` among the methods `Refusal` implements itself.
   - It says the method is read from the body, so a conflict whose reason is not one of Go's two still gives its sequence. That matches today's `crates/gotoes-client/src/refusal.rs:97-103` and Go's `internal/eventclient/client.go:94-98`.
   - Only `conflict_reason` now follows from `detail()`, and it is `None` for a reason that is not one of Go's two. The row no longer contradicts itself.
2. **The memory store's row described the reshaped variants' texts and fields as its own.** Resolved.
   - Row 219's "The others" list now holds only the texts of the variants the store still writes itself.
   - The `seq` and `highest` sentence names them as the held types' fields, and points to area A's rows for their texts.
   - The new text for `NotSupported`, operation `this start` or `this delivery`, matches the store's current operations (`crates/gotoes-memorystore/src/selection.rs:60-61`, `query.rs:32-33`, `error.rs:116`), so B2 keeps the behaviour the row already described.

## New findings

None. The two changed rows add no public item, and every other statement in them is unchanged from c2ae08d.
