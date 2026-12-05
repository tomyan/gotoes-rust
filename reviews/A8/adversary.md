Commit: d22b6c8519bffa9672c1f1f34259b2aec76c462f
Verdict: fail

# Slice A8: test adversary, round 1

Base 795ec5c03b9c89651b2e5645548dd2ab9f100f1a. Each attempt was applied
to a scratch worktree at the commit and run with
`timeout 580 cargo nextest run -p gotoes --no-fail-fast` (420 tests;
all pass at the commit). Paths are under `crates/gotoes/`.

## Summary

`EventBatch::push` can drop the owner, the erasure config or the origin
of each event it is given, and no test notices: every batch test builds
its events with `EventParams::new(..).with_id(..)` (and, in the store
tests, `.with_namespace(..)`), so the batch tests' comparison with
`PreparedEvent::prepare` one by one runs only on events whose owner,
erasure and origin are already the defaults. Four variants of this kind
passed, all class (a). Everything else tried (batch order, positions,
stopping at the first refusal, `Extend`, the back-off rules, the
back-off arithmetic) was caught.

## Attempts that passed

### P1. `push` rebuilds the params and copies only some fields (class a)

```diff
--- a/crates/gotoes/src/batch.rs
+++ b/crates/gotoes/src/batch.rs
     pub fn push<P: Payload + Send + 'static>(&mut self, params: EventParams<P>) {
-        let EventParams {
-            owner,
-            namespace,
-            aggregate_type,
-            aggregate_id,
-            payload,
-            id,
-            erasure,
-            origin,
-        } = params;
-        self.events.push(EventParams {
-            owner,
-            namespace,
-            aggregate_type,
-            aggregate_id,
-            payload: ErasedPayload::new(payload),
-            id,
-            erasure,
-            origin,
-        });
+        let mut erased = EventParams::new(
+            params.aggregate_type,
+            params.aggregate_id,
+            ErasedPayload::new(params.payload),
+        );
+        erased.owner = params.owner;
+        erased.namespace = params.namespace;
+        erased.id = params.id;
+        self.events.push(erased);
     }
```

Caught by: none (420 passed). An event appended in a batch loses its
erasure expiry and its origin (actor, and whatever else `Origin` holds);
an application that sets either on a batch event stores it without them.
This is the shape a careless author writes when building the erased
params through the constructor.

### P2. `push` drops the erasure config (class a)

```diff
             id,
-            erasure,
+            erasure: None,
             origin,
```

Caught by: none. Batch events are stored with no erasure expiry, so they
are never eligible for erasure by expiry.

### P3. `push` drops the origin (class a)

```diff
             erasure,
-            origin,
+            origin: Default::default(),
         });
```

Caught by: none. Batch events are stored with an empty origin.

### P4. `push` drops the owner (class a)

```diff
+        let _ = owner;
         self.events.push(EventParams {
-            owner,
+            owner: None,
             namespace,
```

Caught by: none. A batch event given an owner is stored under the
store's default owner instead: a different owner scope, which changes
which queries and erasures see it. (The same loss follows in P1's shape
if the author also forgets `erased.owner = params.owner;`.)

Test needed for P1 to P4: in `src/batch/tests.rs`, a batch whose event is
built with every optional field set (`with_owner`, `with_namespace`,
`with_id`, `with_erasure` with an expiry, `with_origin` with an actor),
prepared, and compared field for field (or by `PartialEq`) with the same
params prepared by `PreparedEvent::prepare` at the same position; or the
existing `given_events_of_two_payload_types_when_prepared_...` test with
its `request` helper changed to set all of them. Dropping the namespace
was caught only incidentally, by the store erasure tests.

## Attempts that were caught

| # | Wrong implementation | Caught by |
|---|---|---|
| m4 | `push` swaps owner and namespace | `store::tests::given_a_scope_when_its_aggregate_is_erased_then_only_its_events_go_and_their_count_is_returned`, `store::tests::given_a_store_behind_an_arc_then_a_query_and_an_erasure_can_be_spawned_on_another_task` |
| m6 | `push` drops the namespace (`namespace: None`) | the same two store tests |
| m7 | `prepare` prepares every event, then returns the first refusal (`.collect::<Vec<_>>().into_iter().collect()`) | `batch::tests::given_a_refusal_at_one_position_when_prepared_then_it_names_that_position_and_prepares_nothing_after` |
| m8 | `Extend` puts the new events before the existing ones | `batch::tests::given_a_batch_from_one_event_an_iterator_or_an_extension_then_the_events_keep_their_order` |
| b1 | retry limit compared with `>=` in place of `>` | `backoff::tests::given_a_stream_that_keeps_failing_and_a_limit_of_two_...`, `..._past_the_limit_...`, `given_an_event_between_errors_...`, `public_api_store::given_a_failing_stream_then_the_back_off_passes_on_its_errors_and_gives_up` |
| b2 | back-off capped at `max_backoff` before doubling (`initial.min(max).saturating_mul(factor)`) | `backoff::tests::given_consecutive_errors_then_each_wait_doubles_up_to_the_longest`, `given_a_first_wait_above_the_longest_...`, `given_a_long_run_of_errors_...` |
| b3 | retry limit checked before the `StreamClosed` check | `backoff::tests::given_a_stream_closed_error_past_the_limit_then_it_is_passed_on_not_replaced` |
| b4 | count of consecutive errors reset after each error passed on | `backoff::tests::given_consecutive_errors_...`, `given_an_event_between_errors_...`, `given_a_stream_that_keeps_failing_...`, `public_api_store::given_a_failing_stream_...` |

Diffs for m4, m6 and b1 to b4:

```diff
# m4 (src/batch.rs, push)
         self.events.push(EventParams {
-            owner,
-            namespace,
+            owner: namespace.clone(),
+            namespace: owner,
# m6 (src/batch.rs, push)
+        let _ = namespace;
         self.events.push(EventParams {
             owner,
-            namespace,
+            namespace: None,
# b1 (src/backoff.rs, on_error)
-        if limit.is_some_and(|limit| self.consecutive_errors > limit.get()) {
+        if limit.is_some_and(|limit| self.consecutive_errors >= limit.get()) {
# b2 (src/backoff/options.rs, backoff)
         self.initial_backoff
-            .saturating_mul(factor)
-            .min(self.max_backoff)
+            .min(self.max_backoff)
+            .saturating_mul(factor)
# b3 (src/backoff.rs, on_error): the StreamClosed block moved below the
#    max_error_retries block, unchanged otherwise.
# b4 (src/backoff.rs, poll_wait)
         self.ended = self.options.close_on_error();
+        self.consecutive_errors = 0;
```

Also reviewed without a separate run, because a test asserts the exact
value the variant would change: `EraseScope::new` order and texts (every
single-empty and several multi-empty cases, white space accepted), the
`StreamState`/`StreamPosition` setters (each keeps the others), the
`Clock` impls for `&C` and `Arc<C>` (now, instant and sleep each
compared), `SystemClock` (now in UTC between two reads, sleep pending
then ready), `SnapshotError` and `BackoffError` (text, kind,
existing sequence, and source compared with the held error's source, so
returning the held error itself as the source fails), `ZeroBackoff` on
both setters with 1 ns accepted, the `ErrorBackoff` wait (pending at
9 ms, ready at 10 ms), close-on-error (wait recorded, then end), and the
`EventBatch` `Debug`, `len` and `is_empty`.

## Class (c) variants that passed

None.

## Note outside the adversary rules

Go's channel also ends after delivering a result whose `state.Done` is
set, and treats `context.Canceled` and `context.DeadlineExceeded` as
terminal; the Rust adapter ends on the wrapped stream's `None` and has no
cancellation kind. This matches the slice's documented mapping of `Done`
to the end of the stream and is not counted here.
