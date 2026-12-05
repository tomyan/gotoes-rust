Commit: c2ae08db5cb5922b77ffe790ec16ea2d4b33a0e2
Verdict: fail

Confirm pass of the rows-first review (founder decision 24) of slice B2. The rows were first reviewed at c4992f3; this pass reviews c2ae08d (`git diff c4992f3 c2ae08d -- MAPPING.md TIDY.md`). Go at d9c89c7. Only documents change, so `scripts/check full` was not run.

## Earlier findings

1. **`gotoes_memorystore::Error`'s row not changed.** Resolved. Row 219 now lists `EventAlreadyExists(gotoes::EventAlreadyExists)`, `IdempotencyConflict(..)`, `EventNotFound(..)`, `SequenceNotCommitted(..)` and `NotSupported(gotoes::NotSupported)`, with no `From` and the reason given. Line 83 says which types hold the `gotoes` types after B2, and that `gotoes_postgres::Error` does not, with `TIDY.md` "2026-12-05, slice B2" item 2 for E3. The row's text still has a stale part (new finding 2).
2. **What `gotoes-client` gives from `detail()` was left open.** Resolved, except for one regression (new finding 1).
   - The `Refusal` row (878) says which `gotoes` type each kind builds, that 0 becomes `None` where the type holds `Option<Seq>`, and that a value the type cannot hold gives no `detail`.
   - The choice that differs from Go goes to the founder (`TIDY.md` "2026-12-05, slice B2" item 1, which names Go's `internal/eventclient/client.go:94-98`).
   - `conflict_reason` (B1 item 12) and `batch_position` are named.
   - The `UnsupportedQuery` row (900) gives `detail()` as a `gotoes::NotSupported` it holds, whose `Display` is the held type's.
   - The `detail` row now says an error of one of the seven kinds can give `None`, and names which ones.
3. **The `held_store_error` row overstated its effect.** Resolved. The claim is limited to wrappers that give the method. `gotoes_postgres::Error`, `FoldError`, `WriteError` and `FastLoadError` are named, with what follows: a server over them answers the four kinds `internal`. `TIDY.md` "2026-12-05, slice B2" items 2 and 3 cover them, and the `detail` row refers to them.
4. **Stale sentences in changed rows.** Resolved. The `StoreError` row (81) now says the data is read through `detail()`. The `conflict_reason` row (177) says it is provided from `detail`, that B2's `detail` replaced B1's one-accessor-per-detail rule, and that no error of the crates B2 changes writes it.

## New findings

1. **`Refusal::existing_seq` would lose the sequence of an `idempotency_conflict` whose reason is not one of Go's two (item 1; item 7).**
   - Row: `gotoes_client::Refusal`, `MAPPING.md` line 878. It says both that `existing_seq` "is the `sequence` of `event_already_exists` and `idempotency_conflict` when it is 1 or above", and that "`existing_seq` and `conflict_reason` follow from `detail()`".
   - The same row says an `idempotency_conflict` whose reason is not one of Go's two gives no `detail`. If `existing_seq` follows from `detail()`, that body's sequence is lost: `existing_seq` returns `None` for a sequence of 7, where today's `Refusal::existing_seq` (`crates/gotoes-client/src/refusal.rs:97-103`) returns `Some(7)`.
   - Go's client puts the sequence on its error whatever the reason (`internal/eventclient/client.go:94-98`). Code generic over a store reads that sequence through the interface (`workflows/append_result.go:30-34`).
   - So the row contradicts itself, and the second reading changes behaviour already shipped that matches Go. `TIDY.md` "2026-12-05, slice B2" item 1 does not list this effect among the consequences it puts to the founder.
   - Change: keep `Refusal`'s own `existing_seq`, read from the body as now, and say so in the row. Or, if the founder's item 1 is meant to cover it, state the effect in that item and in the row.
2. **The memory store's row still describes the five reshaped variants as its own texts and fields (item 7).**
   - Row: `gotoes_memorystore::Error`, `MAPPING.md` line 219. It says "The texts of those five are Go's, written once in `gotoes`. The others give Go's texts ...". The list after "The others" includes `event already exists at sequence N`, `idempotency key conflicts with event at sequence N: REASON`, `event with sequence N not found` and the `SequenceNotCommitted` text, which are the five held types' texts, not those of the other variants.
   - The sentence "`seq` is `None` for a key repeated within a batch ... and `highest` is `None` when the store has assigned none" refers to fields the variants no longer have. They are the held `gotoes` types' fields.
   - Change: move those four texts and the `seq`/`highest` sentence out of "The others" (they are stated in area A's B2 rows), or say they are the held types'.

## Checked and not found

- **Idiom of the changed rows.** `Refusal` building the `gotoes` types when it is made, so that `detail()` can lend them, keeps its fields private and adds no public item. `UnsupportedQuery` holding a `gotoes::NotSupported` likewise adds no public item.
- **No `From` on the memory store's five variants.** The reason given (only the store makes them) holds.
- **`gotoes_client::Error` row's addition of `held_store_error`.** Consistent with the area A row.
- **`TIDY.md` "2026-12-05, slice B2".** Items 1 to 3 state accurately what the rows leave to later slices and to the founder, except for the omission in new finding 1.
