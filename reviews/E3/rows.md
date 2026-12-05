Commit: 0b53de174937f089dab21006fba774a1e77fb299
Verdict: pass

Confirm pass of slice E3's rows (founder decision 24). I read
`git diff d4ad068 0b53de1` (`MAPPING.md`, and `TIDY.md`'s new section
"2026-12-05, slice E3", items 1 to 6). The Go reference is `/home/user/gotoes`
at d9c89c7. No code is built for the rows, so `scripts/check` was not run.

## Round 2 (0b53de1): the round 1 findings, checked

1. **Resolved.**
   - The `QueryStream` row now follows Go:
     - a refusal is every item (`stream.ErrorStream`);
     - a row that does not scan is returned after the events before it,
       and then on every poll (`orderedReader.failure`);
     - any other failure is returned once, and the next poll reads again
       from where the read was (`ordered_reader.go:77-79,203-266`).
   - The live refusal is every item.
   - A failed boundary read is the stream's refusal, as
     `store.go:208-211` has it.
   - `ReadError` is `Clone`, so that one can be returned again.
   - The convention is left to `TIDY.md` M2 item 1.
2. **Resolved.** The snapshot stream's states carry no position, as slice
   A8's row and `snapshot_append.go:71` have it.
3. **Resolved.**
   - Each attempt runs the append statement once, as
     `appendBatchStatement` does, without `add_event`'s retry.
   - A failed read is `SnapshotError::Store(Error::Read(..))`.
4. **Answered and sent to the founder** (`TIDY.md` E3 item 1). The reason
   holds:
   - a stream is `'static`, so it can outlive a move of the store into
     `with_clock`, which changes the store's type;
   - with one `Arc`, that step could not take the parts back.
   The bounds stay until the founder decides.
5. **Resolved.** The E2c rows and the `EventStore` row make `add_event` and
   `add_event_batch` crate-private. The trait is the one public path.
6. **Resolved in part.** `#[must_use]` and `FusedStream` are added. See the
   note below.
7. **Resolved.** `Error::NotSupported { operation: &'static str }`, kind
   `NotSupported`, as the memory store's, for a `Start` or `Delivery` this
   store does not know.
8. **Recorded for the founder** (`TIDY.md` E3 item 2, with E4 item 3). That
   entry covers what a dropped read, fill or wait leaves on the pooled
   connection, and that the read's waits are bounded only by the caller.
   - The `wait_for_sequence` row now says that the deadline is checked
     between checks.
   - The `context_error` test row now states what it checks.
9. **Resolved.** `TIDY.md` has the section "2026-12-05, slice E3".
10. **Resolved.** `FillRefusal` and `CheckpointRefusal`.
11. **Resolved with a reason.** Slice E4's tests use two time sources on one
    store. The section's paragraph and `TIDY.md` E2c item 11 both state it.
12. **Resolved.** `ReadQuery<'a>` has typed fields and `batched` returns
    `(String, QueryArgs)`. `after` and `to_seq` are `i64`, with the reason
    stated: the reader's position is 0 before the first event.

## Note (does not block)

- **The `QueryStream` row does not say when `FusedStream::is_terminated` is
  true.**
  - The memory store's row states it.
  - Given finding 1's rules, it should be true only after a historical
    stream has ended: after its last event, or at once for `Start::Now`.
  - It should never be true for a stream that repeats a refusal or a scan
    failure.
  - Worth stating in the row when the code is written. The cold review will
    check it on the built code.

## Round 1 (d4ad068): fail, 12 findings

1. Errors ended the stream. Go returns only a scan failure again, retries
   after any other error, and repeats refusals. The row also described Go
   wrongly.
2. The snapshot stream carried positions, against slice A8's row and Go.
3. "Appends as `add_event` does" was wrong: Go runs one statement per
   attempt.
4. The `S: Clone` and `C: Clone` bounds on the trait impls.
5. Public inherent `add_event` and `add_event_batch` beside the trait.
6. `QueryStream` had no `#[must_use]` and no `FusedStream`.
7. Nothing said what happens to an unknown `Start` or `Delivery`; there was
   no `NotSupported` variant.
8. A dropped read or fill, and its connection, were not stated; nor was the
   bound of the read's waits or `wait_for_sequence`'s deadline wording.
9. The rows cited a `TIDY.md` section that did not exist.
10. `RefusedFill` and `RefusedCheckpoint` did not follow the crate's names.
11. The `now` argument was kept, against `TIDY.md` E2c item 11.
12. `ReadQuery::batched` had no return type, and the field types were not
    given.
