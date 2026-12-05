Commit: 4e7f4ee7737dfa4d1c675a0b880e13ca2df7b8f1
Verdict: fail

Confirm pass of the rows-first review (founder decision 24) of slice B1. The first pass reviewed `0280ac7`. This pass reviews `4e7f4ee`, read from the commit only (`git show 4e7f4ee:MAPPING.md`, `git diff 0280ac7 4e7f4ee -- MAPPING.md TIDY.md`), not the working tree. Line numbers are those of `MAPPING.md` at `4e7f4ee`. `TIDY.md` items are those of "2026-12-05, slice B1".

Where a finding was a choice that the protocol or Go leaves open, this pass checks two things. First, that the row states what it chose. Second, that a `TIDY.md` item gives the choice to the founder with its options, as the slice's brief asks. It does not re-judge the choice.

Of the 20 earlier findings, 18 are resolved and 2 (15 and 16) are resolved in part. The pass adds three new findings. Two of them come from finding 16's fix; the third is a new rounding rule. All three change public behaviour or the truth of an approved row, so the verdict stays fail.

## Earlier findings

1. **Resolved.** An empty `aggregate_type` in a filter. Line 755 now converts any `aggregate_type` that is present to `Some`, the empty type included, citing `filter_match.go:33` and decision 42. The untrue sentence about `with_aggregate_type` is gone.
2. **Resolved.** The single append through `add_event_batch`. Line 356 gives the reason (`add_event` takes only a typed `Payload`) and states the PostgreSQL text difference. `TIDY.md` item 4 gives the founder the options.
3. **Resolved.** `at_least_sequence` of 0 and `to_sequence` of 0 or below. Line 757 now says refusing "is itself a reading" and records it for the founder. `TIDY.md` item 2 gives the options; it is the same question as I1's items 1 and 2.
4. **Resolved.** `latest_n` above 100. Line 756 states that W2's copy of section 6 said 1 to 100, and that the slice accepts any `u32`. `TIDY.md` item 3 records it.
5. **Resolved.** Line feeds in event lines. Line 358 writes each line feed or carriage return of a line as a space. Inside a JSON string such bytes must be escaped, so in valid JSON they can only be white space between tokens, and the value is kept (E5). `TIDY.md` item 10 records it as the lead's choice under E5. That is within E5 as recorded, so I accept it.
6. **Resolved.** `position` on the batch route's 409s. Lines 178 and 359 state that `position` is left out when the store gives none. `TIDY.md` item 5 gives the options and puts the question to the protocol.
7. **Resolved.** 404 for a known path with another method. Line 359 cites `TIDY.md` item 7, which gives the options.
8. **Resolved.** Where the time rules live. The area B introduction (line 750) states that `time_text` is used, that no copy is added, and that the question stays 2026-11-29 item 2 and W16.
9. **Resolved.** Kinds whose fields `StoreError` does not give are answered 500 `internal`. Line 359 names them and points to `PLAN.md` phase B step 2. `TIDY.md` item 6 records it, including that `SequenceNotCommitted` can be reached today.
10. **Resolved.** Made-up values in the error mapping. Line 359 now answers `internal` instead of making up a value in each such case.
    - It uses `sequence` 0 only on the batch route. There it is Go's 0 for a key repeated inside the batch (decision 48).
    - The source of `idempotency_conflict`'s `sequence` and `position` is now stated.
    - `invalid_seq_ref`'s position on the single append is 0, which is the true position of its one event.
11. **Resolved.** A marker repeated within one encoded event. Line 176 adds `PrepareCause::MarkerRepeated { marker }`, of kind `InvalidSeqRef`. It is a new variant of a `#[non_exhaustive]` enum, so no caller breaks.
12. **Resolved.** An `erasure.expires_at` whose UTC form `time` cannot hold. Lines 356 and 357 refuse it with 400 `invalid_request` before it reaches the store.
13. **Resolved, by report.** No deadline on the request body read or the response writes. Line 360 (the waits row) states that the library sets no deadline and why. `TIDY.md` item 8 gives the founder the options and names Go's nearest number. That item also says the development binary sets none. If the founder approves the rows, the binary runs without a deadline until item 8 is answered, against `CLAUDE.md`'s rule. That is now the founder's call, made with the item in view.
14. **Resolved.** Dependencies. Line 361 lists them, and `TIDY.md` item 9 records them. Line 355 states that `axum::Router` is part of the public API.
15. **Resolved in part.** `QueryOptionsError` is now a variant of `gotoes_protocol::Error` (line 758). The crate error's own row was not updated; see new finding 21.
16. **Resolved in part.** Lines 177 and 178 now name the wrappers that pass the two new methods through: `BackoffError::Stream`, `SnapshotError::Store`, `gotoes::Error` and `gotoes_protocol::Error`. They also give a reason for one accessor per detail, which I accept. Two gaps remain:
    - The wrappers' own rows, and the trait's row, were not updated (new finding 21).
    - `gotoes-client`'s errors are not covered (new finding 22).
17. **Resolved.** `stream` is no longer a field of the options type (line 756). Line 757 makes the live query a separate conversion, `into_live`, with `TryFrom` for the historical one.
18. **Resolved.** `from_interval` is now a `Duration`, following B-1. The `i64` sequences are stated as an exception to decision 18, by analogy with decision 32. The exception is in a proposed row, so the founder approves it with the row. The way `from_interval` is encoded raises new finding 23.
19. **Resolved.** The names are now `QueryFilter` and `QueryRequestOptions`. The live-query variants are `FromPrimaryOnLiveQuery` and `AtLeastSequenceOnLiveQuery`, matching `StreamRequestError`. `limits` returns `RequestLimits` by value.
20. **Resolved.** `TIDY.md` "2026-12-05, slice B1" exists, with items 1 to 11. Each item the rows cite says what the rows cite it for.

## New findings

21. **Rows that still state the old surface.** Each of these rows contradicts the B1 rows or no longer describes the full surface:
    - **Line 81, the `StoreError` trait row:** it writes out the trait's full signature, ending with `fn existing_seq(&self) -> Option<Seq>;`. It does not list `conflict_reason` or `batch_position`.
    - **Line 150, `BackoffError`:** it says `Stream` passes on "its `Display`, `source()`, kind and `existing_seq`", and that `RetriesExceeded` has "`existing_seq` `None`". Line 177 says `BackoffError::Stream` also passes `conflict_reason` and `batch_position` through.
    - **Line 159, `SnapshotError`:** "kind and `existing_seq`: the store error's" contradicts line 177 in the same way.
    - **Line 722, `gotoes_protocol::Error`:** it lists only `MalformedErrorBody` and `SeqRef`, and says "no source: neither error held has one". Line 758 adds a variant, `QueryOptions(QueryOptionsError)`. That row also does not say that the crate error passes `batch_position` through, which line 178 says it does.

    Fix: update each row to the B1 surface.

22. **`gotoes-client`'s errors keep data the new methods do not return (lines 177 and 178).**
    - `gotoes_client::Refusal` holds the decoded `ErrorKind`, which carries the `reason` and `position` of `idempotency_conflict`, and the `position` of `event_already_exists` and `invalid_seq_ref`. It already overrides `existing_seq` to read the `sequence` from that kind (`crates/gotoes-client/src/refusal.rs`, `impl StoreError for Refusal`).
    - `gotoes_client::Error` forwards `existing_seq` through every variant (`crates/gotoes-client/src/error.rs`), including `Prepare(gotoes::PrepareError)`. `PrepareError` gains `batch_position` in this slice.

    The B1 rows give neither type the two new methods. After the slice, `Refusal::conflict_reason()` returns `None` although the refusal holds the reason, and so does `Error::batch_position()` for a refused event of a batch. The same applies to a server answering over such a store: line 359 sends an `IdempotencyConflict` with no reason to 500 `internal`. Line 177's rule is "the errors that hold another `StoreError` and pass its kind through pass this through too", and a store's error that holds the detail returns it. `gotoes_client::Error` meets the first part and `Refusal` the second. Fix: add both to the rows, or state why they are left out.

23. **The `from_interval` interval is rounded when encoded (line 756).** Encoding writes `from_interval` in whole milliseconds, "a fraction of a millisecond dropped". Unlike the `timeout_ms` precedent the row cites (a wait's length, line 773), this value decides which events a query selects. An interval of 1.5 ms is sent as 1 ms, so the query starts up to a millisecond later than the caller asked, and events in that window are silently not returned. W2's rows refused such an interval at encoding (`QueryEncodeError::FromIntervalNotWholeMilliseconds`). A hand-written `Serialize` can return an error. Fix: refuse an interval with a fraction of a millisecond at encoding, or have the founder accept the rounding.
