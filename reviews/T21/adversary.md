Commit: 7f03090bb5c3148cfac26d8bc2d751b3459db263
Verdict: fail

# Test adversary, slice T21, round 1

Base 7311281 (origin/main). Every attempt below was built in a scratch
worktree of the commit with its own `CARGO_TARGET_DIR`. It was run with
`cargo nextest run --no-fail-fast` on the packages that can see it:
`gotoes-testkit`, `gotoes-server` and `gotoes-dev-server` for the
forwarding store (the only crates that use it); `gotoes-testkit` for the live
start suite, since a suite that checks less can only make the memory store
and PostgreSQL runs pass more; and `gotoes-postgres` for the `go_time` move.
The unmutated workspace passed: 2828 tests across 54 binaries, PostgreSQL included.

## Summary

| Id | Wrong implementation | Caught by | Class |
|---|---|---|---|
| F1 | `event_by_seq` recorded at first poll | none | (a) |
| F2 | `query_events` recorded at first poll | none | (a) |
| F3 | `add_event_batch` recorded at first poll | none | (a) |
| F4 | refusal not taken once (`get` in place of `remove`) | 3 forwarding tests | - |
| F5 | query recorded with default options | 17 `gotoes-server` tests | - |
| F6 | `called_within` ignores `within` (fixed 5 s) | none | (a) |
| F7 | refused stream ends | `given_a_refused_query_then_its_stream_gives_the_error_every_time_and_never_ends` | - |
| F8 | refused stream's drop not counted | `given_a_refused_stream_dropped_then_its_drop_is_counted` | - |
| F9 | `with_health` ignored | `given_a_health_then_it_is_reported_in_place_of_the_store_health`, `reads health::given_each_state_...` | - |
| F10 | `called_within` counts every method | `given_too_few_calls_then_called_within_fails`, `given_calls_made_later_...`, a shutdown case | - |
| F11 | hold applied to every method (any hold, whatever the method) | `given_a_held_method_then_its_calls_wait_for_the_hold_and_are_then_forwarded`, 2 shutdown tests | - |
| F12 | refusal answered before the hold | `given_a_held_and_refused_method_then_the_refusal_comes_after_the_hold` | - |
| F15 | held query forwarded to the store before its hold, not after | none | (a) |
| L1 | after-a-sequence case drops sequence 5 (a sequence the store has not reached) | none | (a) |
| L2 | no-sequence case checks `Beginning` only | none | (a) |
| L3 | not-started case drops the text comparison | none | (a) |
| L4 | not-started case drops the second stream entirely | none | (a) |
| L5 | historical case drops the `NOT_LIVE` text check | none | (a) |
| L6 | `assert_live_start` does not run `historical` | none | (a) |
| L7 | `assert_live_start` does not run `starts_with_no_sequence` | none | (a) |
| L8 | from-now case drops its delivery check | `from_now_on_an_empty_store_refuses_no_delivery` | - |
| L10 | `assert_all_stores` does not run the live start suite | `all_stores_runs_each_case` | - |
| L11 | `start_of` has no 5 s deadline | none | (b) |
| L12 | after-a-sequence accepts an error as a start (`if let Ok`) | none | (a) |
| L13 | no-sequence case accepts an error (`if let Ok`) | none | (a) |
| L14 | from-now case accepts an error (`if let Ok`) | none | (a) |
| P1 | `format_rfc3339` writes `Z` for every offset | `erasure_tests::given_a_since_in_another_offset_then_the_detail_writes_that_offset` | - |
| P2 | `format_rfc3339` writes the minute in place of the second | the offset test and 3 `unreachable`/`reconnect` database tests | - |
| P3 | `format_rfc3339` drops the offset's minutes | the offset test | - |

## Attempts that passed

### F1, F2, F3: a call recorded at first poll, not when its method is called

The row for `ForwardingStore` and the row for `calls` say: "Records each
call when the method is called, before its future is first polled, so a call
whose future is never polled is recorded too." Only `add_event` and
`wait_for_sequence` are tested this way, in
`given_a_call_not_polled_then_it_is_recorded`. Moving the `self.call(..)`
into the `async move` block of any of the other three methods passes every
test:

```diff
     fn event_by_seq(&self, seq: Seq) -> impl Future<Output = Result<Event, S::Error>> + Send {
-        let answer = self.call(Call::EventBySeq(seq));
         async move {
+            let answer = self.call(Call::EventBySeq(seq));
             answer.held().await;
```

```diff
     ) -> impl Future<Output = Self::EventStream> + Send {
-        let answer = self.call(Call::QueryEvents {
-            filters: filters.clone(),
-            options: options.clone(),
-        });
         async move {
+            let answer = self.call(Call::QueryEvents {
+                filters: filters.clone(),
+                options: options.clone(),
+            });
             answer.held().await;
```

```diff
     ) -> impl Future<Output = Result<Vec<Seq>, S::Error>> + Send {
-        let answer = self.call(Call::AddEventBatch);
         async move {
+            let answer = self.call(Call::AddEventBatch);
             answer.held().await;
```

Caught by: none. Class (a). The brief names this mistake, and it is the
natural one to make: writing one method as an `async fn` or an `async move`
block that records inside. It breaks a test that uses the crate and counts a
call whose future was built but not yet polled, for example with
`called_within` or `calls()` before a `select!`. Test needed: extend
`given_a_call_not_polled_then_it_is_recorded` to build, without polling, a
future of each of the five methods (`add_event_batch`, `query_events`,
`event_by_seq` as well), and assert that `calls()` holds all five in order.

### F6: `called_within` ignores `within`

```diff
-        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
+        let reached = tokio::time::timeout(Duration::from_secs(5), receiver.wait_for(|calls| made(calls) >= count));
```

Caught by: none. `given_too_few_calls_then_called_within_fails` still
panics with the expected message, because the message uses `within`. It
takes 5 s instead of 50 ms, which is under the 10 s nextest limit. Class (a):
an argument ignored in favour of a suite deadline, which an author could
easily reach for, since the kit has a 5 s `DEADLINE`. It changes the result
for any caller whose `within` is not 5 s. A caller that passes 50 ms for a
call made after one second passes with this edit and should fail. A caller
that passes 10 s for a slow call fails early. Test needed: a case that
spawns `called_within(Method::AddEvent, 1, WINDOW)` on a store with no calls
and asserts that the task ends, by panicking, within `DEADLINE` (2 s). Or a
case where the call arrives after `WINDOW` but before 5 s, and the wait must
fail.

### F15: a held query forwarded before its hold

The `with_hold` row says each call "is recorded, then waits for the future
`hold()` returns, then is forwarded". Opening the store's query first and
holding afterwards passes:

```diff
+async fn answer_hold(hold: &Option<super::Hold>) {
+    if let Some(hold) = hold {
+        hold().await;
+    }
+}
@@ query_events
         async move {
-            answer.held().await;
             let dropped = Arc::clone(&self.dropped);
             if let Some(error) = answer.refusal {
+                answer_hold(&answer.hold).await;
                 return ForwardedStream::refused(error, dropped);
             }
             let stream = self.store.query_events(filters, options).await;
+            answer_hold(&answer.hold).await;
             ForwardedStream::forwarding(stream, dropped)
```

(The plain form is the same: swap `answer.held().await` and
`self.store.query_events(..).await`.) Caught by: none. The query tests use
only a hold that never ends (`given_a_method_held_for_ever_then_it_does_not_return`).
The gate test holds `add_event_batch`, whose forward has nothing to observe
before the gate opens. Class (a): the two lines are easily put in the wrong
order. The edit changes where a held live query starts. Take a `Start::Now`
query held at a gate while the test appends through `store()`. Forwarded
after the hold, it starts after the append. Forwarded before, it starts
before the append and delivers the appended event. Test needed: hold
`Method::QueryEvents` at a semaphore gate, call `query_events(live(Start::Now))`
in a task, wait with `called_within`, append through `store()`, open the
gate, and assert `start_after()` is `Ok(Some(seq(1)))`.

### L1: the after-a-sequence case without a sequence the store has not reached

```diff
-        for after in [1, 2, 5] {
+        for after in [1, 2] {
```

Caught by: none. The faults `StartAboveByOne` and `StartAlwaysNone` are
already wrong at 1. Class (a). The row says "whether or not the store has
reached it". With this edit, a store that clamps the start it reports to its
highest sequence passes. That is a plausible store bug, and it changes the
start frame a client sees. Test needed: a fault that reports
`min(start, highest)`, for example `Fault::StartClampedToHighest` that
reports `Some(seq(2))` for anything above 2, with
`refused!(after_a_sequence_refuses_a_start_clamped_to_the_highest: ..., live_start::after_a_sequence)`.

### L2: the no-sequence case with `Beginning` only

```diff
             let starts = [
                 Start::Beginning,
-                Start::Time(datetime!(2000-01-01 0:00 UTC)),
-                Start::Interval(Duration::from_mins(1)),
-                Start::LatestOfSchemaType(<Tail as gotoes::Payload>::SCHEMA_TYPE.to_owned()),
             ];
```

Caught by: none. `StartAboveByOne` is wrong for every start at once. Class
(a): the row lists four starts. A store that reports, for a time or
schema-type start, the sequence before the event it resolves to would pass.
That is a natural implementation of "start after", and it changes the start
frame. Test needed: a fault that reports a start only for `Time`,
`Interval` and `LatestOfSchemaType`, for example one that reports `Some(seq(1))`
for each of those, and a `refused!` of `live_start::starts_with_no_sequence`
under it. Better, one fault per start, so that each entry of the array is
needed.

### L3, L4: the not-started case without the second stream, or without its text

```diff
-        assert_eq!(
-            polled.to_string(),
-            reported.to_string(),
-            "the refusal's text"
-        );
```

```diff
-        let mut again = Box::pin(store.query_events(Vec::new(), live(Start::Now)).await);
-        let first = crate::next_within(&mut again, DEADLINE).await;
-        let Some(Err(polled)) = first else {
-            panic!("the first item of a refused stream is not an error")
-        };
-        assert_eq!(polled.kind(), reported.kind(), "{polled}");
-        assert_eq!(
-            polled.to_string(),
-            reported.to_string(),
-            "the refusal's text"
-        );
```

Caught by: none. No fault makes a refused stream's first item differ from
its start. `StartNeverRefused` and `ErrorsAsOther` both fail the case before
it reaches the second stream. Class (a): the row's second clause ("the first
item of a stream opened the same way is an error of the same kind and text")
can be deleted without any test noticing. Tests needed:
- a fault where the start's error text differs from the polled item's (for
  example, the start's refusal rewrapped with another message of the same
  kind), refused by `live_start::not_started`; this catches L3;
- a fault where a refused stream's first poll yields nothing or ends, with
  `start_after` left as the store's, refused by the same case; this catches L4.

### L5: the historical case without the `NOT_LIVE` text

```diff
         assert_eq!(refused.kind(), StoreErrorKind::NotSupported, "{refused}");
-        assert_eq!(refused.to_string(), NOT_LIVE);
```

Caught by: none. Class (a): the row fixes the text "the start of a stream
that is not live is not supported", and a store with another text of the
same kind passes. Test needed: a fault that keeps the kind `NotSupported`
and changes the text, refused by `live_start::historical`.

### L6, L7: `assert_live_start` not running one of its cases

```diff
     not_started(factory).await;
-    historical(factory).await;
 }
```

```diff
     after_a_sequence(factory).await;
-    starts_with_no_sequence(factory).await;
     not_started(factory).await;
```

Caught by: none. The suite as a whole has only `kept!` on the memory store.
`all_stores_runs_each_case` names three of the five cases, and the faults it
uses fail an earlier case first (`StartAboveByOne` fails the from-now case,
`StartNeverRefused` fails the not-started case). Class (a): dropping or
forgetting a line in the runner is a common mistake, and every store that
runs the suite, PostgreSQL included, would no longer be checked for that
row clause. Tests needed: for each case, a `refused!` of
`crate::assert_live_start` under a fault that only that case catches, as
`start_position_runs_its_historical_cases` does for its suite. For
`historical`, a fault that reports `Ok(None)` for a historical stream only.
For `starts_with_no_sequence`, the fault proposed for L2. Or add those two
cases to `all_stores_runs_each_case`.

### L11: no deadline on a start

```diff
-    tokio::time::timeout(DEADLINE, stream.start_after())
-        .await
-        .unwrap_or_else(|_| panic!("no start reported within {DEADLINE:?}"))
+    stream.start_after().await
```

Caught by: none. No fault makes a start slow or never come. Class (b): a
store whose start never comes still fails, because nextest kills the test
after 10 s. The result changes only for a start that takes between 5 s and
the harness limit. That is outside realistic use, but the row states the
5 s bound. Test needed: a fault whose `start_after` never returns
(`std::future::pending`), refused by `live_start::after_a_sequence`. Under
this edit, that test hangs and nextest fails it. Asserting the
"no start reported within" message would tie the failure to the case.

### L12, L13, L14: a case that accepts an error as a start

```diff
-            match start_of(&mut stream).await {
-                Ok(start) => assert_eq!(start, Some(seq(after)), "after {after}"),
-                Err(error) => panic!("after {after}: {error}"),
+            if let Ok(start) = start_of(&mut stream).await {
+                assert_eq!(start, Some(seq(after)), "after {after}");
             }
```

The same edit was made in `starts_with_no_sequence` (L13) and in
`from_now_on_an_empty_store` (L14). Each passes on its own. Caught by: none.
No fault makes a started store refuse a live stream's start. Class (a):
`if let Ok` is a common careless way to write the check, and a store whose
`start_after` refuses every live stream passes three of the five cases.
Test needed: a fault that answers every `start_after` with an error, for
example `Fault::StartAlwaysRefused`, and a `refused!` of each of
`live_start::from_now_on_an_empty_store`, `live_start::after_a_sequence` and
`live_start::starts_with_no_sequence` under it.

## Attempts that were caught

F4, F5, F7, F8, F9, F10, F11 and F12 (`gotoes-testkit` forwarding tests,
with `gotoes-server` and `gotoes-dev-server` tests behind several); L8 and
L10 (the live start fault tests and `all_stores_runs_each_case`); P1, P2 and
P3 (the moved `go_time::format_rfc3339`, caught by `gotoes-postgres`'s
erasure-detail offset test and the unreachable-primary database tests). The
summary table names the test that caught each one.

The rest of the slice's library changes (`Start` to `StartAfter` in
`gotoes-client`, `Ended`/`StreamEnded` to `ShutdownSignal`/`EndedByShutdown`
in `gotoes-server`, the `reader_error_log` to `reader_failure_log` rename,
and a `super::super::super` path) are renames with no change of logic, so
they leave nothing to mutate. The dev-server's two deadline tests became one
that asserts everything both asserted.

## Class (c) variants that passed

None.
