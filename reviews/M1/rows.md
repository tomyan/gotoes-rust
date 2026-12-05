Commit: 0c77c2be7a12bba42bba615f01c079942ab3749a
Verdict: pass

Confirm pass of the rows review (founder decision 24) of slice M1. The first round failed f366147962d8327596124c081f916154ac76c1f6 with ten findings. This pass checks each finding against 0c77c2be (`git diff f366147 0c77c2b -- MAPPING.md TIDY.md`). The diff changes only the section "Store core (slice M1)" (`MAPPING.md:125-162`) and `TIDY.md` "2026-12-05, slice M1". No code was reviewed. The uncommitted crate under `crates/gotoes-memorystore` and `Cargo.lock` were not looked at, and the gate was not run.

## Earlier findings

1. **A start or delivery the store does not know: fixed.** The query row now states that `Start` and `Delivery` are `#[non_exhaustive]`, and that a start or delivery this store does not know is refused with `Error::NotSupported` and not read as another. `Error` gains `NotSupported { operation: &'static str }`. Its text is Go's `ErrNotSupported` (`OPERATION is not supported`, `errors.go:126-132`) and its kind is `NotSupported`.
2. **One payload type per batch: answered, and with the founder.** The batch row now says the signature is provisional until the founder answers `TIDY.md` item 1, and that the form chosen there may replace `P` (decision 45's constructor is named). That is the right route for a difference from Go that this slice cannot remove without changing `gotoes`.
3. **The iterator under the write lock: fixed.** The batch row states that the iterator is collected before the lock is taken, as Go's batch is a slice built before its append locks, so an iterator that reads the store does not run under the lock.
4. **"Never waits": fixed.** The `MemoryStore` row now names the one wait, for the lock. It states what bounds it: the holder does only work in memory, with no input or output, no `await`, and no call into the caller's code but a payload's `Serialize`. It states that the wait has no deadline of its own, and what it costs on a Tokio worker thread. Go's `mu` has no deadline either. The statement is now true.
5. **Four `&str`: fixed.** `erase_aggregate_events(&self, scope: AggregateScope<'_>)`. The new row `AggregateScope<'a> { owner, namespace, aggregate_type, aggregate_id }` is borrowed and exhaustive, with the reason in its row as decision 19 asks: a plain value, and the erasure reads nothing else. It cites finding A-7. `TIDY.md` item 2 now moves it to `gotoes` with the erasure rules.
6. **`EraseScopeError` names: fixed.** The variants are now `OwnerRequired`, `NamespaceRequired`, `AggregateTypeRequired` and `AggregateIdRequired`, matching `PrepareCause::AggregateTypeRequired`.
7. **`get_` prefix: fixed.** The method is now `event_by_seq`. `TIDY.md` item 8 asks slice A8 to settle the names for every store, with the traits' names winning.
8. **Test mapping: fixed.**
   - The historical filter contract is in the ported row, against `golden/filter_contract.json`.
   - `TestHistoricalStream_GetChannel` and `read_bench_test.go` have a row, with the stream type of slice A8.
   - `TestLiveStream_GetChannel`, `TestLiveStream_GetChannelWithOptions`, `TestBehindConsumerContract` and the streamed filter contract are named among the live tests.
   - The two live-query refusals (`at_least_sequence_test.go:90`, `from_primary_test.go:38`) are now "no Rust form", with the reason: `at_least` and `from_primary` are fields of `Delivery::Historical`.
   - I checked the list of `func Test` in `memorystore/*_test.go` again. Every test is now in a row.
9. **The `append_cost_test.go` reason: fixed.** It now says a growing `Vec` or `HashMap` moves what it holds, so the cost is constant amortised, as Go's `append` and map insert are. It also says the Rust test harness has no allocation count. Both statements are true.
10. **`Display` with `source()`: sent to the founder.** This is `TIDY.md` item 7. The `Error` row states that a `SeqRef` report prints the reference's text twice when it walks `source()`, as `PrepareError` does. That is a true statement of the current shape, and the project-wide rule is now an open question with an owner.

## New items in this commit

- **`PatchedData { position, detail: String }`** holds the check's text instead of `Arc<serde_json::Error>`, so `Error` derives `PartialEq, Eq` and has no hand-written equality. The row says so and states the text. With no `source()`, nothing is printed twice. Acceptable.
- **`SequencesExhausted`.** An append that would need a sequence above `i64::MAX` is refused, with the text `the store has assigned every sequence up to 9223372036854775807` and kind `Other`. Go's `nextSeq + int64(i)` (`memorystore/append.go:68`) would wrap. Rust has no other choice short of a panic, because `Seq` cannot hold the value, and the row states that this has no Go form. See the note below.
- **`AggregateScope`.** Reviewed under finding 5 above. No further point.

## Notes (no change asked)

- **`NotSupported`'s `OPERATION` text is not stated.** The row does not say what `operation` holds for an unknown start or delivery. No variant can reach it today (every current `Start` and `Delivery` variant is handled), so no test can show the text. The code should say what it writes, and the cold review will check that.
- **`SequencesExhausted` and Go.** Go's overflow is a Go finding of the kind `PLAN.md` section 10 reports to Go ("Reported to Go as a finding"). The row records the difference, but `TIDY.md` has no item sending it to Go. It is unreachable in practice: 2^63 appends.
- **The owners in the `TIDY.md` section's opening sentence.** It still lists only items 1-5 by owner. Items 7 and 8 name their owners in their own text, and item 6 says "Lead" inline. Nothing is wrong, but the sentence is now incomplete.
- The notes of the first round about the clock read once per call and the ULID time taken from the batch's time still stand. Both are stated or follow from approved rows.
