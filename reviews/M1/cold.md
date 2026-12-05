Commit: a5995525df700b938b8bbc894e0ab73cc0495539
Verdict: fail

Cold review of slice M1 (`crates/gotoes-memorystore`, the memory store's core), `git diff 795ec5c a5995525`, against Go `d9c89c7` (`memorystore/store.go`, `append.go`, `latest_schema.go`, `from_now.go`, `erase_aggregate.go`, `erase_expired.go`, `internal/store/erase.go`, `erase_expired.go`, `lifecycle.go`, `errors.go`). The slice commit (5435112) records the Go commit.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

## Findings

1. **`add_event` checks for a free sequence before it prepares or compares the event, so at the limit it is not a batch of one.**
   `crates/gotoes-memorystore/src/append.rs:56-60`:

       let mut state = self.write();
       let seq = next_seq(state.highest, 0)?;
       self.append_locked(&mut state, [params])?;
       Ok(seq)

   `next_seq` runs before `PreparedEvent::prepare` and before the stored-key check in `Batch::accept` (`append.rs:125-140`). When `highest` is `i64::MAX`:
   - an identical retry of a stored event gets `Error::SequencesExhausted` from `add_event`, but `Error::EventAlreadyExists { seq: Some(..) }` from `add_event_batch([params])`, because `accept` returns the duplicate before it calls `next_seq` (`append.rs:130-140`);
   - an event that fails preparation (for example an empty aggregate ID) gets `SequencesExhausted` from `add_event` and `Error::Prepare` from the batch.

   Go's `AddEvent` is `appendBatchLocked` on a batch of one (`memorystore/append.go:14-26`), and Go's loop prepares and compares before it assigns a sequence (`append.go:53-71`). So Go's order is the batch's order. Three statements are untrue at the limit:
   - the `MAPPING.md` row for `Store.AddEvent` says "A batch of one, as in Go";
   - the `add_event` doc says its errors are "As `add_event_batch`" (`append.rs:51-53`);
   - the `add_event_batch` doc says `SequencesExhausted` is returned "when the batch would need a sequence above `i64::MAX`" (`append.rs:80-81`), and a retry needs none.

   The existing test `given_the_highest_sequence_assigned_when_an_event_is_appended_then_it_is_refused_and_nothing_is_stored` (`append/tests.rs:155-166`) sets `highest` the same way. A test written like it, with a stored event and then its identical retry, shows the difference. The fix is to take the sequence from the `Vec` that `append_locked` returns, so `add_event` has no check of its own. In practice no store reaches 2^63 appends, but this changes behaviour against Go and makes three statements untrue, so it fails the slice.

## Observations (no change asked)

- **Crate purpose stated two ways.** `lib.rs:1-2` and the `MemoryStore` doc (`store.rs:14-16`) say the store is "for tests, development, and an application that keeps its events for the life of its process". `Cargo.toml` says "for tests and development". Go's package doc says "primarily intended for testing and development" (`memorystore/store.go:1-2`). The third use is the port's own claim. Consider using Go's wording in all three places.
- **`NotSupported`'s `operation` values.** The rows review asked the code to say what it writes. It writes `"this delivery"` (`query.rs:84-86`) and `"this start"` (`query.rs:142-144`), so the texts are "this delivery is not supported" and "this start is not supported". No current variant reaches either. The field doc ("What is not supported.") does not list the two values. Callers can tell the two apart only by comparing strings. This is acceptable while nothing reaches them.
- **Poisoned lock.** The `read` doc (`store.rs:109-111`) says only "an append changes the state only in its commit". Erasure changes the state too (`erasure.rs:163-174`). Its `retain` closure cannot panic either, so the conclusion holds, but the reason given is incomplete.

## Checked and found to agree with Go

- **Appends** (`append.go:47-96`). The time is read once under the lock. Default owner is `default`. The data is kept both as written and patched, in Go's order. A stored key is compared on the patched data at the stored sequence. A key repeated within the batch is compared as written at no sequence (`seq: None`, Go's 0). The first refusal ends the batch with nothing stored. Sequences follow the highest assigned, with erased events counted. An empty batch returns no sequences. The commit stores keys with the events.
- **Historical query** (`store.go:81-128, 194-205, 262-271`). A live query is refused with `StoreNotStarted` (`lifecycle.go:75-83`). A `Now` start returns nothing, and does so before the uncommitted check. `SequenceNotCommitted` compares against the highest assigned. Expiry, `AfterSeq`, `Time` (inclusive) and `to_seq` are applied, and `LatestN` keeps the last `n`.
- **Latest schema type** (`latest_schema.go:10-59`). The Rust boundary is the last event in range of the schema type that the filter, with its schema types cleared, accepts; the `rev().find` matches Go's forward overwrite. The selection is: at the boundary, or after it and accepted by the filter, or no boundary and accepted by the filter. The refactored `Ordering` match (`latest_schema.rs:62-71`) has the same truth table as Go's `eventMatchesQuery`.
- **`event_by_seq`** (`store.go:131-148`). The binary search is valid because events stay in sequence order through appends and `retain`. An expired event is not found.
- **Erasure** (`erase_aggregate.go`, `erase_expired.go:188-209`, `internal/store/erase.go`, `internal/store/erase_expired.go:22-29`). The scope is checked first, in Go's order and with Go's texts. Matching is exact, and keys are removed with their events. The 5-minute margin is strict ("before"), and the test of the exact margin agrees with it.
- **Error texts and kinds** (`errors.go:77-79, 103-105, 128-139, 166-168`; `lifecycle.go:12`). Each matches.
- **Ported tests.** Every test named in the "ported" row has a `// Go:` comment, apart from the three listed as having no Rust form.
- **Public surface.** It matches the approved rows: `MemoryStore`, `AggregateScope`, `EraseScopeError`, `Error`, and the methods and derives the rows list. The `#[expect(clippy::must_use_candidate)]` on `erase_expired_events` gives a reason that holds.
- **`TIDY.md` "2026-12-05, slice M1".** It records the decisions this slice could not make, including the Go wrap finding (item 9).
