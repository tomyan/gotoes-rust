Commit: c868a96e52df15434c8a449262f74de5e147dfdb
Verdict: fail

# Test adversary, slice B1, round 1

Reviewed: `git diff 846a26c c868a96` (B1's own changes; M2's code was not
attacked except B1's change to `crates/gotoes-memorystore/src/error.rs`).
Each attempt was made in a separate worktree at c868a96, run with
`cargo nextest run` on the crates it touches (`gotoes`, `gotoes-protocol`,
`gotoes-server`, `gotoes-memorystore`, `gotoes-dev-server`), and reverted.
The baseline run was 911 tests, all passed.

## Wrong implementations that passed

### 1. A repeated marker is checked only against the reference just before it (class (b))

```diff
--- a/crates/gotoes/src/prepare/encode.rs
+++ b/crates/gotoes/src/prepare/encode.rs
@@ fn encode_given(
-        if references.iter().any(|earlier| earlier.marker == marker) {
+        if references.last().is_some_and(|earlier| earlier.marker == marker) {
             return Err(PrepareCause::MarkerRepeated { marker });
         }
```

No test caught it. Every repeated-marker test repeats the marker in two
references next to each other. An `EncodedPayload` with references whose
markers are A, B, A is then accepted. Both A references find the same single
occurrence in the data, so the event is stored with two references to the same
bytes and no refusal. Through the server, `CheckedBatch` refuses the repeat
first, so only an application that calls `EventBatch::push_encoded` directly
reaches this. That application would have to send a malformed payload, which
puts this in class (b).

Test needed (`gotoes`, `encoded_payload/tests.rs`): an event at position 2
with three references, markers A, B, A (each naming position 0 or 1), whose data
holds A and B once each, is refused with
`PrepareCause::MarkerRepeated { marker: A }`.

### 2. An NDJSON line replaces line feeds but leaves carriage returns (class (a))

```diff
--- a/crates/gotoes-server/src/routes/query.rs
+++ b/crates/gotoes-server/src/routes/query.rs
@@ fn line<T: Serialize>(value: &T) -> Bytes {
     for byte in &mut json {
-        if matches!(*byte, b'\n' | b'\r') {
+        if *byte == b'\n' {
             *byte = b' ';
         }
     }
```

No test caught it.
`given_a_payload_with_line_feeds_then_each_line_holds_one_json_value`
asserts `!answer.text().contains('\r')`, but its payload (`stream_event`)
holds only `\n` white space, so the assertion cannot fail. A payload sent
with CRLF white space between tokens is stored byte for byte as a
`RawValue`. .NET's indented `JsonSerializer` output on Windows is one
example. The variant then writes a `\r` inside the event line. A reader that
treats `\r` as a line end (JavaScript `readline`, Python `str.splitlines`)
splits the event's JSON across two lines. TIDY item 10 and E5 say each such
byte is written as a space.

Test needed (`gotoes-server`, `routes/query_tests.rs`): a stored payload
whose JSON has `\r\n` white space between tokens, for example
`{"lines":\r\n[1,\r\n2]}`, through the memory store or `stream_event`. When
queried, the response holds no `\r` and each line parses as one JSON value.

### 3. A batch's sequence count is not checked against its events (class (b))

```diff
--- a/crates/gotoes-server/src/routes/append.rs
+++ b/crates/gotoes-server/src/routes/append.rs
@@ pub(crate) async fn append_batch<S: EventStore>(
         let seqs = store_batch(&*shared.store, batch, Request::Batch).await?;
-        if seqs.len() != count {
-            return Err(no_sequence(seqs.len()));
-        }
         Ok(BatchResponse::from(seqs))
```

No test caught it. The `Scripted` store in `query_tests.rs` always returns one
sequence, and every test sends it a batch of one. A store that returns another
count of sequences than events gets a 200 with the wrong number of sequences,
not the 500 `internal` that `no_sequence` gives. Only a store that breaks
the `EventStore` contract returns another count, which puts this in class
(b).

Test needed (`gotoes-server`): a store that returns one sequence for a batch
of two events gets 500 `internal`, with the message
`the store returned 1 sequences for the events appended`.

### 4. A single append with no sequence from the store panics (class (b))

```diff
--- a/crates/gotoes-server/src/routes/append.rs
+++ b/crates/gotoes-server/src/routes/append.rs
@@ pub(crate) async fn append<S: EventStore>(
-        let seq = seqs.first().copied().ok_or_else(|| no_sequence(0))?;
+        let seq = seqs.first().copied().expect("one sequence");
```

No test caught it. No test has a store return an empty `Vec` for an append.
With the variant the handler panics and the connection is dropped. The
slice's code answers 500 `internal`. Only a store that breaks its contract
reaches this, which puts it in class (b).

Test needed (`gotoes-server`): a store whose `add_event_batch` returns
`Ok(vec![])` gets 500 `internal` from `POST /v1/events`, with the message
`the store returned 0 sequences for the events appended`.

### 5. Only the first sequence of a batch is checked against `MAX_SEQUENCE` (class (b))

```diff
--- a/crates/gotoes-server/src/routes/append.rs
+++ b/crates/gotoes-server/src/routes/append.rs
@@ async fn store_batch<S: EventStore>(
-    match seqs.iter().find(|seq| !may_issue(**seq)) {
+    match seqs.first().filter(|seq| !may_issue(**seq)) {
```

No test caught it.
`given_a_store_that_issues_a_sequence_above_the_highest_then_an_append_is_internal`
uses a store that returns one sequence, so the first sequence is the only
one. A batch whose sequences cross 2^53 - 1 (for example `MAX_SEQUENCE`,
`MAX_SEQUENCE + 1`) gets a 200 that holds a sequence the protocol forbids.
A store needs 2^53 events to reach this, which puts it in class (b).

Test needed (`gotoes-server`): a store that returns `[MAX_SEQUENCE,
MAX_SEQUENCE + 1]` for a batch of two gets 500 `internal` from
`POST /v1/events/batch`.

### 6. A query's store errors are mapped as a batch's (class (b))

```diff
--- a/crates/gotoes-server/src/routes/query.rs
+++ b/crates/gotoes-server/src/routes/query.rs
@@ pub(crate) async fn query<S: EventStore>(
-        return error_response(&store_error_body(error, Request::Single));
+        return error_response(&store_error_body(error, Request::Batch));
@@ fn line_for<E: gotoes::StoreError>(...)
-        Some(Err(error)) => (line(&store_error_body(&error, Request::Single)), true),
+        Some(Err(error)) => (line(&store_error_body(&error, Request::Batch)), true),
```

No test caught it. The output changes only for an error of kind
`EventAlreadyExists`, `IdempotencyConflict` or `InvalidSeqRef` returned by
`query_events`. The variant then adds a `position`, or for a duplicate with
no sequence it sends `sequence: 0` where the slice's code sends `internal`.
No store returns an append's error from a query, which puts this in class
(b). It is the least consequential of the survivors.

Test needed (`gotoes-server`, `routes/query_tests.rs`): a scripted query
whose first item is an `EventAlreadyExists` error with no sequence answers
500 `internal`, and one whose error has a `batch_position` carries no
`position`.

## Class (c) variants that passed

None was attempted that needed a deliberate, contrived edit.

## Variants that passed but are equivalent (no input tells them apart)

- `start()` with `from_time` and `from_interval` checked in the other order:
  `validate` refuses more than one start selector first, so the order
  cannot be observed.
- `whole_milliseconds` with `interval.as_millis() as u64` (wrapping) in
  place of `u64::try_from(..).ok()`: the filter
  `Duration::from_millis(m) == interval` still refuses a wrapped value.
- `From<QueryFilter> for Filter` dropping an empty namespace before
  `with_namespace`: `Filter::with_namespace("")` already reads `""` as
  every namespace.
- `append` taking `seqs.last()` in place of `seqs.first()`: the batch has
  one event.
- `encode_given` returning `data().get().trim()`: `RawValue` text has no
  surrounding white space to remove.

## Attempts that were caught

| Variant | Caught by |
|---|---|
| `encode_given` with no repeated-marker check | `encoded_payload::tests::given_one_marker_for_two_references_of_an_event_when_prepared_then_it_is_refused` and two more |
| `encode_given` with `reference.batch_index as i64` | `given_a_reference_to_its_own_or_a_later_position_when_prepared_then_it_is_refused_with_gos_text` |
| `encode_given` with its own `batch_index > position` check (accepts its own position) | the same, and `given_a_bad_reference_and_a_marker_missing_...` |
| an encoded payload draws a marker per reference from the store's source | `given_references_to_earlier_events_when_prepared_then_the_payloads_own_markers_are_located` and seven more |
| `BackoffError` / `SnapshotError` `conflict_reason` or `batch_position` returning `None` (four variants) | `given_an_error_holding_a_store_error_then_it_passes_its_reason_and_position_through` |
| `gotoes::Error::batch_position` dropping `Prepare` | `given_a_preparing_error_then_its_batch_position_is_the_events` |
| `PrepareError::batch_position` returning `Some(0)` | four tests across `gotoes`, `gotoes-memorystore`, `gotoes-server` |
| memory store `batch_position` dropping `SeqRef` or `Prepare`; `conflict_reason` returning `None` | `error::tests::given_a_duplicate_or_a_refused_reference_...`, `given_a_preparing_error_...`, and server conflict tests |
| `gotoes_protocol::Error::batch_position` dropping `SeqRef`; `BatchSeqRefError::batch_position` returning `Some(0)` | `seq_ref::tests::given_a_refused_reference_then_its_batch_position_is_the_events_in_both_errors` |
| `validate` without the `latest_n` clause, without `from_now`, without `from_latest_schema_type` | `options_tests::given_two_start_selectors_or_one_with_latest_n_...`, `table_tests::given_every_combination_of_options_...` |
| `at_least_sequence` refused as negative when `<= 0` | `given_a_negative_at_least_then_it_is_refused_with_gos_text_and_zero_with_this_ports` |
| `from_primary` ignored on a historical read; not refused on a live one; `at_least` refused on live only when positive | `options_tests` and `table_tests` |
| live query dropping `to_sequence`; `to_sequence` checked after `at_least` | `given_a_live_query_then_its_start_and_to_sequence_are_read_...`, `table_tests` |
| `since_sequence` clamped to 1; `latest_n` 0 read as 1 | `given_a_since_sequence_of_zero_or_below_or_a_latest_n_of_zero_...` |
| `from_interval_ms` read as seconds; fraction of a millisecond truncated; `from_time` written in its own offset | `decode_tests` |
| an empty `owners` read as `Owners::Only(vec![])`; an empty `aggregate_type` dropped | `filter_tests` |
| `>=` in place of `>` for the batch limit, the filter count, the selector values | `batch_tests::given_more_events_than_the_limit_...`, `query_tests::given_more_filters_or_values_than_the_limits_...` |
| `schema_types` or `aggregate_ids` left out of the selector limit | `given_more_filters_or_values_than_the_limits_then_it_is_invalid_request` |
| `may_issue` with `<`; no `may_issue` check on append; an above-range event line not the last | `query_tests` |
| first stream error sent as a line; `ended` never set | `given_an_error_as_the_first_item_then_it_is_an_error_response`; every query test (timeout) |
| `position` kept on a single append; duplicate's `sequence: 0` on a single append; `InvalidSeqRef` position from the error on a single append | `error_body_tests` |
| `id`, `owner`, `namespace` or `erasure` not passed to the store | `append_tests`, `batch_tests`, `query_tests` |
| no UTC-form check on `erasure.expires_at` | `given_an_expiry_with_no_utc_form_then_it_is_invalid_request` |
| no `method_not_allowed_fallback` | `given_an_unknown_path_or_another_method_then_it_is_not_found` |
| body limit `max_bytes + 1` | `given_a_body_longer_than_the_limit_then_it_is_body_too_large` |
| `CheckedBatch` refusal answered at position 0 | `given_a_reference_the_structural_rules_refuse_then_it_is_invalid_seq_ref_at_its_position` |
| dev server: IPv4 loopback only; exactly `127.0.0.1` or `::1` | `address::tests::given_a_loopback_address_then_it_is_used` |

## Tests needed to pass round 2

1. `gotoes`: references with markers A, B, A refused with `MarkerRepeated { marker: A }` (variant 1).
2. `gotoes-server`: a payload with `\r\n` white space queried; no `\r` in the response, one JSON value per line (variant 2).
3. `gotoes-server`: a store returning fewer sequences than a batch's events gets 500 `internal` (variant 3).
4. `gotoes-server`: a store returning no sequence for a single append gets 500 `internal` (variant 4).
5. `gotoes-server`: a batch whose second sequence is above `MAX_SEQUENCE` gets 500 `internal` (variant 5).
6. `gotoes-server`: a query error of an append's kind is mapped without `position` and without the batch's `sequence: 0` (variant 6).
