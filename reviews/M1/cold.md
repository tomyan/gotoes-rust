Commit: f365067235189ae5ce45b1a3e6c00ea81936fd75
Verdict: pass

This is the confirm pass of the cold review of slice M1. The first round failed a5995525df700b938b8bbc894e0ab73cc0495539 on one finding; that report is committed at cc6738f. This pass checks the finding and the first round's observations against f365067 (`git diff a599552 f365067`). It also reads the other changes in that diff: the new and changed tests, and the `MAPPING.md` test rows.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

## Earlier finding

1. **`add_event` checked for a free sequence before preparing: fixed.**
   - **The code.** `crates/gotoes-memorystore/src/append.rs:58-63` now calls `append_locked` on `[params]` and returns the first sequence of the result. It no longer calls `next_seq` itself. So preparation and the key comparison come before any sequence is given, as in Go's `appendBatchLocked` (`memorystore/append.go:53-71`). `add_event` is now a batch of one, as the `MAPPING.md` row and its doc say.
   - **The fallback.** When the result is empty, `add_event` returns `SequencesExhausted`. That cannot happen: a batch of one either fails or is stored with one sequence. The comment says this.
   - **The docs.** The `add_event_batch` doc (`append.rs:82-84`) now says `SequencesExhausted` is returned only for an event that is to be stored, after it is prepared and its key is not refused. The `Error` row of `MAPPING.md` says the same. Both statements are true.
   - **The tests.** Both are in `append/tests.rs:268-306`:
     - an identical retry at the limit gets `EventAlreadyExists { seq: Some(..) }`, alone and in a batch;
     - an event that fails preparation at the limit gets the preparation error.

## Earlier observations

- **Crate purpose: resolved.** `lib.rs:1-2` and the `MemoryStore` doc (`store.rs:14`) now say "for tests and development", as `Cargo.toml` and Go do.
- **`NotSupported`'s texts: resolved.** The variant's doc and its field doc (`error.rs:100-104`) now name the two values the code writes, `this start` and `this delivery`.
- **Poisoned lock: resolved.** The comment on `read` (`store.rs:108-111`) now names erasure as well as the append's commit. Neither can panic part way.

## Other changes in this diff

- **The lifecycle contract's unstarted-store cases** (`query/tests.rs:292-352`).
  - Every one of Go's live selectors (`internal/testutil/store_lifecycle_contract.go:46-57`) is refused with `StoreNotStarted`, plus `Interval`, which Rust has as a separate start.
  - Appends and historical reads work on a store that is not started.
  - The `MAPPING.md` row now lists these cases. It states that the case with invalid live options has no form, because `Start` holds one selector.
- **The random sequence-reference batch** (`append/random_seq_ref_tests.rs`).
  - It now follows Go's contract case: random markers from a seeded source, and Go's payload shape and generator.
  - It is seeded from the clock, as Go's `seededRandom` is, and the seed is in every failure message.
- **The new sequence-reference test** (`seq_ref_tests.rs:310-341`). It checks that a repeated stored key is compared on the patched data (`append.go:332-336`). The expected result is right: the retry's reference is patched to sequence 4, and the stored event holds 1.
- **The idempotency test.** It now writes its payloads as raw JSON text, so a reordered and respelled retry really reaches the comparison as different bytes.
- **The start tests with a filter** (`query/start_tests.rs:213-282`). Each expected result agrees with Go's `eventMatchesRange`, `MatchesFilters` and the `LatestN` cut (`store.go:120-125, 194-205`).
- **`MAPPING.md`.** The test rows (`errors_classify_test.go`, the lifecycle contract, the `AppendEventFromSnapshot` cases of the reserved-key contract) now say where each case goes. The public rows did not change, apart from the `SequencesExhausted` sentence covered above.

No new findings.

## Note (no change asked)

- **The interval tests depend on timing.** They (`query/start_tests.rs:147-150, 261-265`) use Go's 100 ms window after a 150 ms sleep. On a heavily loaded machine, more than 100 ms could pass between the last append and the read, and the "inside" event would then be left out. This is the window Go's contract uses, so it is not a finding.
