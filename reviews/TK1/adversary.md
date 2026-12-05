Commit: 3dfe0b8d2be0995fb913ba80f6f13c774c1641f7
Verdict: capped

# Test adversary, slice TK1, round 2

Round 2 of 2; the cap applies. Base: c4c2ae5 (main), as in round 1. Worktree under the scratch directory. Every attempt was run with `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast`: the clock attempts on `-p gotoes-testkit -p gotoes-memorystore -p gotoes` (757 tests), the contract attempts on `-p gotoes-testkit` (141 tests; weakening a case cannot make the other crates' tests fail). The unchanged commit passes all 757.

## Round 1, in short

Round 1 (912c5d9, verdict fail) made 46 attempts: 10 caught, 35 passed (31 of class (a), 4 of class (b)), 1 equivalent. Two clock variants passed (K1, a sleep that keeps its first waker; K21, a constant in the sleep's Debug form) and 33 weakened contract cases passed, because the faults of `fault_tests.rs` were coarse and each case was refused by one or two of them. Commit bc9ebc6 answers it with new faults and 38 new `refused!` tests, and two clock tests.

## Summary

105 attempts: 59 caught, 45 passed (33 of class (a), 12 of class (b), none of class (c)), 1 equivalent.

**Round 1's variants, run again.** Round 1's C19 and C20 are split here into the checks they deleted (C19a to C19c, C20a and C20b), so there are 49. 42 are caught now, among them K1 and K21 and every order, kind, text, partial-write, race, catch-up and buffer variant. Six still pass:

- C13 (the reserved-key refusal need not name the key): the new fault's text, `the store refused`, fails the check for `reserved` that comes before the key check.
- C17, C18, C19a and C19b (the random case's checks of the list, the map, the integers and the strings): each of the four new `Changed` tests fails on the float check, whatever field its fault changes. `Fault::Changed` decodes the stored data into a `serde_json::Value` and writes it again, and without `serde_json`'s `float_roundtrip` that decode moves some floats by one unit in the last place. I printed the failure under C17: the list-of-references test failed on the floats of event 0. Each of the four passed in four runs of four.
- C40 (the boundary case's check that the buffer has evicted past the third event): no fault reaches it.

All six have one cause. `refused!` checks only that the case failed, not which check failed, so a test whose fault trips an earlier or unrelated check stands in for a check it does not reach. A `refused!` that also matches a part of the failure message (the check's `what` text) would have shown all six.

**New clock variants.** 12 attempts, 7 passed. `advance` may end or wake only the first of several sleeps that reach their end at once (K50, K61, class (a)): no test has two sleeps end on one move. `advance_to` may move by whole seconds only (K52, class (a)). The saturation the commit added to `advance` and `now()` has no test (K53, K54, class (b)), and neither has the clock's own Debug form beyond an unmoved clock with one sleep (K55, K56, class (b)).

**New contract variants.** 44 attempts, 32 passed (26 of class (a), 6 of class (b)). Round 1 tried mostly the deletion of a check. These attempts keep every check and weaken what the case sets up so that the check can be reached: an event or a clock move left out, a filter or a batch made smaller, a stream offset dropped. Each fault in `fault_tests.rs` still fails these cases, because each fault breaks the store more widely than the setup that was taken out. I counted a variant only when the whole public suite (`assert_store_lifecycle`, `assert_start_position`, ...) then passes a store broken in the way that setup was there to show, and no other case of the suite refuses that store. Examples: `closed_twice` that closes once (N8), the time cases at UTC in place of +09:00 and -07:00 (T1, A1), `live_within_an_interval` without its clock move (T6), `overlapping_branches` with one filter (LS4), and `since_at_the_boundary` without the offset that is the boundary itself (B5).

The verdict is `capped`: variants of class (a) and (b) still pass after the second round. Each is listed under "Entries for TIDY.md" with the test that would refuse it.

## Classification

For the clock, the inputs are an application's tests that use `ManualClock`. For the suites, they are the stores a store's tests run them on. A weakened case changes the result for a store broken in the way the case looks for, because the suite then passes it. That is class (a) when an author could plausibly write such a store (a close that panics when called twice, an offset dropped from a time, a channel drained before it reports its end) and class (b) when only an unusual store shows it (a refusal whose kind changes between two reads, a page size between 150 and 250, a race that shows in one stream in ten).

## Variants that passed, class (a)

### K50 (new): `advance` ends only the first of the sleeps whose end it reaches

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -113,6 +113,7 @@ impl ManualClock {
                 .collect();
             ended
                 .into_iter()
+                .take(1)
                 .filter_map(|number| shared.pending.remove(&number))
                 .filter_map(|pending| pending.waker)
                 .collect()
```

Result: no test failed. Class (a).

Two tasks that sleep to the same time (two retries of the same backoff, a deadline and a poll interval that coincide) are both due after one `advance`; on this variant the second stays pending and its task is never woken, so the application's test hangs. Every test advances past one sleep at a time.

Test needed: in `src/clock/tests.rs`, two sleeps of the same duration (and a third, shorter one), each polled with its own counting waker; one `advance` to their end wakes all three and `pending_sleeps()` is 0.

### K52 (new): `advance_to` moves the clock by whole seconds only

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -125,8 +125,8 @@ impl ManualClock {
     /// `Mock.Set`.
     pub fn advance_to(&self, time: OffsetDateTime) {
         let ahead = time - self.now();
-        if let Ok(duration) = Duration::try_from(ahead) {
-            self.advance(duration);
+        if let Ok(seconds) = u64::try_from(ahead.whole_seconds()) {
+            self.advance(Duration::from_secs(seconds));
         }
     }
 
```

Result: no test failed. Class (a).

`advance_to(expiry)`, where the expiry is `now() + 1500 ms` (a quote that expires in a time given in milliseconds), leaves the clock half a second short; `now()` reads the wrong time and a sleep to the expiry is not woken. The tests of `advance_to` use whole minutes and 7 s.

Test needed: in `src/clock/tests.rs`, `advance_to` a time 1.5 s (and 250 ms) ahead; `now()` reads that time and `instant()` has moved by the same.

### K61 (new): `advance` wakes only the first of the ended sleeps (it removes them all)

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -117,7 +117,7 @@ impl ManualClock {
                 .filter_map(|pending| pending.waker)
                 .collect()
         };
-        woken.into_iter().for_each(Waker::wake);
+        woken.into_iter().take(1).for_each(Waker::wake);
     }
 
     /// Moves the clock on to `time`; a `time` at or before the clock's
```

Result: no test failed. Class (a).

As K50, with the second sleep no longer pending but its task never woken.

Test needed: the test of K50.

### C13 (round 1): The reserved-key cases drop their check that the refusal names the key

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

Still passes. The new fault `ErrorTextReplaced` (`the store refused`) fails the check before it, `contains("reserved")`, so `reserved_keys_refuse_another_text` cannot tell whether the key is checked. A store whose refusal reads `reserved key` and names no key, or names `watermark` for both aggregate types, passes `assert_reserved_keys` on this variant.

Test needed: a fault whose refusal of a reserved key reads `the key is reserved` (it holds `reserved` and names no key), refused by `assert_reserved_keys`.

### C17 (round 1): The random seq-ref case drops its check of the references in the list

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -140,7 +140,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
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

Still passes, in four runs of four. `Fault::Changed(_)` decodes the stored data into a `serde_json::Value` and writes it again; the workspace's `serde_json` does not have `float_roundtrip`, so the decode moves some floats by one unit in the last place. The case then fails on its float check, at an event before (or at) the one the fault changed, whatever field the fault names. I printed the failure under this variant: `random_batch_reads_the_list_of_references` failed on the floats of event 0, not on the references. The four tests `random_batch_reads_the_{list_of_references,map_of_references,integers,strings}` therefore do not depend on the check they are named for. A store that writes the references in the list unreplaced, or replaced by the wrong sequence, passes `assert_seq_ref_encoding` on this variant.

Test needed: `Fault::Changed` changes the one entry in the stored text and leaves every other byte as stored (edit the `RawValue` text, or decode with `float_roundtrip`); and `refused!` for these four asserts that the failure message names the field's values (for example, that it holds the changed entry), so that a failure elsewhere does not count.

### C18 (round 1): The random seq-ref case drops its check of the reference in the map

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -151,7 +151,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
         .iter()
         .map(|(key, reference)| (key, Some(named(reference))))
         .collect();
-    same(&nested, &wanted, context);
+    let _ = (&nested, &wanted);
 }
 
 /// A seed from the system clock, as Go's `seededRandom`.
```

Result: no test failed. Class (a).

Still passes, in four runs of four, for the reason given under C17.

Test needed: as C17, for `random_batch_reads_the_map_of_references`.

### C19a (round 1): The random seq-ref case drops its check of the integers

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -124,7 +124,6 @@ pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomCo
 /// sequence of the position it named. Go: `requireRandomReferencesReadBack`.
 fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context: &str) {
     let read: RandomRead = serde_json::from_str(stored).expect("random content");
-    same(&read.ints, &written.ints, context);
     same(&read.strings, &written.strings, context);
     let floats: Vec<f64> = read
         .floats
```

Result: no test failed. Class (a).

Still passes, in four runs of four, for the reason given under C17. A store that rewrites integers in the marker range (the break the case exists for) passes on this variant.

Test needed: as C17, for `random_batch_reads_the_integers`.

### C19b (round 1): The random seq-ref case drops its check of the strings

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -125,7 +125,6 @@ pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomCo
 fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context: &str) {
     let read: RandomRead = serde_json::from_str(stored).expect("random content");
     same(&read.ints, &written.ints, context);
-    same(&read.strings, &written.strings, context);
     let floats: Vec<f64> = read
         .floats
         .iter()
```

Result: no test failed. Class (a).

Still passes, in four runs of four, for the reason given under C17.

Test needed: as C17, for `random_batch_reads_the_strings`.

### N3 (new): `delivered_while_started` appends and reads one event, not two

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -117,8 +117,6 @@ pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
             started(factory, &store).await;
             let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
             append_and_read::<F::Store>(&store, &mut events, "first").await;
-
-            append_and_read::<F::Store>(&store, &mut events, "second").await;
             factory.close(&store).await;
         },
     )
```

Result: no test failed. Class (a).

A store whose live stream delivers the first event appended and nothing after it (its waker is registered once) passes `assert_store_lifecycle`: no other lifecycle case reads two events live. `StopAfter(1)` would end historical reads too and is refused by `historical_without_start`, so the fault has to be live only.

Test needed: a fault under which a live stream delivers nothing after its first event, refused by `lifecycle::delivered_while_started`.

### N5 (new): `historical_read` reads as many events as appended, without comparing their sequences

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -138,11 +138,7 @@ async fn append_and_read<S: EventStore>(store: &S, events: &mut Events<S>, id: &
 
 /// Reads the next event of `events`, which must be the one at `seq`.
 async fn next_at<S: EventStore>(events: &mut Events<S>, seq: Seq) {
-    same(
-        &next_event::<S>(events, DEADLINE).await.metadata.seq,
-        &seq,
-        "the event delivered",
-    );
+    let _ = (next_event::<S>(events, DEADLINE).await, seq);
 }
 
 /// Go's `requireHistoricalRead`: a historical read returns exactly the
```

Result: no test failed. Class (a).

A store whose historical read before a start or after a close gives the right number of events, but the wrong ones or in another order (for example, newest first), passes `assert_store_lifecycle`. `SwapFirstTwo` would be refused by `delivered_while_started` first (it holds a live stream's first event back until a second comes), so the fault has to be historical only.

Test needed: a fault that yields a historical query's events newest first, refused by `lifecycle::historical_without_start` and `historical_after_close`.

### N6 (new): `historical_after_close` appends both events before the close

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -185,9 +185,8 @@ pub(super) async fn historical_after_close<F: LifecycleFactory>(factory: &F) {
             let store = factory.unstarted(ManualClock::default()).await;
             started(factory, &store).await;
             let first = append(&store, ordering("first", "a")).await;
-            factory.close(&store).await;
-
             let second = append(&store, ordering("second", "a")).await;
+            factory.close(&store).await;
 
             historical_read(&store, &[first, second]).await;
         },
```

Result: no test failed. Class (a).

A store that refuses appends once it is closed passes `assert_store_lifecycle`: no other lifecycle case appends after a close. Closing the writer with the store is a mistake a store's author makes.

Test needed: a fault under which `add_event` is refused after a close, refused by `lifecycle::historical_after_close`.

### N7 (new): `historical_without_start` starts the store first

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -168,6 +168,7 @@ pub(super) async fn historical_without_start<F: LifecycleFactory>(factory: &F) {
         "Given an unstarted store, when events are appended and read historically, then both work",
         async {
             let store = factory.unstarted(ManualClock::default()).await;
+            started(factory, &store).await;
 
             let first = append(&store, ordering("first", "a")).await;
             let second = append(&store, ordering("second", "a")).await;
```

Result: no test failed. Class (a).

A store that refuses historical queries before a start passes `assert_store_lifecycle` (appends before a start are still exercised by `refused_before_start`, historical reads are not).

Test needed: a fault under which a historical query of an unstarted store yields `StoreNotStarted`, refused by `lifecycle::historical_without_start`.

### N8 (new): `closed_twice` closes once

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -149,8 +149,6 @@ pub(super) async fn closed_twice<F: LifecycleFactory>(factory: &F) {
             started(factory, &store).await;
             factory.close(&store).await;
 
-            factory.close(&store).await;
-
             live_refused(&store, Start::Beginning, StoreErrorKind::StoreClosed).await;
         },
     )
```

Result: no test failed. Class (a).

A store whose second close panics (an `Option::take().unwrap()` of its stop channel) or waits for ever passes `assert_store_lifecycle`: every other case closes once.

Test needed: a fault under which the factory's second `close` panics, refused by `lifecycle_close::closed_twice`.

### N11 (new): `every_stream_ended` checks the first stream kept, not each

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -93,7 +93,7 @@ pub(super) async fn every_stream_ended<F: LifecycleFactory>(factory: &F) {
 
         factory.close(&store).await;
 
-        for (index, events) in streams.iter_mut().enumerate() {
+        for (index, events) in streams.iter_mut().enumerate().take(1) {
             let kind = refusal::<F::Store>(events, DEADLINE).await;
             same(
                 &kind,
```

Result: no test failed. Class (a).

A store whose close ends its live streams in order and stops at the first it cannot reach (the one the reader dropped, whose channel is closed: a `?` on the send) ends stream 0 and leaves stream 2 open. It passes `assert_store_lifecycle` on this variant. `DroppedStreamBlocksClose` blocks the whole close, so stream 0 fails too.

Test needed: a fault whose close ends only the streams opened before the first dropped one, refused by `lifecycle_close::every_stream_ended`.

### N12 (new): `idle_stream_ended` appends no unread event before the close

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -67,7 +67,6 @@ pub(super) async fn idle_stream_ended<F: LifecycleFactory>(factory: &F) {
         let store = factory.unstarted(ManualClock::default()).await;
         started(factory, &store).await;
         let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
-        append(&store, ordering("unread", "a")).await;
 
         factory.close(&store).await;
 
```

Result: no test failed. Class (a).

A store whose closed stream first delivers the events it holds and then reports `StreamClosed` passes `assert_store_lifecycle`: no other close case has an event in the stream when it closes. Draining a channel before reporting its end is a common shape.

Test needed: a fault under which a stream yields the events it holds before its `StreamClosed` error, refused by `lifecycle_close::idle_stream_ended`.

### O2 (new): `filtered_over_many` waits 5 s (`DEADLINE`) for each event, not 1 s

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -92,7 +92,7 @@ pub(super) async fn latest_then_burst<F: StoreFactory>(factory: &F) {
 /// Reads the next event of `events` within one second; it must be `id`
 /// at `seq`.
 async fn next_within_a_second<S: EventStore>(events: &mut Events<S>, id: &str, seq: Seq) {
-    let event = next_event::<S>(events, FILTERED_DELIVERY_BOUND).await;
+    let event = next_event::<S>(events, DEADLINE).await;
     same(
         &(event.metadata.id.as_str(), event.metadata.seq),
         &(id, seq),
```

Result: no test failed. Class (a).

A store whose filtered stream takes two or three seconds to step over 250 events it does not select (a PostgreSQL stream that polls every 100 ms and reads a short page each time) passes `assert_stream_ordering`. The 1 s bound is the case's point; nothing shows it is kept.

Test needed: a fault that delays each event a filtered live stream yields by 1.5 s when it follows more than 100 skipped sequences, refused by `ordering::filtered_over_many`.

### O3 (new): `more_than_a_page` appends 50 events, not 250

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -131,7 +131,7 @@ pub(super) async fn more_than_a_page<F: StoreFactory>(factory: &F) {
     let name = "Given more events than one page, when queried historically, then every event is returned once in sequence order";
     named(name, async {
         let store = factory.store(ManualClock::default()).await;
-        let want = append_many(&store, "page", 250).await;
+        let want = append_many(&store, "page", 50).await;
 
         same(
             &read_ids(&store, Vec::new(), QueryOptions::default()).await,
```

Result: no test failed. Class (a).

A store whose historical query stops after its first page (100 or 200 events) passes `assert_stream_ordering`: the other two cases read live. The faults on this case (`DuplicateFirst`, `SwapFirstTwo`) fail at any size.

Test needed: `refused!(more_than_a_page_reads_past_the_first_page: Plain(Fault::StopAfter(200)), ordering::more_than_a_page)`.

### O4 (new): `latest_then_burst` no longer waits for the reader

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -69,7 +69,6 @@ pub(super) async fn latest_then_burst<F: StoreFactory>(factory: &F) {
     named(name, async {
         let store = factory.store(ManualClock::default()).await;
         let window = old_then_window(&store).await;
-        caught_up(factory, &store).await;
         let two = NonZeroU32::new(2).expect("not zero");
         let mut events = open(&store, Vec::new(), live(Start::LatestN(two))).await;
         same(
```

Result: no test failed. Class (a).

Round 1's C35 named `latest_then_burst` as well as the `start_position` cases; only `live_latest_then_appends` was given the test. On a store whose reader lags (PostgreSQL), the variant fails a store that keeps the contract or passes one whose window is wrong.

Test needed: `refused!(latest_then_burst_waits_for_the_reader: Plain(Fault::CaughtUpPanics), ordering::latest_then_burst)`.

### R1 (new): The race case drops its check that the event before is delivered at most once

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -86,7 +86,7 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         );
     }
     assert!(
-        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
+        count(&ids[1]) <= 1 && count(&ids[2]) == 1,
         "{seen:?}"
     );
     assert!(
```

Result: no test failed. Class (a).

On a store that starts from its reader's position (`NowStart::AfterReaderPosition`, the PostgreSQL store), the event before the open may come once; a store that delivers it twice (the duplicate at the reader-position boundary that the case is named for) passes `assert_start_position`. On a store that starts after its newest event the earlier check (count 0) still holds.

Test needed: a `Reader` fault under which a live stream from now delivers the newest event before it twice, refused by `start_position::live_from_now_racing_appends`.

### T1 (new): The time cases write their boundary at UTC, not at +09:00 and -07:00

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -45,7 +45,8 @@ async fn earlier_and_boundary<F: StoreFactory>(
     clock.advance(BETWEEN_APPENDS);
     let boundary = append(&store, tail("boundary")).await;
     let created = created(&store, boundary).await;
-    (store, created.to_offset(offset))
+    let _ = offset;
+    (store, created)
 }
 
 async fn created<S: EventStore>(store: &S, seq: Seq) -> OffsetDateTime {
```

Result: no test failed. Class (a).

A store that compares a `Start::Time` by its wall-clock reading and drops its offset (a time written into SQL as text, or `to_offset` forgotten) passes `assert_start_position`: the interval cases compute their time from the clock and carry no offset. The offsets are why Go writes the boundary at +09:00 and -07:00.

Test needed: a fault that reads a `Start::Time`'s wall clock as UTC (`replace_offset(UtcOffset::UTC)`), refused by `start_time::from_a_time` and `live_from_a_time`.

### T4 (new): `live_from_a_time` reads the event from history and not the live one

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -79,12 +79,6 @@ pub(super) async fn live_from_a_time<F: StoreFactory>(factory: &F) {
             &["boundary"],
             "the event read from history",
         );
-        append(&store, tail("live")).await;
-        same_ids(
-            &next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await,
-            &["live"],
-            "the event read live",
-        );
     })
     .await;
 }
```

Result: no test failed. Class (a).

A store whose live query from a time delivers the history and then nothing (it is served as historical) passes `assert_start_position`; `LiveAsHistorical` is not tried on this case.

Test needed: `refused!(live_from_a_time_hands_off_to_live: Plain(Fault::LiveAsHistorical), start_time::live_from_a_time)`.

### T6 (new): `live_within_an_interval` does not move the clock after the open

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -112,7 +112,6 @@ pub(super) async fn live_within_an_interval<F: StoreFactory>(factory: &F) {
         let store = factory.store(clock.clone()).await;
         append(&store, tail("in-window-at-query-start")).await;
         let mut events = open(&store, Vec::new(), live(Start::Interval(INTERVAL_WINDOW))).await;
-        clock.advance(INTERVAL_WAIT);
 
         let first = next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await;
         same_ids(
```

Result: no test failed. Class (a).

A store whose live interval query works out its cut-off again from the clock at each poll (the cut-off slides) passes `assert_start_position`. The move is what the case is named for.

Test needed: a fault under which a live `Start::Interval` query yields nothing older than the interval before the clock's time at each poll, refused by `start_time::live_within_an_interval`.

### LS3 (new): `boundary_type_not_in_the_filter` filters by owner only

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -199,7 +199,7 @@ pub(super) async fn boundary_type_not_in_the_filter<F: StoreFactory>(factory: &F
             Step::Boundary("boundary", "scope-a", "rollup"),
             Step::Tail("tail", "scope-a", "domain"),
         ];
-        let tails_of_a = owned_by("scope-a").with_schema_types([Tail::SCHEMA_TYPE]);
+        let tails_of_a = owned_by("scope-a");
 
         let read = rewound(factory, &steps, vec![tails_of_a]).await;
 
```

Result: no test failed. Class (a).

A store that applies the query's schema types to the boundary too (so the boundary is left out when its type is not in the filter) passes `assert_latest_schema_type`: no other case has a schema-type filter.

Test needed: a fault under which the boundary event must match a filter's schema types, refused by `latest_schema::boundary_type_not_in_the_filter`.

### LS4 (new): `overlapping_branches` queries with one filter

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -179,10 +179,8 @@ pub(super) async fn overlapping_branches<F: StoreFactory>(factory: &F) {
             Step::Boundary("boundary", "scope-a", "shared"),
             Step::Tail("tail", "scope-a", "shared"),
         ];
-        let filters = vec![
-            owned_by("scope-a"),
-            Filter::default().with_namespace("shared"),
-        ];
+        let filters = vec![owned_by("scope-a")];
+        let _ = Filter::default();
 
         let read = rewound(factory, &steps, filters).await;
 
```

Result: no test failed. Class (a).

A store that reads each filter's branch and joins them without removing an event two branches share passes `assert_latest_schema_type`: the other case of two filters has branches with no event in common. `DuplicateFirst` fails the case whether the branches overlap or not.

Test needed: a fault under which an event that matches two filters is yielded once for each, refused by `latest_schema::overlapping_branches`.

### LS6 (new): `live_rewind` appends the tail before the stream is opened

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -212,9 +212,9 @@ pub(super) async fn live_rewind<F: StoreFactory>(factory: &F) {
     let name = "Given a live rewind query when an event is appended after boundary resolution then it is delivered exactly once";
     named(name, async {
         let store = store_with(factory, &[Step::Boundary("boundary", "scope-a", "rollup")]).await;
-        let mut events = open(&store, vec![owned_by("scope-a")], live(rewind())).await;
         let tail = contract_event("tail", "scope-a", "domain", "a", Tail::default());
         append(&store, tail).await;
+        let mut events = open(&store, vec![owned_by("scope-a")], live(rewind())).await;
 
         same_ids(
             &next_ids::<F::Store>(&mut events, 2, START_DEADLINE).await,
```

Result: no test failed. Class (a).

The case is about an event appended after the boundary is resolved. On this variant the tail is history, so a store that delivers an event appended between the open and its first read twice (once from the table and once live) passes `assert_latest_schema_type`. `DuplicateSecond` duplicates the tail wherever it comes from.

Test needed: a fault under which a live stream yields twice each event appended after its open and before its first read, refused by `latest_schema::live_rewind`.

### A1 (new): Time erasure writes its expiry at UTC, not at +09:00

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -37,7 +37,8 @@ pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
         let clock = ManualClock::default();
         let store = factory.store(clock.clone()).await;
         let in_tokyo = UtcOffset::from_hms(9, 0, 0).expect("an offset");
-        let expires_at = (clock.now() - Duration::from_mins(1)).to_offset(in_tokyo);
+        let _ = in_tokyo;
+        let expires_at = clock.now() - Duration::from_mins(1);
         let seq = append(
             &store,
             tail("expired-non-UTC").with_erasure(ErasureConfig::at(expires_at)),
```

Result: no test failed. Class (a).

A store that compares an expiry by its wall-clock reading and drops its offset passes `assert_time_erasure` on this variant: the case's name is "expressed in a non-UTC location".

Test needed: a fault that writes the expiry's wall clock as UTC (`replace_offset(UtcOffset::UTC)`), refused by `assert_time_erasure`.

### A6 (new): The snapshot case accepts an ordinary append that is refused

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -216,7 +216,7 @@ where
                     *appended
                         .lock()
                         .unwrap_or_else(std::sync::PoisonError::into_inner) =
-                        Some(matches!(finished, Ok(Ok(true))));
+                        Some(matches!(finished, Ok(Ok(_))));
                     Ok::<_, Infallible>(ordering("built", "rollup"))
                 }
             })
```

Result: no test failed. Class (a).

A store that refuses an ordinary append while a snapshot builder runs (it reports busy, where it should neither wait nor refuse) passes `assert_snapshot_append`. `SnapshotLocks` makes the append wait, which this variant still refuses.

Test needed: a fault under which an append made while a snapshot builder runs is refused, refused by `assert_snapshot_append`.

### A7 (new): The snapshot case does not check that the snapshot append succeeded

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -222,11 +222,7 @@ where
             })
             .await;
 
-        assert!(
-            built.is_ok(),
-            "the snapshot append failed: {:?}",
-            built.err().map(|e| e.to_string())
-        );
+        let _ = built;
         let appended = appended
             .into_inner()
             .unwrap_or_else(std::sync::PoisonError::into_inner);
```

Result: no test failed. Class (a).

A store whose snapshot append runs the builder and then fails to write passes `assert_snapshot_append`.

Test needed: a fault under which `append_event_from_snapshot` returns an error after its builder, refused by `assert_snapshot_append`.

### A8 (new): The reserved-key batch holds the reserved event alone

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -159,7 +159,7 @@ where
             .map(|_| ())
             .map_err(|e| (e.kind(), e.to_string())),
         AppendPath::Batch => {
-            let batch: EventBatch = [ordering("ordinary", "a"), params()].into_iter().collect();
+            let batch: EventBatch = [params()].into_iter().collect();
             store
                 .add_event_batch(batch)
                 .await
```

Result: no test failed. Class (a).

A store that checks the reserved key of a batch's first event only passes `assert_reserved_keys` on this variant: Go's batch puts an ordinary event first for that reason.

Test needed: a fault under which a batch checks the reserved key of its first event only (and writes the rest), refused by `assert_reserved_keys`.

### B5 (new): `since_at_the_boundary` opens from two and zero below the buffer's oldest entry, not from one

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -219,7 +219,7 @@ pub(super) async fn since_at_the_boundary<F: StoreFactory>(factory: &F) {
         let (store, seqs) = behind_store(factory).await;
         let oldest = boundary(factory, &store, &seqs).await;
         let mut streams = Vec::new();
-        for offset in [2, 1, 0] {
+        for offset in [2, 0] {
             let since = Seq::try_from(oldest.get() - offset).expect("a sequence above the third");
             streams.push((
                 since,
```

Result: no test failed. Class (a).

Offset 1, one below the oldest entry, is the boundary itself: the stream's next event is the buffer's first. A store with an off-by-one there (it serves `since = oldest - 1` from the buffer and drops or repeats the event at `oldest`) passes `assert_behind_consumer`. `BelowBufferTwice` fires for offset 2 as well, so it refuses this variant through offset 2.

Test needed: a `Buffered` fault under which only a stream from exactly one below the buffer's oldest entry yields its first event twice, refused by `behind::since_at_the_boundary`.

### B7 (new): `since_below_the_buffer` does not append and read after catching up

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -208,7 +208,6 @@ pub(super) async fn since_below_the_buffer<F: StoreFactory>(factory: &F) {
         let mut events = open(&store, Vec::new(), live(Start::AfterSeq(seqs[9]))).await;
 
         expect_seqs::<F::Store>(&mut events, &seqs[10..]).await;
-        append_and_read(&store, &mut events, "after").await;
     })
     .await;
 }
```

Result: no test failed. Class (a).

A store whose stream from below the buffer reads the table and then never goes live (it delivers nothing appended later) passes `assert_behind_consumer`: in `since_at_the_boundary` the event `after` is appended before the first read, so it comes from the table, and the other two cases open from the beginning.

Test needed: a fault under which a live stream opened from below the buffer delivers nothing appended after its first read, refused by `behind::since_below_the_buffer`.

### B8 (new): `since_at_the_boundary` does not want the event appended after the open

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -230,7 +230,7 @@ pub(super) async fn since_at_the_boundary<F: StoreFactory>(factory: &F) {
 
         for (since, events) in &mut streams {
             let mut want: Vec<Seq> = seqs.iter().copied().filter(|seq| seq > since).collect();
-            want.extend(&after);
+            let _ = &after;
             expect_seqs::<F::Store>(events, &want).await;
         }
     })
```

Result: no test failed. Class (a).

A store whose streams opened at the boundary leave out an event appended after the open (they serve the buffer's state at the open) passes `assert_behind_consumer`.

Test needed: a fault under which a live stream from a sequence delivers nothing appended after its open, refused by `behind::since_at_the_boundary`.

### SR10 (new): `repeat_kinds` tries the first two repeats only, not the literal ones

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -231,7 +231,7 @@ pub(super) async fn repeat_kinds<F: StoreFactory>(factory: &F) {
             reason: Some(IdempotencyConflictReason::PayloadDiffers),
         },
     ];
-    for repeat in repeats {
+    for repeat in repeats.into_iter().take(2) {
         repeated(factory, repeat).await;
     }
 }
```

Result: no test failed. Class (a).

A store that compares an event repeated in its batch after it has replaced its references, not as written, passes `assert_seq_ref_encoding`: the literal `{"batch_index": 0}` then differs from the replaced reference and is refused as a conflict, which only the third repeat checks. `ErrorsAsOther`, `NoConflictReason` and the other faults fail at the first or second repeat.

Test needed: a fault under which a batch's repeated event is compared with its references replaced by sequences, refused by `seq_ref::repeat_kinds`.

## Variants that passed, class (b)

### K53 (new): `advance` adds without saturating

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -103,7 +103,7 @@ impl ManualClock {
     pub fn advance(&self, duration: Duration) {
         let woken: Vec<Waker> = {
             let mut shared = self.lock();
-            shared.elapsed = shared.elapsed.saturating_add(duration);
+            shared.elapsed += duration;
             let elapsed = shared.elapsed;
             let ended: Vec<u64> = shared
                 .pending
```

Result: no test failed. Class (b).

`advance(Duration::MAX)` after any earlier move panics on overflow. The commit made `advance` saturate, but the only test of the saturation is a sleep of `Duration::MAX` (`given_the_longest_sleep_...`), which saturates in `sleep`, not in `advance`. No application moves a clock by 584 billion years.

Test needed: in `src/clock/tests.rs`, advance by 1 s and then by `Duration::MAX`; the clock does not panic, a pending sleep is woken, and `now()` reads the latest time `OffsetDateTime` holds (this test also refuses K54).

### K54 (new): `now()` adds without saturating

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -180,8 +180,7 @@ impl Clock for ManualClock {
     type Sleep = ManualSleep;
 
     fn now(&self) -> OffsetDateTime {
-        let elapsed = time::Duration::try_from(self.elapsed()).unwrap_or(time::Duration::MAX);
-        self.start.saturating_add(elapsed)
+        self.start + self.elapsed()
     }
 
     fn instant(&self) -> Instant {
```

Result: no test failed. Class (b).

`now()` panics once the clock has moved past the year 9999. The commit made `now()` saturate, and no test moves the clock that far.

Test needed: the test of K53.

### K55 (new): The clock's Debug form counts the sleeps asked for, not those pending

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -171,7 +171,7 @@ impl fmt::Debug for ManualClock {
         formatter
             .debug_struct("ManualClock")
             .field("now", &self.now())
-            .field("pending_sleeps", &self.pending_sleeps())
+            .field("pending_sleeps", &self.requested_sleeps().len())
             .finish()
     }
 }
```

Result: no test failed. Class (b).

A clock with a sleep that has ended or been dropped shows the wrong count. The one Debug test makes one sleep, which is both asked for and pending.

Test needed: in `src/clock/tests.rs`, the Debug form of a clock after one sleep is dropped and another made reads `pending_sleeps: 1`.

### K56 (new): The clock's Debug form shows its start, not its time

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -170,7 +170,7 @@ impl fmt::Debug for ManualClock {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
         formatter
             .debug_struct("ManualClock")
-            .field("now", &self.now())
+            .field("now", &self.start)
             .field("pending_sleeps", &self.pending_sleeps())
             .finish()
     }
```

Result: no test failed. Class (b).

A clock that has been moved shows the time it started at. The one Debug test does not move the clock.

Test needed: the Debug form of a clock advanced by 90 s shows the start plus 90 s.

### C40 (round 1): `boundary` drops its check that the buffer has evicted past the third event

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -245,9 +245,5 @@ async fn boundary<F: StoreFactory>(factory: &F, store: &F::Store, seqs: &[Seq])
         Buffer::Holding(held) => *held.start(),
         Buffer::Empty => panic!("the buffer holds nothing"),
     };
-    assert!(
-        oldest > seqs[2],
-        "the bound did not evict: the buffer starts at {oldest}"
-    );
     oldest
 }
```

Result: no test failed. Class (b).

Still passes. No test runs `since_at_the_boundary` on a buffer that evicts too little: `BelowBufferTwice` evicts as the fake buffer always does, and `IgnoreStart` fails on the sequences delivered. A store whose buffer evicts only the first two of the 300 events passes `since_at_the_boundary` on this variant, which then checks nothing about a boundary.

Test needed: a `Buffered` fault whose buffer starts at sequence 3, refused by `behind::since_at_the_boundary`.

### N1 (new): `live_refused` checks the kind of the second refusal only

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -73,7 +73,7 @@ pub(crate) async fn refusal<S: EventStore>(
 pub(crate) async fn live_refused<S: EventStore>(store: &S, start: Start, kind: StoreErrorKind) {
     let what = format!("a live read from {start:?}");
     let mut events = open(store, Vec::new(), live(start)).await;
-    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
+    let _ = refusal::<S>(&mut events, DEADLINE).await;
     same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
 }
 
```

Result: no test failed. Class (b).

The first read must still be an error, but of any kind. A store whose first live read is refused as `Other` (or `StoreClosed` before a start) and whose second is refused as it should be passes `assert_store_lifecycle`; every case that checks a refusal goes through `live_refused`. Few stores change the kind of a refusal between two reads.

Test needed: a fault whose stream's first error is of kind `Other` and whose later errors keep their kind, refused by `lifecycle::refused_before_start`.

### N4 (new): `append_and_read` (lifecycle) compares the ID delivered, not the sequence

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -129,11 +129,8 @@ pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
 async fn append_and_read<S: EventStore>(store: &S, events: &mut Events<S>, id: &str) {
     let seq = append(store, ordering(id, "a")).await;
     let event = next_event::<S>(events, DEADLINE).await;
-    same(
-        &(event.metadata.id.as_str(), event.metadata.seq),
-        &(id, seq),
-        "the event delivered",
-    );
+    let _ = seq;
+    same(&event.metadata.id.as_str(), &id, "the event delivered");
 }
 
 /// Reads the next event of `events`, which must be the one at `seq`.
```

Result: no test failed. Class (b).

A store whose live stream gives an event a sequence other than the one `add_event` returned passes `delivered_while_started`. A store whose `add_event` returns the wrong sequence for every read is still refused by `historical_without_start`; only a store whose live path alone carries the wrong sequence passes the suite.

Test needed: a fault that adds one to the sequence of each event a live stream yields, refused by `lifecycle::delivered_while_started`.

### N10 (new): `started_twice` accepts a refusal that says `started`, not `already started`

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -121,7 +121,7 @@ pub(super) async fn started_twice<F: LifecycleFactory>(factory: &F) {
 
         let refused = start_refused(factory, &store).await;
 
-        assert!(refused.contains("already started"), "{refused}");
+        assert!(refused.contains("started"), "{refused}");
         factory.close(&store).await;
     })
     .await;
```

Result: no test failed. Class (b).

A second start refused with the text of a first-start failure (`store not started`) passes. `StartRefusalText` (`refused`) fails both forms.

Test needed: a fault whose second start is refused as `store not started`, refused by `lifecycle_close::started_twice`.

### O5 (new): `filtered_over_many` puts 25 events, not 250, before the second match

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -110,7 +110,7 @@ pub(super) async fn filtered_over_many<F: StoreFactory>(factory: &F) {
                 .with_aggregate_ids(["match"]),
         ];
         let first = append(&store, ordering("match-1", "match")).await;
-        let second = after_others(&store, 250, "match-2").await;
+        let second = after_others(&store, 25, "match-2").await;
         let mut events = open(&store, matching, live(Start::Beginning)).await;
 
         next_within_a_second::<F::Store>(&mut events, "match-1", first).await;
```

Result: no test failed. Class (b).

The third match still follows 150 others. A store that stops looking for a match after one page of 200 events it does not select (and so misses the second match) passes. Only a page size between 150 and 250 shows it.

Test needed: a fault under which a filtered live stream skips at most 200 sequences per poll and stops polling when a poll finds none, refused by `ordering::filtered_over_many`.

### R3 (new): The race case runs two iterations, not twenty

```diff
--- a/crates/gotoes-testkit/src/contract/start_position.rs
+++ b/crates/gotoes-testkit/src/contract/start_position.rs
@@ -133,7 +133,7 @@ pub(super) async fn live_from_now_racing_appends<F: StoreFactory>(factory: &F) {
         "the suites need a runtime of more than one thread, so that a writer races the open: run them on the multi-thread flavour of the Tokio runtime"
     );
     let store = Arc::new(factory.store(ManualClock::default()).await);
-    for iteration in 0..20 {
+    for iteration in 0..2 {
         start_race::race_once::<F>(&store, iteration).await;
     }
     })
```

Result: no test failed. Class (b).

`racing_appends_refuse_an_earlier_iterations_event` now refuses one iteration (C27), but every fault is deterministic, so two iterations refuse them all. A race that shows in one stream from now in ten passes this variant most of the time.

Test needed: a fault that breaks only the tenth or a later stream from now (for example, `FirstNowFromBeginning` applied to the tenth), refused by `live_from_now_racing_appends`.

### SR3 (new): The random case reads back the first 20 events of 200

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -188,7 +188,7 @@ pub(crate) async fn random_batch<F: StoreFactory>(factory: &F) {
             .unwrap_or_else(|error| panic!("seed {seed}: {error}"));
 
         same(&seqs.len(), &BATCH_SIZE, &format!("seed {seed}"));
-        for (position, written) in contents.iter().enumerate() {
+        for (position, written) in contents.iter().enumerate().take(20) {
             let stored = gotoes::EventStore::event_by_seq(&store, seqs[position])
                 .await
                 .unwrap_or_else(|error| panic!("seed {seed}, event {position}: {error}"));
```

Result: no test failed. Class (b).

A store whose reference replacement breaks after the twentieth event of a batch (a fixed-size table of positions, or two-digit positions) passes `assert_seq_ref_encoding`. Every `Changed` fault changes every event, so the first event that has the field fails.

Test needed: a fault that changes the stored data of the 150th event of a batch only, refused by `seq_ref_random::random_batch`.

### SR4 (new): The random case's batch holds 20 events, not 200

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -18,7 +18,7 @@ use crate::{ManualClock, StoreFactory};
 
 /// Go's `randomSeqRefBatchSize`: long enough to hold hundreds of
 /// references and thousands of random integers.
-const BATCH_SIZE: usize = 200;
+const BATCH_SIZE: usize = 20;
 
 /// Go's `SeqRefRandom`: integers across the marker range, strings of
 /// digits, and references in a list and in a map.
```

Result: no test failed. Class (b).

As SR3: a store that breaks only in long batches passes.

Test needed: the test of SR3.

## Class (c) variants that passed

None. Each variant is one deleted, loosened or moved line, or a smaller number, that an author could write without meaning to.

## Equivalent variant

### C26 (round 1): The race case accepts the `after` event more than once

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -86,7 +86,7 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         );
     }
     assert!(
-        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
+        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) >= 1,
         "{seen:?}"
     );
     assert!(
```

No test failed, and none can: `seen_until` stops reading as soon as the `after` event is seen, so its count is always 1. As in round 1, no case refuses a store that delivers the `after` event twice; that is a gap in the case (Go's case reads the same way), for the fidelity reviewer.

## Variants that were caught

### K1 (round 1): A sleep keeps the waker of its first poll

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -244,7 +244,9 @@ impl Future for ManualSleep {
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

Caught by `clock::tests::given_a_sleep_polled_by_two_tasks_when_it_ends_then_the_last_task_is_woken`.

### K21 (round 1): `ManualSleep`'s Debug form always says `ended: false`

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -223,7 +223,7 @@ impl fmt::Debug for ManualSleep {
         formatter
             .debug_struct("ManualSleep")
             .field("end", &self.end)
-            .field("ended", &self.number.is_none())
+            .field("ended", &false)
             .finish_non_exhaustive()
     }
 }
```

Caught by `clock::tests::given_an_ended_sleep_then_its_debug_form_says_it_ended`.

### K2 (round 1): A sleep's end counted from the clock's start

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -191,7 +191,7 @@ impl Clock for ManualClock {
     fn sleep(&self, duration: Duration) -> ManualSleep {
         let mut shared = self.lock();
         shared.requested.push(duration);
-        let end = shared.elapsed.saturating_add(duration);
+        let end = duration;
         let number = (!duration.is_zero()).then(|| {
             let number = shared.next_number;
             shared.next_number += 1;
```

Caught by `gotoes-memorystore / lifecycle::tests::given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`, `gotoes-memorystore / lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute`.

### K3 (round 1): `advance` wakes a sleep only once the clock is past its end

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

Caught by `gotoes-memorystore / lifecycle::tests::given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`, `gotoes-memorystore / lifecycle::tests::given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing`, `gotoes-memorystore / lifecycle::tests::given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed` (and 4 more).

### K4 (round 1): `advance_to` moves the clock by the distance from its start

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -124,7 +124,7 @@ impl ManualClock {
     /// time leaves it where it is, so the clock never goes back. Go:
     /// `Mock.Set`.
     pub fn advance_to(&self, time: OffsetDateTime) {
-        let ahead = time - self.now();
+        let ahead = time - self.start;
         if let Ok(duration) = Duration::try_from(ahead) {
             self.advance(duration);
         }
```

Caught by `clock::tests::given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time`.

### K5 (round 1): A sleep is ready only once the clock is past its end

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -234,7 +234,7 @@ impl Future for ManualSleep {
     fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
         let this = &mut *self;
         let mut shared = lock(&this.shared);
-        if shared.elapsed >= this.end {
+        if shared.elapsed > this.end {
             if let Some(number) = this.number.take() {
                 shared.pending.remove(&number);
             }
```

Caught by `gotoes-memorystore / lifecycle::tests::given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`, `gotoes-memorystore / lifecycle::tests::given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing`, `gotoes-memorystore / lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then` (and 5 more).

### K9 (round 1): Sleeps of zero are not recorded in `requested_sleeps`

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -190,7 +190,9 @@ impl Clock for ManualClock {
 
     fn sleep(&self, duration: Duration) -> ManualSleep {
         let mut shared = self.lock();
-        shared.requested.push(duration);
+        if !duration.is_zero() {
+            shared.requested.push(duration);
+        }
         let end = shared.elapsed.saturating_add(duration);
         let number = (!duration.is_zero()).then(|| {
             let number = shared.next_number;
```

Caught by `clock::tests::given_sleeps_asked_for_then_each_duration_is_recorded_in_order`.

### K11 (round 1): A sleep of zero is counted as pending

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -192,7 +192,7 @@ impl Clock for ManualClock {
         let mut shared = self.lock();
         shared.requested.push(duration);
         let end = shared.elapsed.saturating_add(duration);
-        let number = (!duration.is_zero()).then(|| {
+        let number = true.then(|| {
             let number = shared.next_number;
             shared.next_number += 1;
             shared.pending.insert(number, Pending { end, waker: None });
```

Caught by `clock::tests::given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted`.

### K14 (round 1): `instant()` does not move with the clock

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -185,7 +185,7 @@ impl Clock for ManualClock {
     }
 
     fn instant(&self) -> Instant {
-        self.start_instant + self.elapsed()
+        self.start_instant
     }
 
     fn sleep(&self, duration: Duration) -> ManualSleep {
```

Caught by `gotoes-memorystore / lifecycle::tests::given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`, `gotoes-memorystore / lifecycle::tests::given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then`, `gotoes-memorystore / lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute` (and 2 more).

### K15 (round 1): `with_start_instant` returns a new clock that shares nothing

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

### K31 (round 1): `advance` compares the sleeps' ends with the time before the move

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -103,8 +103,8 @@ impl ManualClock {
     pub fn advance(&self, duration: Duration) {
         let woken: Vec<Waker> = {
             let mut shared = self.lock();
-            shared.elapsed = shared.elapsed.saturating_add(duration);
             let elapsed = shared.elapsed;
+            shared.elapsed = shared.elapsed.saturating_add(duration);
             let ended: Vec<u64> = shared
                 .pending
                 .iter()
```

Caught by `gotoes-memorystore / lifecycle::tests::given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute`, `gotoes-memorystore / lifecycle::tests::given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing`, `gotoes-memorystore / lifecycle::tests::given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed` (and 5 more).

### K51 (new): `advance` wakes a sleep only when the clock lands exactly on its end

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -108,7 +108,7 @@ impl ManualClock {
             let ended: Vec<u64> = shared
                 .pending
                 .iter()
-                .filter(|(_, pending)| pending.end <= elapsed)
+                .filter(|(_, pending)| pending.end == elapsed)
                 .map(|(number, _)| *number)
                 .collect();
             ended
```

Caught by `gotoes-memorystore / lifecycle::tests::given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute`.

### K57 (new): A sleep that a poll finds ended keeps its number

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -235,9 +235,6 @@ impl Future for ManualSleep {
         let this = &mut *self;
         let mut shared = lock(&this.shared);
         if shared.elapsed >= this.end {
-            if let Some(number) = this.number.take() {
-                shared.pending.remove(&number);
-            }
             return Poll::Ready(());
         }
         if let Some(pending) = this
```

Caught by `clock::tests::given_an_ended_sleep_then_its_debug_form_says_it_ended`.

### K58 (new): `advance` takes the waker of an ended sleep but leaves the sleep pending

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -113,8 +113,7 @@ impl ManualClock {
                 .collect();
             ended
                 .into_iter()
-                .filter_map(|number| shared.pending.remove(&number))
-                .filter_map(|pending| pending.waker)
+                .filter_map(|number| shared.pending.get_mut(&number).and_then(|pending| pending.waker.take()))
                 .collect()
         };
         woken.into_iter().for_each(Waker::wake);
```

Caught by `clock::tests::given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted`, `clock::tests::given_two_sleeps_when_the_clock_reaches_the_first_then_only_the_first_is_woken`.

### K59 (new): `advance_to` moves by the absolute distance, so an earlier time moves the clock on

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -125,7 +125,7 @@ impl ManualClock {
     /// `Mock.Set`.
     pub fn advance_to(&self, time: OffsetDateTime) {
         let ahead = time - self.now();
-        if let Ok(duration) = Duration::try_from(ahead) {
+        if let Ok(duration) = Duration::try_from(ahead.abs()) {
             self.advance(duration);
         }
     }
```

Caught by `clock::tests::given_a_clock_when_set_to_an_earlier_or_the_same_time_then_it_stays_where_it_is`.

### K60 (new): A sleep's Debug form shows the time left, not its end

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -222,7 +222,7 @@ impl fmt::Debug for ManualSleep {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
         formatter
             .debug_struct("ManualSleep")
-            .field("end", &self.end)
+            .field("end", &(self.end.saturating_sub(lock(&self.shared).elapsed)))
             .field("ended", &self.number.is_none())
             .finish_non_exhaustive()
     }
```

Caught by `clock::tests::given_an_ended_sleep_then_its_debug_form_says_it_ended`.

### C1 (round 1): `same_ids` compares the IDs without their order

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

Caught by `contract::fault_tests::from_the_beginning_refuses_another_order`.

### C2 (round 1): `more_than_a_page` compares the IDs read without their order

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

Caught by `contract::fault_tests::more_than_a_page_refuses_another_order`.

### C3 (round 1): `live_refused` checks that a live read is refused, not the kind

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

Caught by `contract::fault_tests::refused_before_start_refuses_another_kind`.

### C4 (round 1): `live_refused` reads the refusal once, not twice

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

Caught by `contract::fault_tests::refused_before_start_reads_twice`.

### C5 (round 1): `blocked_read_woken` drops its check of the read after the woken one

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -52,11 +52,7 @@ pub(super) async fn blocked_read_woken<F: LifecycleFactory>(factory: &F) {
             &Some(Err(StoreErrorKind::StreamClosed)),
             "the blocked read",
         );
-        same(
-            &refusal::<F::Store>(&mut events, DEADLINE).await,
-            &StoreErrorKind::StreamClosed,
-            "the next read",
-        );
+        let _ = &mut events;
     })
     .await;
 }
```

Caught by `contract::fault_tests::blocked_read_reads_again_after_the_close`.

### C6 (round 1): `idle_stream_ended` accepts any refusal after the close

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

Caught by `contract::fault_tests::idle_stream_refuses_another_kind`.

### C7 (round 1): `every_stream_ended` accepts any refusal from each stream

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

Caught by `contract::fault_tests::every_stream_refuses_another_kind`.

### C7b (round 1): `every_stream_ended` no longer drops one stream before the close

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

Caught by `contract::fault_tests::every_stream_drops_one_stream_first`.

### C8 (round 1): `started_twice` drops its check of the refusal's text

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

Caught by `contract::fault_tests::started_twice_refuses_another_text`.

### C9 (round 1): `started_after_close` drops its check of the refusal's text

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

Caught by `contract::fault_tests::started_after_close_refuses_another_text`.

### C10 (round 1): Time erasure drops its check that a query hides the expired event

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

Caught by `contract::fault_tests::time_erasure_refuses_an_expired_event_a_query_shows`.

### C11 (round 1): Time erasure drops its check of the read's kind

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

Caught by `contract::fault_tests::time_erasure_refuses_another_kind`.

### C12 (round 1): The reserved-key cases drop their check that nothing was written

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

Caught by `contract::fault_tests::reserved_keys_refuse_a_refusal_that_writes`.

### C14 (round 1): The reserved-key cases drop their check of the refusal's kind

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

Caught by `contract::fault_tests::reserved_keys_refuse_another_kind`.

### C15 (round 1): The reserved-key cases try only aggregate type `watermark`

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

Caught by `contract::fault_tests::reserved_keys_try_the_aggregate_type_system`.

### C19c (round 1): The random seq-ref case drops its check of the floats

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -131,7 +131,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
         .iter()
         .map(|float| float.get().parse().expect("a float"))
         .collect();
-    same(&floats, &written.floats, context);
+    let _ = floats;
     let named =
         |reference: &EventSeqRef| seqs[usize::try_from(reference.get()).expect("a position")];
     let refs: Vec<Option<Seq>> = read.refs.iter().map(|reference| reference.seq()).collect();
```

Caught by `contract::fault_tests::random_batch_reads_the_floats`.

### C20a (round 1): The repeat cases drop their check of `existing_seq`

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -251,11 +251,6 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
             .unwrap_or_else(|| panic!("the batch was appended"));
 
         same(&refusal.kind(), &repeat.kind, "the refusal");
-        same(
-            &refusal.existing_seq(),
-            &None,
-            "the sequence of an event repeated within its batch",
-        );
         same(
             &refusal.conflict_reason(),
             &repeat.reason,
```

Caught by `contract::fault_tests::repeats_refuse_an_existing_sequence`.

### C20b (round 1): The repeat cases drop their check of `conflict_reason`

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -256,11 +256,7 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
             &None,
             "the sequence of an event repeated within its batch",
         );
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

Caught by `contract::fault_tests::repeats_refuse_no_conflict_reason`.

### C21 (round 1): The repeat cases drop their check that the refused batch wrote nothing

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -261,8 +261,7 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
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

Caught by `contract::fault_tests::repeats_refuse_a_refusal_that_writes`.

### C22 (round 1): `batch_retried` drops its check of the existing sequence

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -178,11 +178,7 @@ pub(super) async fn batch_retried<F: StoreFactory>(factory: &F) {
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

Caught by `contract::fault_tests::batch_retried_refuses_no_existing_sequence`.

### C45 (round 1): The seq-ref cases no longer append an event before the batch

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -105,7 +105,6 @@ fn batch<P: Payload + Send + 'static>(second: EventParams<P>) -> EventBatch {
 /// event's sequence. An earlier event is appended first, so that the sequence is
 /// not the position.
 async fn second_stored<S: EventStore>(store: &S, batch: EventBatch) -> (serde_json::Value, i64) {
-    append(store, tail("earlier")).await;
     let seqs = store
         .add_event_batch(batch)
         .await
```

Caught by `contract::fault_tests::embedded_appends_before_the_batch`, `contract::fault_tests::shown_appends_before_the_batch`.

### C24 (round 1): The race case drops its check that no earlier iteration's event is delivered

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -89,10 +89,6 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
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

Caught by `contract::fault_tests::racing_appends_refuse_an_earlier_iterations_event`.

### C25 (round 1): The race case drops its check that the racing event is delivered at most once

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -86,7 +86,7 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         );
     }
     assert!(
-        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
+        count(&ids[0]) <= 1 && count(&ids[2]) == 1,
         "{seen:?}"
     );
     assert!(
```

Caught by `contract::fault_tests::racing_appends_refuse_the_racing_event_twice`.

### C27 (round 1): The race case runs one iteration, not twenty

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

Caught by `contract::fault_tests::racing_appends_refuse_an_earlier_iterations_event`.

### C35 (round 1): `live_start_then_appends` no longer waits for the reader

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

Caught by `contract::fault_tests::live_latest_waits_for_the_reader`.

### C28 (round 1): `fallen_behind` accepts a buffer that still holds the sequence

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -109,7 +109,7 @@ async fn buffered_to<F: StoreFactory>(factory: &F, store: &F::Store, last: Seq)
 async fn fallen_behind<F: StoreFactory>(factory: &F, store: &F::Store, seq: Seq) {
     match buffer(factory, store).await {
         Buffer::Unbuffered => {}
-        Buffer::Holding(held) if *held.start() > seq => {}
+        Buffer::Holding(held) if *held.start() >= seq => {}
         held => panic!("the buffer still holds {seq}: {held:?}"),
     }
 }
```

Caught by `contract::fault_tests::stopped_reading_refuses_a_buffer_holding_the_first_behind`.

### C39 (round 1): `since_below_the_buffer` drops its check that the buffer has evicted

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -204,7 +204,6 @@ pub(super) async fn since_below_the_buffer<F: StoreFactory>(factory: &F) {
     let name = "Given SinceSequence below the buffer's oldest entry, when a live stream opens, then it delivers every later event once in sequence order";
     named(name, async {
         let (store, seqs) = behind_store(factory).await;
-        fallen_behind(factory, &store, seqs[10]).await;
         let mut events = open(&store, Vec::new(), live(Start::AfterSeq(seqs[9]))).await;
 
         expect_seqs::<F::Store>(&mut events, &seqs[10..]).await;
```

Caught by `contract::fault_tests::since_below_the_buffer_refuses_a_buffer_that_evicts_nothing`.

### C30 (round 1): `live_rewind` drops its check that the tail is delivered once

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

Caught by `contract::fault_tests::live_rewind_refuses_a_second_delivery`.

### C42 (round 1): Lifecycle refusal cases run for the first live selector only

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

### C43 (round 1): `historical_read` drops its check that no more events follow

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -152,10 +152,6 @@ async fn historical_read<S: EventStore>(store: &S, seqs: &[Seq]) {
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

Caught by `contract::fault_tests::historical_without_start_refuses_an_event_after_the_last`.

### C43b (round 1): `historical_read` drops its read by sequence

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -156,11 +156,6 @@ async fn historical_read<S: EventStore>(store: &S, seqs: &[Seq]) {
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

Caught by `contract::fault_tests::historical_without_start_reads_by_sequence`.

### N2 (new): `live_refused` opens every live read from the beginning, whatever its start

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -72,7 +72,8 @@ pub(crate) async fn refusal<S: EventStore>(
 /// on its first two reads, so the refusal is the stream's state.
 pub(crate) async fn live_refused<S: EventStore>(store: &S, start: Start, kind: StoreErrorKind) {
     let what = format!("a live read from {start:?}");
-    let mut events = open(store, Vec::new(), live(start)).await;
+    let _ = start;
+    let mut events = open(store, Vec::new(), live(Start::Beginning)).await;
     same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
     same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
 }
```

Caught by `contract::fault_tests::store_lifecycle_runs_its_refusal_cases`.

### N9 (new): `closed_twice` drops its check that the store is closed

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -151,7 +151,6 @@ pub(super) async fn closed_twice<F: LifecycleFactory>(factory: &F) {
 
             factory.close(&store).await;
 
-            live_refused(&store, Start::Beginning, StoreErrorKind::StoreClosed).await;
         },
     )
     .await;
```

Caught by `contract::fault_tests::closed_twice_refuses_a_historical_read`.

### N13 (new): `closed_unstarted` drops its check that the store is closed

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -164,7 +164,6 @@ pub(super) async fn closed_unstarted<F: LifecycleFactory>(factory: &F) {
 
         factory.close(&store).await;
 
-        live_refused(&store, Start::Beginning, StoreErrorKind::StoreClosed).await;
     })
     .await;
 }
```

Caught by `contract::fault_tests::closed_unstarted_refuses_a_historical_read`.

### R2 (new): The race case drops its check that a store starting after the newest event never delivers the event before

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -78,13 +78,7 @@ pub(crate) async fn race_once<F: StoreFactory>(store: &Arc<F::Store>, iteration:
 /// nothing of an earlier iteration.
 pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &[String; 3]) {
     let count = |id: &str| seen.get(id).copied().unwrap_or(0);
-    if F::NOW_START == NowStart::AfterNewest {
-        same(
-            &count(&ids[0]),
-            &0,
-            "deliveries of the event before the open",
-        );
-    }
+    let _ = NowStart::AfterNewest;
     assert!(
         count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
         "{seen:?}"
```

Caught by `contract::fault_tests::racing_appends_refuse_the_event_before_the_open`.

### S4 (new): `first_after_open` skips the event before on every store

```diff
--- a/crates/gotoes-testkit/src/contract/start_position.rs
+++ b/crates/gotoes-testkit/src/contract/start_position.rs
@@ -115,7 +115,7 @@ async fn first_after_open<F: StoreFactory>(events: &mut Events<F::Store>) -> Str
         .await
         .metadata
         .id;
-    if F::NOW_START == NowStart::AfterReaderPosition && id == "before" {
+    if id == "before" {
         return next_event::<F::Store>(events, START_DEADLINE)
             .await
             .metadata
```

Caught by `contract::fault_tests::live_from_now_refuses_the_newest_event_before_it`.

### T7 (new): `within_an_interval` moves the clock by the window, not past it

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -95,7 +95,7 @@ pub(super) async fn within_an_interval<F: StoreFactory>(factory: &F) {
         let clock = ManualClock::default();
         let store = factory.store(clock.clone()).await;
         append(&store, tail("outside")).await;
-        clock.advance(INTERVAL_WAIT);
+        clock.advance(INTERVAL_WINDOW);
         append(&store, tail("inside")).await;
 
         let read = read_ids(&store, Vec::new(), from(Start::Interval(INTERVAL_WINDOW))).await;
```

Caught by `gotoes-testkit::memory_store / the_memory_store_keeps_the_start_position_contract`.

### A3 (new): Time erasure checks that the error's text holds the sequence's digits anywhere

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -53,7 +53,7 @@ pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
                     &StoreErrorKind::EventNotFound,
                     "the read's refusal",
                 );
-                assert!(names_seq(&error.to_string(), seq), "{error} names no {seq}");
+                assert!(error.to_string().contains(&seq.to_string()), "{error} names no {seq}");
             }
             Ok(event) => panic!("the expired event was read: {:?}", event.metadata),
         }
```

Caught by `contract::fault_tests::time_erasure_refuses_another_sequence_named`.

### B5b (new): `since_at_the_boundary` opens from the buffer's oldest entry only

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -219,7 +219,7 @@ pub(super) async fn since_at_the_boundary<F: StoreFactory>(factory: &F) {
         let (store, seqs) = behind_store(factory).await;
         let oldest = boundary(factory, &store, &seqs).await;
         let mut streams = Vec::new();
-        for offset in [2, 1, 0] {
+        for offset in [0] {
             let since = Seq::try_from(oldest.get() - offset).expect("a sequence above the third");
             streams.push((
                 since,
```

Caught by `contract::fault_tests::since_at_the_boundary_starts_below_the_buffer`.

### B9 (new): `stopped_reading` does not read an event before it falls behind

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -161,7 +161,6 @@ pub(super) async fn stopped_reading<F: StoreFactory>(factory: &F) {
     named(name, async {
         let store = factory.store(ManualClock::default()).await;
         let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
-        append_and_read(&store, &mut events, "first").await;
 
         let seqs = fall_behind(factory, &store).await;
 
```

Caught by `contract::fault_tests::stopped_reading_reads_the_last_append`.

### SR6 (new): The random generator never draws an integer in the marker range

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -75,7 +75,7 @@ impl Numbers {
     /// marker range, one below 10^17, or any non-negative `i64`.
     pub(super) fn marker_like(&mut self) -> i64 {
         match self.below(3) {
-            0 => {
+            3 => {
                 let span =
                     u64::try_from(MAX_SEQ_REF_MARKER - MIN_SEQ_REF_MARKER + 1).expect("positive");
                 MIN_SEQ_REF_MARKER + i64::try_from(self.below(span)).expect("fits")
```

Caught by `contract::seq_ref_random_tests::given_a_seed_then_the_content_is_always_the_same`.

### SR7 (new): The random generator refers only to the event before

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -100,7 +100,7 @@ pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomCo
         for _ in 0..numbers.below(4).min(3) {
             content
                 .refs
-                .push(EventSeqRef::new(numbers.position_below(position)));
+                .push(EventSeqRef::new(position - 1));
         }
         if numbers.below(2) == 0 {
             let reference = EventSeqRef::new(numbers.position_below(position));
```

Caught by `contract::seq_ref_random_tests::given_a_seed_then_the_content_is_always_the_same`.

### SR11 (new): `shown` checks that the stored data has a `ref`, not its value

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -127,7 +127,7 @@ pub(super) async fn shown<F: StoreFactory>(factory: &F) {
         let (stored, first) = second_stored(&store, batch(params(to_first(None)))).await;
 
         let want = serde_json::json!({"ref": {"batch_index": first}});
-        same(&stored, &want, "the second event's data");
+        same(&stored.get("ref").is_some(), &want.get("ref").is_some(), "the second event's data");
     })
     .await;
 }
```

Caught by `contract::fault_tests::shown_appends_before_the_batch`.

## Entries for TIDY.md

One entry per variant that still passes, all from `reviews/TK1/adversary.md` (round 2, at 3dfe0b8):

- `reviews/TK1/adversary.md`, K50, class (a): `advance` ends only the first of the sleeps whose end it reaches. Test needed: In `src/clock/tests.rs`, two sleeps of the same duration (and a third, shorter one), each polled with its own counting waker; one `advance` to their end wakes all three and `pending_sleeps()` is 0.
- `reviews/TK1/adversary.md`, K52, class (a): `advance_to` moves the clock by whole seconds only. Test needed: In `src/clock/tests.rs`, `advance_to` a time 1.5 s (and 250 ms) ahead; `now()` reads that time and `instant()` has moved by the same.
- `reviews/TK1/adversary.md`, K53, class (b): `advance` adds without saturating. Test needed: In `src/clock/tests.rs`, advance by 1 s and then by `Duration::MAX`; the clock does not panic, a pending sleep is woken, and `now()` reads the latest time `OffsetDateTime` holds (this test also refuses K54).
- `reviews/TK1/adversary.md`, K54, class (b): `now()` adds without saturating. Test needed: The test of K53.
- `reviews/TK1/adversary.md`, K55, class (b): the clock's Debug form counts the sleeps asked for, not those pending. Test needed: In `src/clock/tests.rs`, the Debug form of a clock after one sleep is dropped and another made reads `pending_sleeps: 1`.
- `reviews/TK1/adversary.md`, K56, class (b): the clock's Debug form shows its start, not its time. Test needed: The Debug form of a clock advanced by 90 s shows the start plus 90 s.
- `reviews/TK1/adversary.md`, K61, class (a): `advance` wakes only the first of the ended sleeps (it removes them all). Test needed: The test of K50.
- `reviews/TK1/adversary.md`, C13, class (a): the reserved-key cases drop their check that the refusal names the key. Test needed: A fault whose refusal of a reserved key reads `the key is reserved` (it holds `reserved` and names no key), refused by `assert_reserved_keys`.
- `reviews/TK1/adversary.md`, C17, class (a): the random seq-ref case drops its check of the references in the list. Test needed: `Fault::Changed` changes the one entry in the stored text and leaves every other byte as stored (edit the `RawValue` text, or decode with `float_roundtrip`); and `refused!` for these four asserts that the failure message names the field's values (for example, that it holds the changed entry), so that a failure elsewhere does not count.
- `reviews/TK1/adversary.md`, C18, class (a): the random seq-ref case drops its check of the reference in the map. Test needed: As C17, for `random_batch_reads_the_map_of_references`.
- `reviews/TK1/adversary.md`, C19a, class (a): the random seq-ref case drops its check of the integers. Test needed: As C17, for `random_batch_reads_the_integers`.
- `reviews/TK1/adversary.md`, C19b, class (a): the random seq-ref case drops its check of the strings. Test needed: As C17, for `random_batch_reads_the_strings`.
- `reviews/TK1/adversary.md`, C40, class (b): `boundary` drops its check that the buffer has evicted past the third event. Test needed: A `Buffered` fault whose buffer starts at sequence 3, refused by `behind::since_at_the_boundary`.
- `reviews/TK1/adversary.md`, N1, class (b): `live_refused` checks the kind of the second refusal only. Test needed: A fault whose stream's first error is of kind `Other` and whose later errors keep their kind, refused by `lifecycle::refused_before_start`.
- `reviews/TK1/adversary.md`, N3, class (a): `delivered_while_started` appends and reads one event, not two. Test needed: A fault under which a live stream delivers nothing after its first event, refused by `lifecycle::delivered_while_started`.
- `reviews/TK1/adversary.md`, N4, class (b): `append_and_read` (lifecycle) compares the ID delivered, not the sequence. Test needed: A fault that adds one to the sequence of each event a live stream yields, refused by `lifecycle::delivered_while_started`.
- `reviews/TK1/adversary.md`, N5, class (a): `historical_read` reads as many events as appended, without comparing their sequences. Test needed: A fault that yields a historical query's events newest first, refused by `lifecycle::historical_without_start` and `historical_after_close`.
- `reviews/TK1/adversary.md`, N6, class (a): `historical_after_close` appends both events before the close. Test needed: A fault under which `add_event` is refused after a close, refused by `lifecycle::historical_after_close`.
- `reviews/TK1/adversary.md`, N7, class (a): `historical_without_start` starts the store first. Test needed: A fault under which a historical query of an unstarted store yields `StoreNotStarted`, refused by `lifecycle::historical_without_start`.
- `reviews/TK1/adversary.md`, N8, class (a): `closed_twice` closes once. Test needed: A fault under which the factory's second `close` panics, refused by `lifecycle_close::closed_twice`.
- `reviews/TK1/adversary.md`, N10, class (b): `started_twice` accepts a refusal that says `started`, not `already started`. Test needed: A fault whose second start is refused as `store not started`, refused by `lifecycle_close::started_twice`.
- `reviews/TK1/adversary.md`, N11, class (a): `every_stream_ended` checks the first stream kept, not each. Test needed: A fault whose close ends only the streams opened before the first dropped one, refused by `lifecycle_close::every_stream_ended`.
- `reviews/TK1/adversary.md`, N12, class (a): `idle_stream_ended` appends no unread event before the close. Test needed: A fault under which a stream yields the events it holds before its `StreamClosed` error, refused by `lifecycle_close::idle_stream_ended`.
- `reviews/TK1/adversary.md`, O2, class (a): `filtered_over_many` waits 5 s (`DEADLINE`) for each event, not 1 s. Test needed: A fault that delays each event a filtered live stream yields by 1.5 s when it follows more than 100 skipped sequences, refused by `ordering::filtered_over_many`.
- `reviews/TK1/adversary.md`, O3, class (a): `more_than_a_page` appends 50 events, not 250. Test needed: `refused!(more_than_a_page_reads_past_the_first_page: Plain(Fault::StopAfter(200)), ordering::more_than_a_page)`.
- `reviews/TK1/adversary.md`, O4, class (a): `latest_then_burst` no longer waits for the reader. Test needed: `refused!(latest_then_burst_waits_for_the_reader: Plain(Fault::CaughtUpPanics), ordering::latest_then_burst)`.
- `reviews/TK1/adversary.md`, O5, class (b): `filtered_over_many` puts 25 events, not 250, before the second match. Test needed: A fault under which a filtered live stream skips at most 200 sequences per poll and stops polling when a poll finds none, refused by `ordering::filtered_over_many`.
- `reviews/TK1/adversary.md`, R1, class (a): the race case drops its check that the event before is delivered at most once. Test needed: A `Reader` fault under which a live stream from now delivers the newest event before it twice, refused by `start_position::live_from_now_racing_appends`.
- `reviews/TK1/adversary.md`, R3, class (b): the race case runs two iterations, not twenty. Test needed: A fault that breaks only the tenth or a later stream from now (for example, `FirstNowFromBeginning` applied to the tenth), refused by `live_from_now_racing_appends`.
- `reviews/TK1/adversary.md`, T1, class (a): the time cases write their boundary at UTC, not at +09:00 and -07:00. Test needed: A fault that reads a `Start::Time`'s wall clock as UTC (`replace_offset(UtcOffset::UTC)`), refused by `start_time::from_a_time` and `live_from_a_time`.
- `reviews/TK1/adversary.md`, T4, class (a): `live_from_a_time` reads the event from history and not the live one. Test needed: `refused!(live_from_a_time_hands_off_to_live: Plain(Fault::LiveAsHistorical), start_time::live_from_a_time)`.
- `reviews/TK1/adversary.md`, T6, class (a): `live_within_an_interval` does not move the clock after the open. Test needed: A fault under which a live `Start::Interval` query yields nothing older than the interval before the clock's time at each poll, refused by `start_time::live_within_an_interval`.
- `reviews/TK1/adversary.md`, LS3, class (a): `boundary_type_not_in_the_filter` filters by owner only. Test needed: A fault under which the boundary event must match a filter's schema types, refused by `latest_schema::boundary_type_not_in_the_filter`.
- `reviews/TK1/adversary.md`, LS4, class (a): `overlapping_branches` queries with one filter. Test needed: A fault under which an event that matches two filters is yielded once for each, refused by `latest_schema::overlapping_branches`.
- `reviews/TK1/adversary.md`, LS6, class (a): `live_rewind` appends the tail before the stream is opened. Test needed: A fault under which a live stream yields twice each event appended after its open and before its first read, refused by `latest_schema::live_rewind`.
- `reviews/TK1/adversary.md`, A1, class (a): time erasure writes its expiry at UTC, not at +09:00. Test needed: A fault that writes the expiry's wall clock as UTC (`replace_offset(UtcOffset::UTC)`), refused by `assert_time_erasure`.
- `reviews/TK1/adversary.md`, A6, class (a): the snapshot case accepts an ordinary append that is refused. Test needed: A fault under which an append made while a snapshot builder runs is refused, refused by `assert_snapshot_append`.
- `reviews/TK1/adversary.md`, A7, class (a): the snapshot case does not check that the snapshot append succeeded. Test needed: A fault under which `append_event_from_snapshot` returns an error after its builder, refused by `assert_snapshot_append`.
- `reviews/TK1/adversary.md`, A8, class (a): the reserved-key batch holds the reserved event alone. Test needed: A fault under which a batch checks the reserved key of its first event only (and writes the rest), refused by `assert_reserved_keys`.
- `reviews/TK1/adversary.md`, B5, class (a): `since_at_the_boundary` opens from two and zero below the buffer's oldest entry, not from one. Test needed: A `Buffered` fault under which only a stream from exactly one below the buffer's oldest entry yields its first event twice, refused by `behind::since_at_the_boundary`.
- `reviews/TK1/adversary.md`, B7, class (a): `since_below_the_buffer` does not append and read after catching up. Test needed: A fault under which a live stream opened from below the buffer delivers nothing appended after its first read, refused by `behind::since_below_the_buffer`.
- `reviews/TK1/adversary.md`, B8, class (a): `since_at_the_boundary` does not want the event appended after the open. Test needed: A fault under which a live stream from a sequence delivers nothing appended after its open, refused by `behind::since_at_the_boundary`.
- `reviews/TK1/adversary.md`, SR3, class (b): the random case reads back the first 20 events of 200. Test needed: A fault that changes the stored data of the 150th event of a batch only, refused by `seq_ref_random::random_batch`.
- `reviews/TK1/adversary.md`, SR4, class (b): the random case's batch holds 20 events, not 200. Test needed: The test of SR3.
- `reviews/TK1/adversary.md`, SR10, class (a): `repeat_kinds` tries the first two repeats only, not the literal ones. Test needed: A fault under which a batch's repeated event is compared with its references replaced by sequences, refused by `seq_ref::repeat_kinds`.
