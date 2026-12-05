Commit: 0280ac7456c44758d95ac0aa916591da314b1f3c
Verdict: fail

Rows-first review (founder decision 24) of slice B1's proposed rows in `MAPPING.md` at `0280ac7`, against base `5e22f1b`, with Go at `d9c89c7`. Reviewed: area A "Encoded payloads and the details of a store's error (slice B1)" (lines 169-178), area S "Routes and the development binary (slice B1)" (lines 349-360), area B "Query request (slice B1)" (lines 746-756), and the changed row "the errors `ValidateQueryOptions` returns" (line 59). Line numbers below are those of `MAPPING.md` at `0280ac7`. The form of section 6 is taken from slice W2's copy (`golden/protocol_query_examples.json` and `MAPPING.md` on `origin/ccr-db1906cb-kak5qg`), as the rows say; `PROTOCOL.md` itself was not available.

Note, not a finding on the rows: the working tree at the time of this review held uncommitted changes to `crates/gotoes` (`batch.rs`, `error/store_error.rs`, `prepare.rs`, `prepare/encode.rs`, `prepare/error.rs`, `lib.rs`, a new `encoded_payload.rs`) that build these rows. This review read code only at `0280ac7` (`git show`), not the working tree.

## Findings

### Behaviour that differs from Go

1. **An empty `aggregate_type` in a filter becomes `None` (line 753).** The row says "an empty `namespace` or `aggregate_type` is `None`, as `Filter::with_namespace` and `with_aggregate_type` read one". This is right for the namespace and wrong for the aggregate type. Go's `Filter.AggregateType` is a `*string` (`internal/store/store.go:86`). `MatchesFilter` compares any non-nil pointer, `""` included (`internal/store/filter_match.go:33`), so Go's `&""` matches no stored event, because every event has an aggregate type. `None` matches every event. Go's JSON decoder reads `"aggregate_type": ""` as `&""`. The row's reason is also untrue: `Filter::with_aggregate_type` sets `Some(aggregate_type)` without `non_empty` (`crates/gotoes/src/filter.rs`, `with_aggregate_type`). Only `with_namespace` drops an empty value. Decision 42 keeps `Some("")` as a value "as `aggregate_type`'s is", and area E's `filter_conditions` row writes `aggregate_type = $n` with an empty parameter. Fix: convert `aggregate_type` unchanged, `Some("")` included, and correct the sentence.

2. **`POST /v1/events` appends through `add_event_batch`, not `add_event` (line 356).** The route is generic over every `EventStore`, but the row's reason is Go's memory store only (`memorystore/append.go:14-26`). Go's PostgreSQL store's `AddEvent` refuses before appending, naming its operation: `refuseWriteIfReadOnly("AddEvent")` (`postgresstore/append.go:16`, `postgresstore/read_only.go:19-26`). Its `AddEventBatch` passes `"AddEventBatch"`. So on that store a refused single append would carry the batch's text in the `store_read_only` and `primary_unavailable` messages, and any store whose `add_event` differs from a batch of one is bypassed. The cause is that `EventStore::add_event` takes only `P: Payload` (`crates/gotoes/src/store.rs`), and the rows add an encoded path to `EventBatch` but not to `add_event`. Either give `add_event` a form that takes an `EncodedPayload`, or state the difference and report it.

### Behaviour the port decides where Go or the protocol leaves it open

3. **`at_least_sequence` of 0 and `to_sequence` of 0 or below are refused (lines 755, 756).** `TIDY.md` ("2026-12-03, slice I1", items 1 and 2) asks the founder exactly this: "whether slice B1's conversion from the wire form refuses 0, reads it as no `at_least`, or ...", and "what slice B1's conversion does with one". Both items are still open. Go accepts both values (`internal/store/query_options.go:19-49`). The row builds the refusal and says it is so "that no reading of them is chosen here". That is not true: refusing a value Go accepts is one of the readings the founder was asked to choose between. The variants `AtLeastSequenceZero` and `ToSequenceBelowOne(i64)` and their texts are this port's own. State it as a difference from Go that needs the founder's answer, not as a neutral default.

4. **`latest_n` outside 1 to 100 (lines 752, 754, 755).** W2's copy of section 6 gives `latest_n` the range 1 to 100. W2's rows built `QueryEncodeError::LatestNOutOfRange` and a refusal at decoding for it, and its finding 3 for the founder says the table gives the range and no kind for a value outside it. These rows refuse only a negative `latest_n`. They accept 0, reading it as `Start::Beginning`, and accept 101 up to `u32::MAX`. Neither the section's range nor the departure from it is mentioned, and the area A row "`LatestN` comment 'max 100'" is still "not yet mapped". This is open in the protocol and in Go, so it must be reported, not settled by leaving the range out.

5. **A stored payload holding a line feed breaks the NDJSON response (line 358).** The row says "Each line ends with `\n`" and that each event line is `gotoes::Event`'s JSON. `AppendRequest` keeps `data` as sent (`MAPPING.md:705`), and `gotoes::Event` writes a raw payload "as stored", white space included (`MAPPING.md:14`). So `{"a":\n1}` appended through `POST /v1/events` is later written as an event line that spans two lines. A client then reads half an object as a line. This is W2's finding 12, which W2 left open with options (the server compacts, or the append refuses or compacts). The row neither chooses nor reports.

6. **The batch route's 409 for a duplicate has no `position` (lines 178, 359).** Section 5 (W11, S4, `MAPPING.md` open point 11) has the `position` of `event_already_exists` and `idempotency_conflict` "present for a batch". These rows make `gotoes_memorystore::Error` give no position for its duplicate errors, "as Go's do not". So the batch route of the development server answers those 409s without the field the protocol requires. Go's memory store knows the position when it finds the duplicate (`memorystore/append.go:52-67`, loop index `i`). Whether to carry it is a design question, and the row decides it by leaving the field out. The row says this is reported in `TIDY.md`, "2026-12-05, slice B1". No such section exists at `0280ac7` (`git show 0280ac7:TIDY.md`; the only B1 mentions are lines 8, 80, 166, 187, 238, 239 and 347). The area B subsection (line 748) cites the same missing section. See also finding 20.

7. **404 for a known path with another method (line 359).** Section 10 has no kind for a method, and the row picks `not_found` 404 over 405. Where the protocol is silent, the choice goes to the founder; nothing records it as a question.

8. **`TIDY.md` 2026-11-29 item 2 is not addressed.** It reads "Go's time format and strict JSON decoding are private to `gotoes`, and `gotoes-protocol` will need them; settle where they live before the B1 mapping rows (finding 3). Founder." These rows add a second wire time (`from_time`, line 752: "an RFC 3339 time as the `gotoes` crate reads one") and another strict decoder. The crate still reaches the time rules through the `ErasureConfig` workaround (`crates/gotoes-protocol/src/time_text.rs`). The rows neither settle the item nor say it stays open.

### Failures defaulted or approximated; input accepted without being recognised; waits without a deadline

9. **Store errors the protocol has a kind for are answered as 500 `internal` (line 359).** `SequenceNotCommitted` can be reached in this slice. `POST /v1/events/query` with `{"options":{"at_least_sequence":5}}` on the development server's empty memory store returns `Error::SequenceNotCommitted` (`crates/gotoes-memorystore/src/query.rs`, `refuse_uncommitted`). Section 10 has `sequence_not_committed { wanted, highest }` for it, and the route answers `internal`. Decision 47 left finding 64 ("the store error to error body" mapping) to this slice. The slice adds two accessors to `StoreError` (lines 177-178) but none for `wanted`, `highest`, `operation`, `endpoint` or the `sequence` of `event_not_found`. So the mapping it builds is knowingly partial, and the row does not report it.

10. **Values made up when an accessor gives `None` (line 359).**
   - `invalid_seq_ref` takes "`position` from `batch_position`, 0 when `None`". Position 0 names a real event: the first. The same row answers an `IdempotencyConflict` without a reason with `internal`; this case should be handled the same way, not with a made-up position.
   - `event_already_exists` takes "`sequence` from `existing_seq`, 0 when `None`". In the protocol 0 means a key repeated inside the batch (S2). A store that does not override the provided `existing_seq` would have every duplicate reported as an in-batch repeat.
   - The row does not say where `idempotency_conflict`'s required `sequence` and its `position` come from.

11. **A marker repeated within one encoded event is accepted at preparing (line 176).** The row says what preparing checks and that "the marker range is not checked here". It says nothing about two references of one `EncodedPayload` that hold the same marker. `find_seq_ref_markers` locates each reference separately, so both find the same single occurrence and pass (`crates/gotoes/src/seq_ref/find.rs`, `locate`). In the memory store the batch then fails later, at `patch`, with `SpanOutsideData`, an error about the data's bounds rather than the reference (`crates/gotoes/src/seq_ref/patch.rs`, `bytes_around_marker`). In PostgreSQL's whole-text `replace()` the second reference silently gets the first one's sequence. `CheckedBatch` refuses a repeat on the wire, but `push_encoded` is public in `gotoes` and is not limited to wire input. Preparing should refuse it, or the row should state the precondition.

12. **An expiry the decoder accepts is answered 500 (lines 356, 359).** `AppendRequest` reads `erasure.expires_at` with any offset. A time whose UTC form is outside the years `time` holds (`PrepareCause::ExpiryOutOfRange`, `crates/gotoes/src/prepare/error.rs`) is refused by preparing with kind `Other`, which the mapping sends to 500 `internal`. That is a request the client got wrong, so it should be a 400 (`invalid_request`), or the decoder should refuse it. Go holds such times and stores them.

13. **No deadline on the request body read or the response writes (lines 355-360).** The routes read a body of up to 16 MiB. The query route waits for the stream's first item, then writes NDJSON lines for as long as the client reads. A client that stops reading holds the store's stream open with no end. `CLAUDE.md`: "Every wait has a deadline, and the code says where the number came from." `StreamSettings` has a `write_timeout` for the SSE route; `RequestLimits` has nothing for these routes. The rows do not say whether `Server` applies a deadline or leaves it to the application's layers. The development binary (line 360), which runs `axum::serve` itself, has none either.

### Public items not covered by rows, or rows that differ from approved ones

14. **No dependency rows.** Rows elsewhere record each new dependency (`MAPPING.md:167, 264, 294, 643, 677`). This slice needs:
   - `axum`, which is not in `Cargo.lock` at `0280ac7`;
   - `gotoes-authorise` in `gotoes-server`, for `ReadGrant::MAX_BRANCHES` and `MAX_SELECTOR_VALUES` (line 358);
   - Tokio runtime features, `serde` and `serde_json` as normal dependencies of `gotoes-server`;
   - `gotoes-memorystore`, `tokio` and `axum` for the new crate `gotoes-dev-server`.

   `axum::Router` also becomes part of `gotoes-server`'s public API (`into_router`), so its version is a public-API commitment. None of this has a row.

15. **`QueryOptionsError` is outside the crate's error enum (line 756).** Decision 4 and the W-4 row (`MAPPING.md:733`) make `gotoes_protocol::Error` the crate's one error enum, with a variant and a `From` for each error type the crate returns. The new `QueryOptionsError` is not added to it.

16. **Transparent wrappers drop the new details (lines 177-178).** `conflict_reason` and `batch_position` are provided methods that return `None`. The rows update only `PrepareError`, `gotoes::Error` and `gotoes_memorystore::Error`. These wrappers pass their held error through, but their rows promise only `kind` and `existing_seq`, so after this slice they return `None` for the new methods:
   - `BackoffError::Stream` (`MAPPING.md:150`);
   - `SnapshotError::Store` (`MAPPING.md:159`);
   - `gotoes_server::Error`;
   - the errors of `gotoes-postgres`, `gotoes-authorise` and `gotoes-client`.

   A conflict that reaches the server through one of them is answered `internal` (line 359). The rows must say which wrappers forward the two methods. Idiom, on the same rows: each of `existing_seq`, `conflict_reason` and `batch_position` is an `Option` that means something for some kinds only. That makes "kind `IdempotencyConflict` and no reason" a representable state, which the server row then has to cover with `internal`. Grouping a kind's details with the kind, for example a `details()` method returning a `#[non_exhaustive]` enum, would rule that out. At least state why the trait keeps separate accessors.

### Rust idiom (item 4)

17. **`WireQueryOptions::stream` is a public field that is not in its wire form (line 754).** The type derives `Serialize` and `PartialEq` and has a hand-written `Deserialize`. Its `stream` field is never written and is always decoded as `false`. As a result:
   - encoding then decoding a value with `stream: true` does not give the same value back;
   - two values with the same wire form compare unequal.

   Whether the query is live is the route's input to the conversion, not part of the request body. Keep the wire type to its wire fields and make delivery an argument of the conversion. For example, two named conversions (`into_historical(self)` and `into_live(self)`, each returning `Result<QueryOptions, QueryOptionsError>`), or `TryFrom<(WireQueryOptions, Delivery)>`.

18. **Integers where `Seq` or `Duration` fit, with no reason given (line 754).**
   - `since_sequence`, `to_sequence` and `at_least_sequence` are `i64`. Decision 18 asks for `Seq` in every public signature that takes a sequence. The exception for error bodies needed its own founder decision (32). Holding 0 and negative values for Go's texts may justify `i64` here, but the row must say so and ask for the exception.
   - `from_interval_ms: Option<u64>` keeps milliseconds. Idiom finding B-1 settled "durations as `Duration`, not milliseconds; the wire's `timeout_ms` is read into a `Duration` where the request is parsed". Use `Option<Duration>` (and state what encoding does with a part of a millisecond), or give the reason for not doing so.

19. **Names (lines 753-756, 355).**
   - `gotoes_protocol::WireFilter` and `WireQueryOptions` prefix the crate's own subject ("wire") to tell them apart from `gotoes`'s types. B-2 resolved the same clash by naming the role instead (`HealthReason` became `HealthEntry`). `QueryFilter` and `QueryRequestOptions` would follow that.
   - `QueryOptionsError` names the two live-query refusals `FromPrimaryLive` and `AtLeastSequenceLive`. `gotoes_server::StreamRequestError` already carries the same two Go texts as `FromPrimaryOnLiveQuery` and `AtLeastSequenceOnLiveQuery` (`MAPPING.md:324`). So the workspace would hold two types that write the same texts under different names. Either share the names, or let the stream refusal hold a `QueryOptionsError`, since slice B3's stream route will produce these through the new `TryFrom`.
   - `Server::limits(&self) -> &RequestLimits` returns a reference to a small `Copy` type. Returning `RequestLimits` by value is the usual form.

### Statements the code or repository does not bear out

20. **Missing `TIDY.md` section.** Lines 178 and 748 cite `TIDY.md`, "2026-12-05, slice B1", which is not in `TIDY.md` at `0280ac7`. Line 359 cites "(`TIDY.md`)" for finding 64's names being written twice; no entry says so. Two further statements are untrue, as findings 1 and 3 show: line 753's claim that `with_aggregate_type` reads an empty value as `None`, and line 755's "so that no reading of them is chosen here".

## Rows with no finding

- Line 59 (the changed row). It points to the new type; correct as far as it goes, subject to findings 3 and 15.
- Line 175, `EncodedPayload`: private fields; accessors returning borrows; `Debug, Clone`; reason for no `PartialEq` and no `#[non_exhaustive]` stated. One point, minor and in line with the existing `CheckedEvent::seq_refs`: its references are `SeqRefMarker`s whose `start` and `end` are ignored, so `seq_refs()` hands back whatever the caller put there.
- Line 355, `Server`'s shape: `new`, `with_limits`, `into_router`, `Clone` and `Debug` by hand.
- Line 357, the batch route's order of checks.
- Line 360, the development binary's refusals and exit status.
