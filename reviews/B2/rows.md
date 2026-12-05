Commit: c4992f30f32186b6d551924e8840da14736f4992
Verdict: fail

Rows-first review (founder decision 24) of slice B2: the rows c4992f3 adds or changes in `MAPPING.md` against base 758acdb. Go at d9c89c7. Only `MAPPING.md` changes in this commit, so `scripts/check full` has no code to judge here and was not run.

## Findings

1. **`gotoes_memorystore::Error`'s row is not changed, but the new rows change that type's public variants (item 3).**
   Rows changed: "the error types of `errors.go`" (line 83), and `held_store_error` (line 196), which says `gotoes_memorystore::Error`'s variants "hold a `gotoes` error type". To hold `gotoes::EventAlreadyExists`, `IdempotencyConflict`, `EventNotFound`, `SequenceNotCommitted` and `NotSupported`, the struct variants `EventAlreadyExists { seq }`, `IdempotencyConflict { seq, reason }`, `EventNotFound { seq }`, `SequenceNotCommitted { wanted, highest }` and `NotSupported { operation: &'static str }` must become tuple variants. `NotSupported` also goes from `&'static str` to `String`. The `gotoes_memorystore::Error` row (line 219) still lists the old struct variants, and so does its sentence on `existing_seq`. Code built to these rows would either break that approved shape or leave the memory store writing Go's texts itself, which is what finding 99 asks to stop.
   Also, line 83 says slice B2 "adds one public type per Go error type in `gotoes`, which each store's error holds in a variant". `gotoes_postgres::Error`'s rows (lines 731-732) keep `EventAlreadyExists { seq }` and `IdempotencyConflict { seq, reason }`, and the "kept" row says this slice does not change `gotoes-postgres`.
   Change: rewrite row 219 with the new variants (and say whether they get `From`). Make line 83 say which stores hold the types after B2 and where `gotoes-postgres`'s change is recorded.

2. **What `gotoes-client` gives from `detail` is left open, and the new types cannot hold every body the client accepts (items 2 and 5).**
   - Rows changed: `detail` (line 194), `held_store_error` (line 196), `NotSupported` (line 190), `batch_position` (line 178).
   - The `held_store_error` row says `gotoes_client::Error` passes through its held error, which for a refusal is `Refusal`. The `NotSupported` row says "the client reads the operation from an error body". So `Refusal` has to give `detail()`.
   - No row says that it does, or how. `Refusal` holds a `gotoes_protocol::ErrorBody` (line 878), so before it can lend out a `&gotoes::IdempotencyConflict` it has to have built one.
   - The body cannot always fill these types:
     - Decision 32 keeps the body's `sequence`, `wanted`, `highest` and `reached` as `i64`, and says the client accepts every body the protocol allows.
     - `idempotency_conflict`'s `reason` is `WireName<IdempotencyConflictReason>`, any text, which "a client must not refuse" (`gotoes-protocol/src/error_body/kind.rs:50-52`).
     - The new types hold `Seq`, `Option<Seq>` and the two-value reason enum.
     - So for an `event_not_found` with `sequence` 0, a `replica_behind` with a negative `reached`, or a conflict with an unknown reason, the slice would decide on its own what to do: give no `detail`, or map the value to `None`.
   - Go does not refuse these: `internal/eventclient/client.go:94-98` builds `ErrIdempotencyConflict{Sequence, Reason: errResp.Reason}` from whatever text the body has.
   - `Refusal::conflict_reason`, which `TIDY.md` "2026-12-05, slice B1" item 12 gives to the next slice that changes `gotoes-client`, is still not named. The `batch_position` row now names `Refusal`'s position but not its reason, so a server over a client store would still answer a conflict `internal`.
   - `gotoes_client::UnsupportedQuery` (line 900) maps Go's `ErrNotSupported` "as `eventclient` returns it" and has kind `NotSupported`. It holds no `gotoes::NotSupported`, so its `detail()` is `None`, where Go's `errors.As(err, &ErrNotSupported{})` succeeds (`internal/eventclient/client.go:120-137`). The `detail` row says `None` is for "an error that is none of the seven and holds none, a sentinel kind among them", which suggests every typed kind has a detail. This one does not, and the row does not say so.
   - Change: add the `Refusal` and `UnsupportedQuery` parts to the rows: which variant `detail()` gives for each kind, and what is given for a body value the type cannot hold. Where that is not Go's behaviour, put it to the founder rather than settle it in the slice. Name `Refusal`'s `conflict_reason` (or its `detail`) as B1 item 12 asks.

3. **The `held_store_error` row claims more than the slice delivers (item 7).**
   Row: `held_store_error` (line 196), "a forgotten accessor can no longer return `None` while the held error has a value". In this slice that is not true for `gotoes-projection`'s `FoldError`, `WriteError` and `FastLoadError` (`fold/error.rs:76-116`, `writer/error.rs:55-80`, `loader/error.rs:56-82`), or for `gotoes_postgres::Error`. Each overrides `existing_seq`, `conflict_reason` and/or `batch_position` itself and does not give `held_store_error`. So their `detail()` is the provided `None` while the store error they hold has a detail.
   This is the silent miss finding 98 describes, now for `detail`. The "kept" row (line 195) says those overrides keep working. It does not say that `detail`, and through it every typed kind's data, is lost through those wrappers.
   Change: limit the claim to the types that give `held_store_error`, and name the four that do not, with `detail()` `None` until the `TIDY.md` entry is done. Or bring the three `gotoes-projection` wrappers into the slice.

4. **Changed rows keep sentences the new design contradicts (item 7).**
   - `conflict_reason` row (line 177) keeps "one accessor per detail, as `existing_seq`, because each detail belongs to some kinds only". The new `detail` row says the opposite: "One accessor for all of Go's typed data, in place of one per field". It also keeps "`gotoes_memorystore::Error` does" and "The errors that hold another `StoreError` ... pass this through too: `BackoffError::Stream`, `SnapshotError::Store`". After B2 none of these writes `conflict_reason`.
   - `StoreError` trait row (line 81) keeps "Go's functions also return the error's data, which a caller reads from the concrete error". After B2 the data is read through `detail()`.
   Change: rewrite these sentences to say what B2's design does, instead of adding a "Slice B2:" sentence after text that is no longer true.

## Checked and not found

- **`StoreErrorDetail<'a>` with one `detail()` accessor.** A borrowed view enum, `Copy`, `#[non_exhaustive]`, and dyn-compatible. It is a sound Rust form of `errors.As` over a closed set of types, because the stores hold the types by value. An owned return would clone strings to no purpose. Using `source()`/`downcast_ref` instead is correctly ruled out: decision 43's transparent wrappers do not return the held error from `source()`. No clearly better shape exists. Finding 2 is a gap in the rows, not in this shape.
- **`held_store_error(&self) -> Option<&dyn StoreError>`, provided as `None`, with `kind` kept required.** Idiomatic. The name is not stutter: inherent `held()` methods already exist on several wrappers and would shadow a trait method named `held` at call sites.
- **The seven struct types** (public fields, `#[non_exhaustive]`, `new` taking every field, `const fn` where every argument is `Copy`; derives `Debug, Clone, PartialEq, Eq`; `Display`, `Error` and `StoreError`; not `Copy`):
  - Consistent with decision 19.
  - The names drop Go's `Err`/`Error` affixes, as the crate's earlier `SeqOutOfRange`, `ZeroBackoff`, `EmptyScope` and `EmptyOwner` do. No name clashes with an existing `gotoes` item.
  - `Option<Seq>` where Go uses 0 for "none" follows decision 25. Each `Display` matches Go's format string in `errors.go`, with 0 written for `None`.
  - `EventNotFound.seq: Seq` and `ReplicaBehind.wanted` / `SequenceNotCommitted.wanted: Seq` hold for every Rust store. `AtLeastTarget` (`internal/store/query_options.go:72-81`) gives a target that reaches the error only when it is above `highest` (at least 0), or above a replica's watermark. That holds except for the client body case in finding 2.
- **`EventMetadata::new` with four arguments, plus `with_origin`.** Matches decision 50. `Origin` derives `Default` (`crates/gotoes/src/event.rs:160`), whose value (empty actor, no agent) is Go's zero `Origin`. Idiomatic.
- **`batch_position` provided as the held error's, with overrides on `PrepareError`, `BatchSeqRefError` and `gotoes_memorystore::Error::SeqRef`.** Consistent.
