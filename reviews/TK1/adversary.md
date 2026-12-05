Commit: 912c5d91a6bf63e80f7ae2f558f803b1fd7d9bb1
Verdict: fail

# Adversary review, slice TK1, round 1

Base: c4c2ae5 (main). Worktree under the scratch directory; every attempt was run with `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast`, the clock attempts on `-p gotoes-testkit -p gotoes-memorystore -p gotoes` (717 tests), the contract attempts on `-p gotoes-testkit` (101 tests; weakening a case cannot make the memory store's runs of the suites fail). The unchanged commit passes all 717.

## Summary

46 attempts: 10 caught, 35 passed (31 of class (a), 4 of class (b), none of class (c)), 1 equivalent.

ManualClock is well covered: of eleven wrong clocks, nine were caught. Two passed: a sleep that keeps the waker of its first poll (K1, class (a)) and a constant in the sleep's Debug form (K21, class (b)).

The contract cases are weakly covered. `fault_tests.rs` refuses each case on one or two faults, and those faults are coarse (`DuplicateFirst`, `IgnoreStart`, `DataReplaced`), so most cases fail on the first check they reach. A check that comes later in a case, or that only a different kind of break reaches, can be deleted and every test still passes. Of 35 weakened cases, 33 passed, one was caught (C42) and one is equivalent (C26). In particular:

- No fault delivers events out of order, so every order check, the stream ordering contract among them, can be made order-blind (C1, C2).
- No fault changes an error's kind or text where a case checks them, except `ErrorsAsOther`, which only the seq-ref tests use. Every kind and message check in lifecycle, time erasure and reserved keys can go (C3, C6, C7, C8, C9, C11, C13, C14).
- No fault writes part of a refused append, so every "nothing is written" check can go (C12, C21).
- `DataReplaced` makes the random case's read-back fail to parse, so none of its comparisons is ever reached by a fault (C17 to C19).

## Attempts that passed

### K1: A sleep keeps the waker of its first poll; a later poll with another waker does not replace it

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -243,7 +243,9 @@ impl Future for ManualSleep {
             .number
             .and_then(|number| shared.pending.get_mut(&number))
         {
-            pending.waker = Some(context.waker().clone());
+            if pending.waker.is_none() {
+                pending.waker = Some(context.waker().clone());
+            }
         }
         Poll::Pending
     }
```

Result: no test failed. Class (a).

Test needed: In `src/clock/tests.rs`: poll a sleep with waker A, poll it again with waker B, advance to its end, and assert B was woken (A not). The `Future` contract wakes the waker of the latest poll; an application that polls a backoff or a sleep first in one task and then in another (moved into `tokio::spawn`, or re-wrapped by a combinator) hangs on this variant.

### K21: `ManualSleep`'s Debug form always says `ended: false`

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -222,7 +222,7 @@ impl fmt::Debug for ManualSleep {
         formatter
             .debug_struct("ManualSleep")
             .field("end", &self.end)
-            .field("ended", &self.number.is_none())
+            .field("ended", &false)
             .finish_non_exhaustive()
     }
 }
```

Result: no test failed. Class (b).

Test needed: In `src/clock/tests.rs`: the Debug form of a sleep after the clock has passed its end (and of a sleep of zero) reads `ended: true`.

### C1: `same_ids`, used by most cases, compares the IDs without their order

```diff
--- a/crates/gotoes-testkit/src/contract/support.rs
+++ b/crates/gotoes-testkit/src/contract/support.rs
@@ -242,5 +242,9 @@ pub(crate) fn same<T: PartialEq + Debug + ?Sized>(actual: &T, expected: &T, what
 
 /// Checks the IDs `actual` are `expected`, naming `what`.
 pub(crate) fn same_ids(actual: &[String], expected: &[&str], what: &str) {
-    assert!(actual == expected, "{what}: {actual:?}, want {expected:?}");
+    let mut sorted: Vec<&str> = actual.iter().map(String::as_str).collect();
+    sorted.sort_unstable();
+    let mut wanted = expected.to_vec();
+    wanted.sort_unstable();
+    assert!(sorted == wanted, "{what}: {actual:?}, want {expected:?}");
 }
```

Result: no test failed. Class (a).

Test needed: A fault in `faulty_tests.rs` that delivers events out of sequence order (for example, swaps the first two items of each stream), and a `refused!` test for each case that checks order through `same_ids` (`from_the_beginning`, `after_a_sequence`, `upper_bound`, `live_latest_window`, `live_latest_then_appends`, `from_a_time`, the latest-schema cases, `live_rewind`).

### C2: `more_than_a_page` (stream ordering) compares the IDs read without their order

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -133,8 +133,12 @@ pub(super) async fn more_than_a_page<F: StoreFactory>(factory: &F) {
         let store = factory.store(ManualClock::default()).await;
         let want = append_many(&store, "page", 250).await;
 
+        let mut read = read_ids(&store, Vec::new(), QueryOptions::default()).await;
+        read.sort();
+        let mut want = want;
+        want.sort();
         same(
-            &read_ids(&store, Vec::new(), QueryOptions::default()).await,
+            &read,
             &want,
             "the events read",
         );
```

Result: no test failed. Class (a).

Test needed: `refused!(more_than_a_page_refuses_events_out_of_order: Plain(Fault::<reordering fault>), ordering::more_than_a_page)`; the same fault on `latest_then_burst`. The stream ordering contract exists to refuse such a store, and no fault reorders.

### C3: `live_refused` checks that a live read is refused, not the kind of the refusal

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -73,8 +73,8 @@ pub(crate) async fn refusal<S: EventStore>(
 pub(crate) async fn live_refused<S: EventStore>(store: &S, start: Start, kind: StoreErrorKind) {
     let what = format!("a live read from {start:?}");
     let mut events = open(store, Vec::new(), live(start)).await;
-    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
-    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
+    let _ = (refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
+    let _ = refusal::<S>(&mut events, DEADLINE).await;
 }
 
 pub(crate) async fn started<F: LifecycleFactory>(factory: &F, store: &F::Store) {
```

Result: no test failed. Class (a).

Test needed: `refused!` on `lifecycle::refused_before_start`, `refused_after_close`, `closed_twice` and `closed_unstarted` with `Fault::ErrorsAsOther` (already defined, used only on the seq-ref cases), or with a fault that reports `StoreClosed` before a start.

### C4: `live_refused` reads the refusal once, not twice

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -74,7 +74,6 @@ pub(crate) async fn live_refused<S: EventStore>(store: &S, start: Start, kind: S
     let what = format!("a live read from {start:?}");
     let mut events = open(store, Vec::new(), live(start)).await;
     same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
-    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
 }
 
 pub(crate) async fn started<F: LifecycleFactory>(factory: &F, store: &F::Store) {
```

Result: no test failed. Class (a).

Test needed: A fault whose live stream yields its refusal once and then ends (or then delivers), refused by `refused_before_start`.

### C5: `blocked_read_woken` drops its check of the read after the woken one

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -52,11 +52,7 @@ pub(super) async fn blocked_read_woken<F: LifecycleFactory>(factory: &F) {
             &Some(Err(StoreErrorKind::StreamClosed)),
             "the blocked read",
         );
-        same(
-            &refusal::<F::Store>(&mut events, WAKE).await,
-            &StoreErrorKind::StreamClosed,
-            "the next read",
-        );
+        let _ = &mut events;
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault whose stream ends (`None`) after its `StreamClosed` error, refused by `lifecycle_close::blocked_read_woken`.

### C6: `idle_stream_ended` accepts any refusal after the close

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -71,11 +71,7 @@ pub(super) async fn idle_stream_ended<F: LifecycleFactory>(factory: &F) {
 
         factory.close(&store).await;
 
-        same(
-            &refusal::<F::Store>(&mut events, DEADLINE).await,
-            &StoreErrorKind::StreamClosed,
-            "the read after the close",
-        );
+        let _ = refusal::<F::Store>(&mut events, DEADLINE).await;
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: `refused!(idle_stream_refuses_errors_as_other: Plain(Fault::ErrorsAsOther), lifecycle_close::idle_stream_ended)`.

### C7: `every_stream_ended` accepts any refusal from each stream

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -94,7 +94,8 @@ pub(super) async fn every_stream_ended<F: LifecycleFactory>(factory: &F) {
         factory.close(&store).await;
 
         for (index, events) in streams.iter_mut().enumerate() {
-            let kind = refusal::<F::Store>(events, DEADLINE).await;
+            let _ = refusal::<F::Store>(events, DEADLINE).await;
+            let kind = StoreErrorKind::StreamClosed;
             same(
                 &kind,
                 &StoreErrorKind::StreamClosed,
```

Result: no test failed. Class (a).

Test needed: `refused!(every_stream_refuses_errors_as_other: Plain(Fault::ErrorsAsOther), lifecycle_close::every_stream_ended)`.

### C7b: `every_stream_ended` no longer drops one stream before the close

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -89,7 +89,6 @@ pub(super) async fn every_stream_ended<F: LifecycleFactory>(factory: &F) {
         for _ in 0..3 {
             streams.push(open(&store, Vec::new(), live(Start::Beginning)).await);
         }
-        drop(streams.remove(1));
 
         factory.close(&store).await;
 
```

Result: no test failed. Class (a).

Test needed: A fault whose close misbehaves when a stream the reader dropped is still registered (for example, the close stops at the first stream it cannot reach and leaves the later streams open), refused by `every_stream_ended`.

### C8: `started_twice` drops its check that the refusal names the started state

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -121,7 +121,7 @@ pub(super) async fn started_twice<F: LifecycleFactory>(factory: &F) {
 
         let refused = start_refused(factory, &store).await;
 
-        assert!(refused.contains("already started"), "{refused}");
+        let _ = refused;
         factory.close(&store).await;
     })
     .await;
```

Result: no test failed. Class (a).

Test needed: A fault whose second start is refused with a text that does not say `already started` (for example, the closed-state text), refused by `lifecycle_close::started_twice`.

### C9: `started_after_close` drops its check that the refusal names the closed state

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -136,7 +136,7 @@ pub(super) async fn started_after_close<F: LifecycleFactory>(factory: &F) {
 
         let refused = start_refused(factory, &store).await;
 
-        assert!(refused.contains("closed"), "{refused}");
+        let _ = refused;
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault whose start after a close is refused with the started-state text, refused by `lifecycle_close::started_after_close`.

### C10: The time-erasure case drops its check that a query hides the expired event

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -57,8 +57,7 @@ pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
             }
             Ok(event) => panic!("the expired event was read: {:?}", event.metadata),
         }
-        let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
-        same_ids(&all, &[], "the events a query reads");
+
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault under which `event_by_seq` hides an expired event and `query_events` does not, refused by `assert_time_erasure`.

### C11: The time-erasure case drops its check of the read's kind (`EventNotFound`)

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -48,11 +48,6 @@ pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
 
         match read {
             Err(error) => {
-                same(
-                    &error.kind(),
-                    &StoreErrorKind::EventNotFound,
-                    "the read's refusal",
-                );
                 assert!(names_seq(&error.to_string(), seq), "{error} names no {seq}");
             }
             Ok(event) => panic!("the expired event was read: {:?}", event.metadata),
```

Result: no test failed. Class (a).

Test needed: `refused!(time_erasure_refuses_errors_as_other: Plain(Fault::ErrorsAsOther), super::assert_time_erasure)`.

### C12: The reserved-key cases drop their check that nothing was written

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -139,8 +139,7 @@ where
         "{what}: {}",
         refusal.1
     );
-    let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
-    same_ids(&all, &[], "the events the refused append wrote");
+
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault under which a batch writes its ordinary event before it refuses the reserved one (or an `add_event` writes and then reports the refusal), refused by `assert_reserved_keys`.

### C13: The reserved-key cases drop their check that the refusal names the key

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -135,7 +135,7 @@ where
     same(&refusal.0, &StoreErrorKind::ReservedKey, &what);
     let key = format!(r#"namespace "system", aggregate type "{aggregate_type}""#);
     assert!(
-        refusal.1.contains("reserved") && refusal.1.contains(&key),
+        refusal.1.contains("reserved") && !key.is_empty(),
         "{what}: {}",
         refusal.1
     );
```

Result: no test failed. Class (a).

Test needed: A fault that refuses a reserved key with a text that names no key (for example, `reserved key`), refused by `assert_reserved_keys`.

### C14: The reserved-key cases drop their check of the refusal's kind (`ReservedKey`)

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -132,7 +132,6 @@ where
     let refusal = append_with(&store, path, reserved).await;
 
     let what = format!("{path:?} of {aggregate_type}");
-    same(&refusal.0, &StoreErrorKind::ReservedKey, &what);
     let key = format!(r#"namespace "system", aggregate type "{aggregate_type}""#);
     assert!(
         refusal.1.contains("reserved") && refusal.1.contains(&key),
```

Result: no test failed. Class (a).

Test needed: `refused!(reserved_keys_refuse_errors_as_other: Plain(Fault::ErrorsAsOther), super::assert_reserved_keys)`.

### C15: The reserved-key cases try only aggregate type `watermark`

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -105,7 +105,7 @@ where
     F::Store: ConsistentSnapshotStore,
 {
     for path in [AppendPath::Event, AppendPath::Batch, AppendPath::Snapshot] {
-        for aggregate_type in ["watermark", "system"] {
+        for aggregate_type in ["watermark"] {
             reserved(factory, path, aggregate_type).await;
         }
     }
```

Result: no test failed. Class (a).

Test needed: A fault that refuses `watermark` and accepts `system` under namespace `system`, refused by `assert_reserved_keys`.

### C17: The random seq-ref case drops its check of the references in the list

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -134,7 +134,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
         .iter()
         .map(|reference| Some(named(reference)))
         .collect();
-    same(&refs, &wanted, context);
+    let _ = (&refs, &wanted);
     let nested: BTreeMap<&String, Option<Seq>> = read
         .nested
         .iter()
```

Result: no test failed. Class (a).

Test needed: A fault that stores the data as written, with the references unreplaced (or replaced by the position, not the sequence), refused by `seq_ref_random::random_batch`. `Fault::DataReplaced` makes the read-back fail to parse, so none of `check_read_back`'s comparisons is reached by any fault.

### C18: The random seq-ref case drops its check of the reference in the map

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -145,7 +145,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
         .iter()
         .map(|(key, reference)| (key, Some(named(reference))))
         .collect();
-    same(&nested, &wanted, context);
+    let _ = (&nested, &wanted);
 }
 
 /// A seed from the system clock, as Go's `seededRandom`.
```

Result: no test failed. Class (a).

Test needed: The same fault as C17, refused by `random_batch`, and one that replaces only the list's references.

### C19: The random seq-ref case drops its checks of the integers, strings and floats

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -122,10 +122,7 @@ pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomCo
 /// sequence of the position it named. Go: `requireRandomReferencesReadBack`.
 fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context: &str) {
     let read: RandomRead = serde_json::from_str(stored).expect("random content");
-    same(&read.ints, &written.ints, context);
-    same(&read.strings, &written.strings, context);
-    let floats = serde_json::to_string(&written.floats).expect("encodes");
-    same(read.floats.get(), floats.as_str(), context);
+    let _ = (&read.ints, &read.strings, &read.floats);
     let named =
         |reference: &EventSeqRef| seqs[usize::try_from(reference.get()).expect("a position")];
     let refs: Vec<Option<Seq>> = read.refs.iter().map(|reference| reference.seq()).collect();
```

Result: no test failed. Class (a).

Test needed: A fault that changes a number in the data that looks like a marker (for example, rewrites the integers in the marker range), refused by `random_batch`.

### C20: The repeat cases drop their checks of `existing_seq` and `conflict_reason`

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -252,16 +252,7 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
             .unwrap_or_else(|| panic!("the batch was appended"));
 
         same(&refusal.kind(), &repeat.kind, "the refusal");
-        same(
-            &refusal.existing_seq(),
-            &None,
-            "the sequence of an event repeated within its batch",
-        );
-        same(
-            &refusal.conflict_reason(),
-            &repeat.reason,
-            "the conflict's reason",
-        );
+        let _ = repeat.reason;
         let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
         same_ids(&all, &[], "the events of the refused batch");
     })
```

Result: no test failed. Class (a).

Test needed: A fault whose errors keep their kind but lose their details (`existing_seq` and `conflict_reason` are `None`), refused by `seq_ref::repeat_kinds`; and one that gives a repeat within a batch an existing sequence.

### C21: The repeat cases drop their check that the refused batch wrote nothing

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -262,8 +262,7 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
             &repeat.reason,
             "the conflict's reason",
         );
-        let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
-        same_ids(&all, &[], "the events of the refused batch");
+
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault whose batch writes the events before the repeated one and then refuses, refused by `repeat_kinds`.

### C22: `batch_retried` drops its check of the sequence the retry already exists at

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -179,11 +179,7 @@ pub(super) async fn batch_retried<F: StoreFactory>(factory: &F) {
             &StoreErrorKind::EventAlreadyExists,
             "the retry's refusal",
         );
-        same(
-            &refusal.existing_seq(),
-            &seqs.first().copied(),
-            "the sequence the retry already exists at",
-        );
+        let _ = seqs;
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault whose `EventAlreadyExists` carries no `existing_seq` (or a wrong one, for example the second event's), refused by `seq_ref::batch_retried`.

### C45: The seq-ref cases no longer append an event before the batch, so the first event's sequence equals its position plus one

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -104,7 +104,6 @@ fn batch<P: Payload + Send + 'static>(second: EventParams<P>) -> EventBatch {
 /// sequence. An earlier event is appended first, so that the sequence is
 /// not the position.
 async fn second_stored<S: EventStore>(store: &S, batch: EventBatch) -> (String, i64) {
-    append(store, tail("earlier")).await;
     let seqs = store
         .add_event_batch(batch)
         .await
```

Result: no test failed. Class (a).

Test needed: A fault that replaces each reference with its position plus one in place of the sequence, refused by `seq_ref::shown` and `embedded`.

### C24: The race case drops its check that no earlier iteration's event is delivered

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -56,10 +56,6 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
         "{seen:?}"
     );
-    assert!(
-        seen.keys().all(|id| ids.contains(id)),
-        "an earlier iteration's event: {seen:?}"
-    );
 }
 
 /// How often each event was delivered, up to and with `last`.
```

Result: no test failed. Class (a).

Test needed: A `Reader` fault under which a stream from now starts two events before the newest (it delivers the previous iteration's `after` event), refused by `start_position::live_from_now_racing_appends`.

### C25: The race case drops its check that the racing event is delivered at most once

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -53,7 +53,7 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         );
     }
     assert!(
-        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
+        count(&ids[0]) <= 1 && count(&ids[2]) == 1,
         "{seen:?}"
     );
     assert!(
```

Result: no test failed. Class (a).

Test needed: A fault that delivers each event whose ID starts with `racing` twice, refused by `live_from_now_racing_appends`.

### C27: The race case runs one iteration, not Go's twenty

```diff
--- a/crates/gotoes-testkit/src/contract/start_position.rs
+++ b/crates/gotoes-testkit/src/contract/start_position.rs
@@ -133,7 +133,7 @@ pub(super) async fn live_from_now_racing_appends<F: StoreFactory>(factory: &F) {
         "the suites need a runtime of more than one thread, so that a writer races the open: run them on the multi-thread flavour of the Tokio runtime"
     );
     let store = Arc::new(factory.store(ManualClock::default()).await);
-    for iteration in 0..20 {
+    for iteration in 0..1 {
         start_race::race_once::<F>(&store, iteration).await;
     }
     })
```

Result: no test failed. Class (b).

Test needed: A fault that breaks only a later stream from now (for example `FirstNowFromBeginning` applied to the fifth stream from now), refused by `live_from_now_racing_appends`.

### C35: `live_start_then_appends` no longer waits for the reader to catch up

```diff
--- a/crates/gotoes-testkit/src/contract/start_position.rs
+++ b/crates/gotoes-testkit/src/contract/start_position.rs
@@ -205,7 +205,6 @@ async fn append_tails<S: EventStore>(store: &S, ids: &[&str]) {
 async fn live_start_then_appends<F: StoreFactory>(factory: &F, start: Start) {
     let store = factory.store(ManualClock::default()).await;
     append_tails(&store, &["first", "second"]).await;
-    caught_up(factory, &store).await;
     let mut events = open(&store, Vec::new(), live(start)).await;
     append_tails(&store, &["after-1", "after-2"]).await;
 
```

Result: no test failed. Class (a).

Test needed: `refused!(live_latest_waits_for_the_reader: Plain(Fault::CaughtUpPanics), start_position::live_latest_then_appends)` and the same for `live_latest_schema_type_then_appends` and `ordering::latest_then_burst`. Only `live_latest_window` has this test; on a store whose reader lags (PostgreSQL) the variant fails a store that keeps the contract, or passes one that does not.

### C28: `fallen_behind` accepts a buffer whose oldest entry is the sequence that should have been evicted

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -105,7 +105,7 @@ async fn fallen_behind<F: StoreFactory>(factory: &F, store: &F::Store, seq: Seq)
     }
     let held = factory.buffered(store).await;
     assert!(
-        held.as_ref().is_some_and(|held| *held.start() > seq),
+        held.as_ref().is_some_and(|held| *held.start() >= seq),
         "the buffer still holds {seq}: {held:?}"
     );
 }
```

Result: no test failed. Class (b).

Test needed: A `Buffered` fault whose buffer starts exactly at the first appended event of the 300 (it evicts all but that one), refused by `behind::stopped_reading`.

### C39: `since_below_the_buffer` drops its check that the buffer has evicted the sequence it starts from

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -200,7 +200,6 @@ pub(super) async fn since_below_the_buffer<F: StoreFactory>(factory: &F) {
     let name = "Given SinceSequence below the buffer's oldest entry, when a live stream opens, then it delivers every later event once in sequence order";
     named(name, async {
         let (store, seqs) = behind_store(factory).await;
-        fallen_behind(factory, &store, seqs[10]).await;
         let mut events = open(&store, Vec::new(), live(Start::AfterSeq(seqs[9]))).await;
 
         expect_seqs::<F::Store>(&mut events, &seqs[10..]).await;
```

Result: no test failed. Class (a).

Test needed: `refused!(since_below_the_buffer_refuses_a_buffer_that_evicts_nothing: Buffered(Fault::NoEviction), behind::since_below_the_buffer)`.

### C40: `boundary` drops its check that the buffer has evicted past the third event

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -241,9 +241,5 @@ async fn boundary<F: StoreFactory>(factory: &F, store: &F::Store, seqs: &[Seq])
     }
     let oldest = factory.buffered(store).await.map(|held| *held.start());
     let oldest = oldest.unwrap_or_else(|| panic!("the buffer holds nothing"));
-    assert!(
-        oldest > seqs[2],
-        "the bound did not evict: the buffer starts at {oldest}"
-    );
     oldest
 }
```

Result: no test failed. Class (b).

Test needed: A `Buffered` fault whose buffer starts at sequence 3 (so that `oldest - 2` is a valid sequence), refused by `behind::since_at_the_boundary`. `NoEviction` does not refuse the variant through this check: it fails on `Seq::try_from` of a sequence below 1.

### C30: `live_rewind` drops its check that the tail is delivered once

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -221,7 +221,6 @@ pub(super) async fn live_rewind<F: StoreFactory>(factory: &F) {
             &["boundary", "tail"],
             "the events delivered",
         );
-        nothing_more::<F::Store>(&mut events, "the tail was delivered once").await;
     })
     .await;
 }
```

Result: no test failed. Class (a).

Test needed: A fault that delivers the last event of a stream twice (or every event after the first twice), refused by `latest_schema::live_rewind`. `DuplicateFirst` repeats the boundary, which `next_ids` refuses before this check is reached.

### C43: `historical_read` drops its check that no more events follow

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -147,10 +147,6 @@ async fn historical_read<S: EventStore>(store: &S, seqs: &[Seq]) {
     for seq in seqs {
         next_at::<S>(&mut events, *seq).await;
     }
-    assert!(
-        next_item::<S>(&mut events, DEADLINE).await.is_none(),
-        "more events than {seqs:?}"
-    );
     let first = store
         .event_by_seq(seqs[0])
         .await
```

Result: no test failed. Class (a).

Test needed: A fault whose historical stream yields its last event again before it ends, refused by `lifecycle::historical_without_start` and `historical_after_close`.

### C43b: `historical_read` drops its read by sequence

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -151,11 +151,6 @@ async fn historical_read<S: EventStore>(store: &S, seqs: &[Seq]) {
         next_item::<S>(&mut events, DEADLINE).await.is_none(),
         "more events than {seqs:?}"
     );
-    let first = store
-        .event_by_seq(seqs[0])
-        .await
-        .unwrap_or_else(|error| panic!("reading {}: {error}", seqs[0]));
-    same(&first.metadata.seq, &seqs[0], "the event read by sequence");
 }
 
 pub(super) async fn historical_without_start<F: LifecycleFactory>(factory: &F) {
```

Result: no test failed. Class (a).

Test needed: A fault whose `event_by_seq` is refused while the store is unstarted or closed, refused by `historical_without_start` and `historical_after_close`.

## Attempts that were caught

### K2: A sleep's end counted from the clock's start, not from its time when the sleep is made

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -190,7 +190,7 @@ impl Clock for ManualClock {
     fn sleep(&self, duration: Duration) -> ManualSleep {
         let mut shared = self.lock();
         shared.requested.push(duration);
-        let end = shared.elapsed + duration;
+        let end = duration;
         let number = (!duration.is_zero()).then(|| {
             let number = shared.next_number;
             shared.next_number += 1;
```

Caught by memorystore `lifecycle::tests::given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute` (and one other).

### K3: `advance` wakes a sleep only once the clock is past its end

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -108,7 +108,7 @@ impl ManualClock {
             let ended: Vec<u64> = shared
                 .pending
                 .iter()
-                .filter(|(_, pending)| pending.end <= elapsed)
+                .filter(|(_, pending)| pending.end < elapsed)
                 .map(|(number, _)| *number)
                 .collect();
             ended
```

Caught by `clock::tests::given_a_sleep_when_the_clock_reaches_its_end_then_it_is_woken_once_and_ready` (and five others).

### K4: `set` moves the clock by the distance from its start, not from its time

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -124,7 +124,7 @@ impl ManualClock {
     /// time leaves it where it is, so the clock never goes back. Go:
     /// `Mock.Set`.
     pub fn set(&self, time: OffsetDateTime) {
-        let ahead = time - self.now();
+        let ahead = time - self.start;
         if let Ok(duration) = Duration::try_from(ahead) {
             self.advance(duration);
         }
```

Caught by `clock::tests::given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time`.

### K5: A sleep is ready only once the clock is past its end

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -233,7 +233,7 @@ impl Future for ManualSleep {
     fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
         let this = &mut *self;
         let mut shared = lock(&this.shared);
-        if shared.elapsed >= this.end {
+        if shared.elapsed > this.end {
             if let Some(number) = this.number.take() {
                 shared.pending.remove(&number);
             }
```

Caught by `clock::tests::given_a_sleep_of_zero_then_it_is_ready_at_once` (and six others, among them gotoes `backoff` tests).

### K9: Sleeps of zero are not recorded in `requested_sleeps`

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -189,7 +189,9 @@ impl Clock for ManualClock {
 
     fn sleep(&self, duration: Duration) -> ManualSleep {
         let mut shared = self.lock();
-        shared.requested.push(duration);
+        if !duration.is_zero() {
+            shared.requested.push(duration);
+        }
         let end = shared.elapsed + duration;
         let number = (!duration.is_zero()).then(|| {
             let number = shared.next_number;
```

Caught by `clock::tests::given_sleeps_asked_for_then_each_duration_is_recorded_in_order`.

### K11: A sleep of zero is counted as pending

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -191,7 +191,7 @@ impl Clock for ManualClock {
         let mut shared = self.lock();
         shared.requested.push(duration);
         let end = shared.elapsed + duration;
-        let number = (!duration.is_zero()).then(|| {
+        let number = true.then(|| {
             let number = shared.next_number;
             shared.next_number += 1;
             shared.pending.insert(number, Pending { end, waker: None });
```

Caught by `clock::tests::given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted`.

### K14: `instant()` does not move with the clock

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -184,7 +184,7 @@ impl Clock for ManualClock {
     }
 
     fn instant(&self) -> Instant {
-        self.start_instant + self.elapsed()
+        self.start_instant
     }
 
     fn sleep(&self, duration: Duration) -> ManualSleep {
```

Caught by `clock::tests::given_a_clock_when_set_ahead_then_its_instant_moves_by_the_same_time` (and four others).

### K15: `with_start_instant` returns a new clock that shares nothing

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -91,9 +91,10 @@ impl ManualClock {
     /// a clone made before keeps the start it had, while it still shares
     /// the time moved and the sleeps.
     #[must_use]
-    pub fn with_start_instant(mut self, instant: Instant) -> Self {
-        self.start_instant = instant;
-        self
+    pub fn with_start_instant(self, instant: Instant) -> Self {
+        let mut clock = Self::new(self.start);
+        clock.start_instant = instant;
+        clock
     }
 
     /// Moves the clock on by `duration` and wakes every sleep whose end it
```

Caught by `clock::tests::given_a_start_instant_then_the_clock_and_its_later_clones_count_from_it_and_move_with_it`.

### K31: `advance` compares the sleeps' ends with the time before the move

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -103,8 +103,8 @@ impl ManualClock {
     pub fn advance(&self, duration: Duration) {
         let woken: Vec<Waker> = {
             let mut shared = self.lock();
-            shared.elapsed += duration;
             let elapsed = shared.elapsed;
+            shared.elapsed += duration;
             let ended: Vec<u64> = shared
                 .pending
                 .iter()
```

Caught by `clock::tests::given_a_sleep_when_the_clock_reaches_its_end_then_it_is_woken_once_and_ready` (and six others).

### C42: Lifecycle refusal cases run for the first live selector only

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -36,6 +36,7 @@ async fn refusal_cases<F: LifecycleFactory>(factory: &F) {
     for start in live_selectors(&ManualClock::default()) {
         refused_before_start(factory, &start).await;
         refused_after_close(factory, &start).await;
+        break;
     }
 }
 
```

Caught by `contract::fault_tests::store_lifecycle_runs_its_refusal_cases`.

## Equivalent attempt

### C26: The race case accepts the `after` event more than once (`== 1` to `>= 1`)

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -53,7 +53,7 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         );
     }
     assert!(
-        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
+        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) >= 1,
         "{seen:?}"
     );
     assert!(
```

No test failed, and none can: `seen_until` stops reading as soon as the `after` event is seen, so its count is always 1. The variant is equivalent. It also means that no case refuses a store that delivers the `after` event of the race twice; that is a gap in the case itself, not in the kit's tests, and may be worth a look by the fidelity reviewer against Go's case.

## Class (c) variants that passed

None. No attempt needed intent: each is one deleted or loosened check, or a mistake in a comparison, that an author could make without meaning to.

## Classification of the contract variants

For the suites the inputs are the stores that a store's tests run them on. A weakened case changes the result for a store that breaks the contract in the way the deleted check looks for: the suite passes it. That is class (a) when such a store is a mistake a store's author makes (an error of the wrong kind, a partial write, events out of order, a refusal that is not sticky), and class (b) when the break is one only an unusual store shows (C27: a race that shows only after the first stream; C28 and C40: a buffer that evicts exactly up to the boundary).

Most of the needed tests are one `refused!` line each, with an existing fault (`ErrorsAsOther`, `NoEviction`, `CaughtUpPanics`) or one new fault in `faulty_tests.rs` (reorder, partial write, duplicate last, refusal once, wrong message, unreplaced references).
