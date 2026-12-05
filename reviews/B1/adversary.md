Commit: d50391953f7243fcdc9392be65db7b360c811a9c
Verdict: capped

# Test adversary, slice B1, round 2 of 2

Now names d503919. Between b230813 and d503919, outside `reviews/` only
`TIDY.md`, `gotoes-client` (main's cf56590, merged by d503919) and one
condition in `crates/gotoes-protocol/src/query/options.rs` changed
(`git diff b230813 d503919 -- . ':!reviews'`). 7fff7f6 writes the
`LatestNTooLarge` condition as `*value > i64::from(u32::MAX)`, which gives
the same result for every `i64`. No other B1 code or test changed. The
diffs of survivors 3 and 4 below show the new condition. Moving that check
before `validate` (survivor 3), or between `validate` and the
`to_sequence`/`at_least_sequence` refusals (survivor 4), still passes all
167 `gotoes-protocol` tests at d503919. Both survivors stand as written,
and the verdict is unchanged.

Now names b230813, after a focused check of the code that changed since
6437239. That is 520d182 (`latest_n` is an `i64`: 0 or below unset but
still counted in Go's combination rule; above `u32::MAX` refused with
`QueryOptionsError::LatestNTooLarge`) and the merges bf8de20 (K2) and
b230813 (tidy-T9: `gotoes_protocol::Error::batch_position` is now
`self.held().batch_position()`). It is not a third round. It found two new
class (b) survivors, listed as survivors 3 and 4 below. Each attempt was made
in a worktree at b230813 and reverted.

Now names 8cae22d. Between 16eb9b1, where the round was run, and 8cae22d,
outside `reviews/` only `MAPPING.md`, `TIDY.md` (this report's two survivors
entered as item 15) and the doc comment of
`ErrorKind::store_error_kind` in `crates/gotoes-protocol/src/error_body/kind.rs`
changed (`git diff 16eb9b1 8cae22d -- . ':!reviews'`). No code and no test
changed, so the findings below hold at 8cae22d unchanged.

Now names c8209b9. Between 8cae22d and c8209b9, outside `reviews/` only
the test helper `crates/gotoes-server/src/routes/support_tests.rs`
changed (`git diff 8cae22d c8209b9 -- . ':!reviews'`): `send` now reads a
response frame by frame and panics after 1000 frames, where before it
collected the whole body under the response deadline. No library code
changed. At c8209b9 the unchanged `gotoes-server` suite passes (110 tests),
and the variants whose failure depends on how a body is read are still
refused:
- `ended` never set in `Lines` (the response never ends) fails eight query tests, now by the frame limit and not by a timeout;
- an unwritable event's `internal` line not taken as the last fails `query_tests::given_an_event_that_cannot_be_written_then_its_internal_line_is_the_last`;
- `\r` not replaced fails `scripted_answer_tests::given_a_payload_with_carriage_returns_then_each_line_holds_one_json_value_and_none`.

The two survivors below, and the verdict, are unchanged.

Now names 6437239, which merges origin/main f891219 (slice E2c, tidy-T8, a
factory commit, `public-surface.txt` regenerated) into slice-B1. Of the
files B1 changed (`git diff 846a26c c8209b9 -- . ':!reviews'`), the merge
changed only `MAPPING.md`, `TIDY.md` and the generated
`public-surface.txt` files. The set of files B1 adds over main
(`git diff --name-only f891219 6437239`) is the same as before, and no
source or test file of B1 changed. The merge does change main's code
that B1 runs over: `gotoes-memorystore`'s append, query, live, erasure and
store modules, and tests in `gotoes`. It does not change
`gotoes-memorystore/src/lifecycle.rs` or `src/error.rs`, B1's one change
in that crate. At 6437239 the `gotoes-server`, `gotoes-protocol` and
`gotoes-memorystore` suites pass (469 tests), and both survivors below
still pass the tests (`gotoes-dev-server` 10 of 10 without
`store.start()`, `gotoes` 453 of 453 with `references.first()`).

Reviewed: 16eb9b1 (tree identical to 226ac44, bfed106; 9df21e8 reworded), against round 1's c868a96. The changes since round 1 are
9df21e8 (tests for round 1's six survivors), 68b5415 (the cold review's
code changes: `query.rs`'s line writing, the dev server's arguments and
store start, `ErrorKind::store_error_kind`) and 226ac44 (a broken-body
test). Each attempt was made in a worktree at 226ac44 and reverted. Each
was run with `cargo nextest run` on the crates it touches.

## Round 1's survivors

All six are now refused.

| Round-1 variant | Refused by |
|---|---|
| 1. repeated marker checked only against `references.last()` | `gotoes` `encoded_payload::tests::given_a_marker_repeated_after_another_reference_when_prepared_then_it_is_refused` |
| 2. `\r` not replaced in an NDJSON line | `gotoes-server` `routes::scripted_answer_tests::given_a_payload_with_carriage_returns_then_each_line_holds_one_json_value_and_none` |
| 3. no check of a batch's sequence count | `routes::scripted_answer_tests::given_a_store_that_returns_another_number_of_sequences_then_a_batch_is_internal` |
| 4. `expect` on a single append's sequence | `routes::scripted_answer_tests::given_a_store_that_returns_no_sequence_then_a_single_append_is_internal` |
| 5. only the first sequence checked against `MAX_SEQUENCE` | `routes::scripted_answer_tests::given_a_later_sequence_above_the_highest_then_a_batch_is_internal` |
| 6. a query's errors mapped as a batch's | `routes::scripted_answer_tests::given_an_appends_error_from_a_query_then_it_is_read_as_outside_a_batch` |

## Wrong implementations that passed

### 1. The dev server does not start its store (class (a))

```diff
--- a/crates/gotoes-dev-server/src/main.rs
+++ b/crates/gotoes-dev-server/src/main.rs
@@ async fn main() -> ExitCode {
     let store = MemoryStore::new();
-    // Started, so that expired events are erased with their keys, as a
-    // started Go memory store erases them.
-    if let Err(error) = store.start() {
-        report(&format!("gotoes-dev-server: {error}"));
-        return ExitCode::FAILURE;
-    }
     let router = Server::new(Arc::new(store)).into_router();
```

No test caught it: all ten `gotoes-dev-server` tests pass. This is what
c868a96 did before the cold review, so an author can plausibly make this
mistake. The `MAPPING.md` row says the store is started. Without `start`,
the memory store never erases expired events (`EXPIRED_ERASURE_INTERVAL`,
1 minute). An application that sends `erasure.expires_at` to the
development server keeps getting those events from queries after they
expire.

`tests/serving.rs` only appends, and an append behaves the same on a store
that was never started. A test through the binary would have to wait for the
1-minute interval, longer than the 30 s the suite is allowed.

Test that would refuse it: move the store's construction in `main.rs` into a
function (for example `started_store() -> Result<MemoryStore, StartError>`)
that `main` calls. Then add a unit test in the binary crate: on a Tokio
runtime, a live query (`Delivery::Live`) on that store does not return
`Error::StoreNotStarted` as its first item, which is the refusal that
`lifecycle.rs:93` gives a store that was never started.

### 2. A repeated marker is checked only against the first reference (class (b))

```diff
--- a/crates/gotoes/src/prepare/encode.rs
+++ b/crates/gotoes/src/prepare/encode.rs
@@ fn encode_given(
-        if references.iter().any(|earlier| earlier.marker == marker) {
+        if references.first().is_some_and(|earlier| earlier.marker == marker) {
             return Err(PrepareCause::MarkerRepeated { marker });
         }
```

No test caught it: all 453 `gotoes` tests pass. This is the mirror of
round 1's `last()` variant. The new test uses markers A, B, A, where the
repeat involves the first reference, and the earlier tests repeat a marker
in a pair of two. References with markers A, B, B are then accepted. Both B
references locate the same bytes, and the event is stored without a
refusal.

As in round 1, the server route is not affected, because `CheckedBatch`
refuses a repeat first. Only an application that calls
`EventBatch::push_encoded` with a malformed payload reaches this, which puts
it in class (b).

The FACTORY.md exception for "only the first N values compared" does not
apply. No test covers a range of sizes: the repeat tests use two and three
references, each with one fixed position for the repeat.

Test that would refuse it (`gotoes`, `encoded_payload/tests.rs`): for every
pair of positions i < j in a list of three or four references, a marker
repeated at i and j is refused with `MarkerRepeated`. At minimum, markers A,
B, B are refused with `MarkerRepeated { marker: B }`.

### 3. `LatestNTooLarge` checked before Go's rules (class (b); focused check at b230813)

```diff
--- a/crates/gotoes-protocol/src/query/options.rs
+++ b/crates/gotoes-protocol/src/query/options.rs
@@ fn convert(wire: QueryRequestOptions, live: bool) -> Result<QueryOptions, QueryOptionsError> {
-    validate(&wire, live)?;
-    let to_seq = ...;
-    let delivery = delivery(&wire, live)?;
     if let Some(value) = wire.latest_n.filter(|value| *value > i64::from(u32::MAX)) {
         return Err(QueryOptionsError::LatestNTooLarge(value));
     }
+    validate(&wire, live)?;
+    let to_seq = ...;
+    let delivery = delivery(&wire, live)?;
```

No test caught it: all 167 `gotoes-protocol` tests pass. `MAPPING.md`
(the `ValidateQueryOptions` row) gives the order as Go's four rules, then
`to_sequence` and `at_least_sequence`, "then a `latest_n` above `u32::MAX`
is refused". A request that Go refuses would then get this port's text in
place of Go's. Examples: `{"since_sequence": 1, "latest_n": 4294967296}`
gets `LatestNTooLarge` instead of `start selectors cannot be combined`, and
the same holds for a live query with `from_primary` or
`at_least_sequence`. Putting a range check at the top of a function is an
easy mistake, but only a `latest_n` above 4,294,967,295 combined with a
second refused option reaches it, which puts it in class (b).

Test that would refuse it: `{"since_sequence": 1, "latest_n": 4294967296}`
is `StartSelectorConflict`, and `into_live` of `{"from_primary": true,
"latest_n": 4294967296}` is `FromPrimaryOnLiveQuery`. Better: add a
`latest_n` of 2^32 to the values `table_tests` combines, so that every one
of Go's refusals is checked to come first.

### 4. `LatestNTooLarge` checked before this port's other two refusals (class (b); focused check at b230813)

```diff
--- a/crates/gotoes-protocol/src/query/options.rs
+++ b/crates/gotoes-protocol/src/query/options.rs
@@ fn convert(wire: QueryRequestOptions, live: bool) -> Result<QueryOptions, QueryOptionsError> {
     validate(&wire, live)?;
-    let to_seq = ...;
-    let delivery = delivery(&wire, live)?;
     if let Some(value) = wire.latest_n.filter(|value| *value > i64::from(u32::MAX)) {
         return Err(QueryOptionsError::LatestNTooLarge(value));
     }
+    let to_seq = ...;
+    let delivery = delivery(&wire, live)?;
```

No test caught it: all 167 `gotoes-protocol` tests pass. The order is
the one `MAPPING.md` gives, with this port's three refusals reordered
among themselves. `{"to_sequence": 0, "latest_n": 4294967296}` gets
`LatestNTooLarge` instead of `ToSequenceBelowOne(0)`, and
`{"at_least_sequence": 0, "latest_n": 4294967296}` gets it instead of
`AtLeastSequenceZero`. The status and kind are the same (400
`invalid_query_options`); the message differs. Only a `latest_n` above
`u32::MAX` combined with one of those two values reaches it, which puts it
in class (b).

Test that would refuse it: `{"to_sequence": 0, "latest_n": 4294967296}` is
`ToSequenceBelowOne(0)`, and `{"at_least_sequence": 0, "latest_n":
4294967296}` is `AtLeastSequenceZero`.

## Class (c) variants that passed

None.

## Attempts on the changed code that were caught

| Variant | Caught by |
|---|---|
| an event line that cannot be written answered as not the last line (`Err(internal) => (internal, false)`) | `routes::query_tests::given_an_event_that_cannot_be_written_then_its_internal_line_is_the_last` |
| the dev server reporting the address given, not the one bound (`bound = address`) | `gotoes-dev-server` `serving::given_a_loopback_address_then_the_binary_answers_an_append` |

Round 1's caught attempts and equivalent variants are recorded in this file
at 2077a11. The code they ran against did not change, apart from
`line()`/`as_line()`, which was attacked again above.
| `latest_n` refused from `u32::MAX` (`>=`) | `options_tests::given_a_latest_n_of_0_or_below_then_it_starts_at_the_beginning` (focused check) |
| no `LatestNTooLarge` refusal (a large value read as `Start::Beginning`) | `options_tests::given_a_latest_n_above_u32_max_then_it_is_refused_with_this_ports_text` (focused check) |
| `latest_n` wrapped with `as u32` and not refused | the two tests above (focused check) |
| a `latest_n` of 0 or below not counted in Go's combination rule | `options_tests::given_a_latest_n_of_0_or_below_with_a_start_selector_then_they_cannot_be_combined`, `table_tests`, one more (focused check) |
| a negative `latest_n` refused as too large | `given_a_latest_n_of_0_or_below_then_it_starts_at_the_beginning` (focused check) |
| `latest_n` refused above `i32::MAX` | the same (focused check) |
| `latest_n` decoded as a `u32` (a negative one refused) | `decode_tests::given_a_latest_n_of_any_integer_then_it_is_read` (focused check) |
| `gotoes_protocol::Error::batch_position` returning `None` after the `held()` change | `seq_ref::tests::given_a_refused_reference_then_its_batch_position_is_the_events_in_both_errors` (focused check) |

## Entries for TIDY.md

- `reviews/B1/adversary.md`, class (a): the dev server without `store.start()` (the memory store is never started, so expired events are never erased) passes the tests. Test that would refuse it: build the store through a function `main` calls, and unit-test that a live query on that store does not return `Error::StoreNotStarted`.
- `reviews/B1/adversary.md`, class (b): `encode_given` checking a repeated marker only against `references.first()` passes the tests. Test that would refuse it: references with markers A, B, B (a repeat that does not involve the first reference) are refused with `PrepareCause::MarkerRepeated { marker: B }`, or better, a repeat at every pair of positions in a list of three or four.
- `reviews/B1/adversary.md`, class (b), focused check at b230813: `convert` checking `LatestNTooLarge` before `validate` passes the tests, so a request with a `latest_n` above `u32::MAX` gets this port's text in place of Go's refusal. Test that would refuse it: `{"since_sequence": 1, "latest_n": 4294967296}` is `StartSelectorConflict` (and on `into_live`, `from_primary` with it is `FromPrimaryOnLiveQuery`); better, a `latest_n` of 2^32 among `table_tests`' values.
- `reviews/B1/adversary.md`, class (b), focused check at b230813: `convert` checking `LatestNTooLarge` before `to_sequence` and `at_least_sequence` passes the tests. Test that would refuse it: `{"to_sequence": 0, "latest_n": 4294967296}` is `ToSequenceBelowOne(0)` and `{"at_least_sequence": 0, "latest_n": 4294967296}` is `AtLeastSequenceZero`.
