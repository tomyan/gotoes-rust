Commit: 73e849d9e8807a2fe4e0d26eb6a4c70edca621cf
Verdict: fail

# Test adversary review, slice T18, round 1

Base 47f3c5b, commit 73e849d. Go reference gotoesdev/gotoes at d9c89c7.

The review was done in a scratch worktree with its own target directory.
Each wrong implementation was applied to library code alone, and the whole
crate's suite was run (`cargo nextest run -p gotoes-postgres`, 954 tests;
`-p gotoes-testkit`, 204 tests). For four of the testkit survivors (S1, S5,
S8 and N1) the whole workspace was run as well (2659 tests), and none of
those tests caught them. All tests passed at the commit before any change.
The full diffs are in the appendix. The working tree was not touched apart
from this file.

## 1. The listener's waits on the store's clock

| ID | Wrong implementation | Caught by | Class |
|----|----------------------|-----------|-------|
| L1 | `keep`: `connected_at` is not updated after a reconnect | none | (a) |
| L2 | `reconnect`: the back-off never doubles (`wait = next_wait(wait)` removed) | none | (a) |
| L3 | `keep`: always sleeps `MIN_RECONNECT`, ignoring how long the connection lasted | `given_a_connection_that_lasted_4_s_..._6_s_later_on_the_stores_clock` | caught |
| L4 | `open`: `connected_at` is read before the attempt, not after it | none | (b) |
| L5 | `keep`: the reader is not woken after a reconnect | none | (a) |
| L6 | `attempt`: `biased;` removed, so a reply and the deadline that are ready together are taken at random | none | (b) |
| L7 | `attempt`: the deadline is `MIN_RECONNECT` (10 s), not 20 s | `given_no_reply_to_listen_...`, `given_no_reply_to_the_relisten_...` | caught |
| L8 | `reconnect`: sleeps out the back-off before it reports the failed attempt | none | (a) |
| L9 | `reconnect`: the back-off sleeps on Tokio's timer, not the store's clock | `given_the_listener_in_its_reconnect_back_off_...`, `given_a_failed_reconnect_attempt_...` | caught |
| L10 | `keep`: `MIN_RECONNECT - lasted` in place of `saturating_sub` | none | (a) |
| L11 | `keep`: `connected_at` is read before `reconnect`, so the back-off waits count as connected time | none | (a) |
| L12 | `reconnect`: a failed attempt is never reported (no `Reconnecting` warning) | none | (a) |

What each survivor changes:

- **L10** is the most serious. When the lost connection had lasted more than
  10 s on the clock, `Duration` subtraction overflows and panics in the
  listener's spawned task. The listener ends for good with no warning, and
  the reader falls back on its poll. Nearly every connection in production
  lasts longer than 10 s. No test loses a connection that has lasted longer
  than `MIN_RECONNECT`. Test needed: given a connection that lasted 11 s
  (move the `ManualClock` on 11 s, then `drop_connections`), the reconnect
  comes at once (no sleep, or a zero sleep, asked for) and the table has
  one listening backend again.
- **L1 and L11**: after a first reconnect, a second loss is measured from
  the first connect (L1) or from before the back-off (L11). The connection
  is then reopened at once, not 10 s after the latest connect as lib/pq
  does. Every test loses the connection once at most. Test needed: given a
  reconnected listener whose new connection is lost again 4 s after the
  reconnect, the second reconnect comes 6 s later on the store's clock.
  This test refuses both L1 and L11. For L11, do it after one failed
  attempt.
- **L2**: during an outage the listener retries every 10 s for ever, not
  10, 20, 40, 60, 60 s. `the_wait_after_a_failed_attempt_doubles_up_to_a_minute`
  tests `next_wait` on its own, not that `reconnect` uses it.
  `given_a_failed_reconnect_attempt_...` stops after the second 10 s sleep.
  Test needed: with the proxy refusing, after the second failed attempt
  the store asks its clock for a 20 s sleep, then 40 s and then 60 s.
- **L12 and L8**: no test checks that a failed reconnect attempt is
  reported. With L12 the `ListenStage::Reconnecting` warning is never
  given. With L8 it comes only after the back-off (10 to 60 s late), and
  never when the store is closed during the back-off. Test needed: in
  `given_a_failed_reconnect_attempt_...`, after the refused attempt and
  before the clock passes the back-off, the warnings hold one
  `ListenFailed` of stage `Lost` followed by one of stage `Reconnecting`.
- **L5**: after a reconnect the reader is not woken (Go wakes it through
  lib/pq's `nil` notification). An event appended while the connection
  was down is then delivered only at the reader's next 100 ms poll. The
  behaviour is older than this slice, and `keep.rs` moved it unchanged.
  It is listed because `keep.rs` is under review. Test needed: on the
  store's clock, with the reader's poll not able to fire (or the wake
  counted on the `Notify`), a reconnect wakes the reader once.
- **L4**: the 10 s reconnect interval is counted from before the opening
  attempt. A connection whose opening attempt took a while on the clock,
  and which is then lost within 10 s, is reopened sooner than lib/pq
  would. The difference is the length of the attempt: milliseconds on a
  live server, up to 20 s on a slow one. Class (b). Test needed: an
  opening attempt held for 5 s on the store's clock (freeze the `LISTEN`,
  move the clock 5 s, release), then the connection is lost at once; the
  reconnect asks for a 10 s sleep.
- **L6**: the result changes only when the reply and the 20 s deadline are
  ready at the same poll. Class (b). Test needed: on a `ManualClock`, the
  `LISTEN` reply held until the clock reaches exactly 20 s and released in
  the same step; the attempt succeeds.

## 2. Refactors that must keep behaviour

| ID | Wrong implementation | Caught by | Class |
|----|----------------------|-----------|-------|
| R1 | `Store`'s `EraserStore::erase_aggregate_events` does not refuse while down | `given_an_unreachable_primary_when_an_aggregate_is_erased_...` | caught |
| R2 | the same, refusing with purpose `EraseExpiredEvents` | the same test | caught |
| R3 | `any_branch` joins branches with `AND` | 7 tests | caught |
| R4 | `filter_condition` gives `""` for a filter with no conditions | 11 tests | caught |
| R5 | `any_branch` drops the parentheses | 7 tests | caught |
| R6 | `bounded_branches` gives no branch for no filters | 5 tests | caught |
| R7 | `bounded_branches` uses the first boundary for every branch | 4 tests | caught |
| R8 | `load_query` swaps `AGGREGATE_TYPE` and `AGGREGATE_ID` | 8+ live tests | caught |
| R9 | `insert_statement` swaps them | 8+ live tests | caught |
| R10 | `write_step` writes `on` for `of` | 3 tests | caught |
| R11 | `go_age` gives zero for `By(age)` | 15 tests | caught |
| R12 | `sync::locked` panics on a poisoned lock (`lock().expect(..)`) | none | (a) |
| R13 | `Timestamp::read` takes the wall reading from the system clock | 19 tests | caught |
| R14 | `Timestamp::read` takes the monotonic reading from the system clock | 16 tests | caught |
| R15 | `record_down` resets `since` on each attempt | 3 tests | caught |
| R16 | `PRIMARY` is `"Primary"` | 8+ tests | caught |
| R17 | `PrimaryUnavailable`'s text inverts `check_failed` | 6 tests | caught |

- **R12**: `lock().expect(..)` is the usual careless form. A handler that
  panics once poisons its callback's mutex (`handler.rs`). The next call
  then panics in the blocking pool, and that panic is swallowed as the
  first was, so the application's warning, report or health handler is
  never called again. Founder decision 72, quoted in `sync.rs`, says the
  callback is called again. `handler/tests.rs` sets a panicking handler
  last and never calls it a second time. Test needed: given a handler that
  panics on its first call, its second call is made (a handler that
  panics on value 1 and records value 2).

## 3. gotoes-testkit

| ID | Wrong implementation | Caught by | Class |
|----|----------------------|-----------|-------|
| N1 | `next_within` polls the deadline first and panics when it has passed, even with an item ready | none | (b) |
| N2 | `next_within` makes a new timer at each poll | 4 `next_within` tests | caught |
| N3 | `next_within`'s timer is `within + 1 ms` | none | (c) |
| S1 | `read_streamed`: an error item ends the reading with no error recorded | none | (a) |
| S2 | `read_streamed`: an error item is skipped and the reading goes on | none | (a) |
| S3 | `read_streamed`: a failed writer does not end the reading | `streamed_reports_a_refused_append_without_waiting_out_its_deadline` | caught |
| S4 | `read_streamed`: a 2 s deadline for each item, not 2 s for the reading as a whole | none | (b) |
| S5 | `Writer::poll_failed`: the reading also ends when the writer succeeds | none | (a) |
| S6 | `write_streamed`: no 50 ms sleep before the first append | none | (b) |
| S7 | `streamed`: the reading's deadline is 8 s, not 2 s | none | (b) |
| S8 | `Writer::join` waits for the writer with no deadline | none | (a) |
| S9 | `Writer::poll_failed` loses the writer's result | `streamed_reports_a_refused_append_with_its_cause` | caught |
| S10 | `streamed` reports the stream's error before a refused append | none | (b) |
| T1 | `read_events` ignores `within` and uses `DEADLINE` (5 s) | none | (b) |
| T2 | `read_events` skips error items | does not compile | n/a |

- **S2**: a store whose live stream yields an error item and then goes on
  delivering is kept, though Go's loop ends on any error of `Next`. Store
  streams that report a transient reader error are realistic. **S1**: a
  stream error before the third event still fails the case, but through
  the sequence comparison, so the store author is not told the error. No
  fault test runs `streamed` on a store whose live stream yields an error.
  Test needed, refusing both: `streamed` on a faulty store whose live
  stream yields an error after its first event and then goes on fails
  with `the stream failed after [..]: <error>`.
- **S5**: the reading stops as soon as the writer's three appends return,
  so a correct store that delivers the third event more than the
  writer's final 10 ms after its append fails at random. The in-memory
  faulty store delivers at once, so no test sees it. Test needed: a kept
  case, `streamed` on a store that delays each live delivery by 50 ms
  (paused clock or a small real delay) passes.
- **S8**: a store whose `add_event` never returns makes `TestStreaming`
  wait until nextest kills it. A failure naming `the writer still runs
  after 2s` is what it should give, and CLAUDE.md requires every wait to
  have a deadline. Test needed: `streamed` on a faulty store whose append
  of `stream-event-1` never returns fails, within the 30 s run, with that
  text.
- **S10**: only when both an append is refused and the stream yields an
  error; the case still fails, with the other cause named. Class (b).
  Test needed: a faulty store that refuses `stream-event-1` and yields an
  error on the live stream; the failure names the append.
- **S4, S7 and T1** each move a 2 s deadline (S4 per item, S7 to 8 s, T1
  to 5 s). Only a store that takes more than 2 s to deliver an item or
  the three items is judged differently; every such store fails under
  the original. Class (b). These are not exempt as bounds beyond the
  tests' sizes, because no test covers any delay of delivery. Test
  needed: on Tokio's paused clock, a faulty store whose delivery is
  delayed by 2.5 s (T1, S7) or by 1.5 s per item (S4) is refused by
  `namespace_query` / `streamed`.
- **S6**: with no 50 ms start, the writer can append before the reader
  waits, so the case no longer shows that an append wakes a waiting
  reader. On the current-thread runtime the tests use, the reader polls
  first anyway, so the case changes only on a multi-thread runtime.
  Class (b). Test needed: a faulty store whose live stream returns only
  what was stored at its first poll and is never woken by an append is
  refused by `streamed`.
- **N1**: an item that has arrived is refused when the deadline's timer
  is ready at the same poll: on a paused clock, an item due exactly at
  `within`; on a loaded real runtime, an item polled late. Class (b). Test
  needed: on the paused clock, an item due exactly at `within` is read
  (`later(WITHIN)` gives `Some(7)`).

## Class (c) variants that passed

- **N3**: `next_within`'s timer is made `within + 1 ms`. It passes
  `given_an_item_due_1_ms_after_the_deadline_then_it_panics` only because
  it knows the test's 1 ms, and on the paused clock the item and the
  timer then fire together, with the stream polled first. A test that
  would refuse it: the same test with an item due 1 ms after a deadline
  that is not a whole second, together with N1's test at exactly the
  deadline. Without N1's test, a fix for N1 that polls the timer first
  would also refuse N3.

## Survivors that fail the slice

Class (a): L1, L2, L5, L8, L10, L11, L12, R12, S1, S2, S5, S8.
Class (b): L4, L6, N1, S4, S6, S7, S10, T1.
Class (c), not failing: N3.

## Appendix: the diffs

### L1_no_update_connected_at

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -39,7 +39,6 @@ pub(super) async fn keep<C: Clock>(
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
         (client, messages) = reconnect(&target).await;
-        connected_at = target.clock.instant();
         target.wake.notify_one();
     }
 }
```

### L2_no_doubling

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -54,7 +54,6 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
             Err(failure) => (target.report)(Lapse::Reconnecting, failure),
         }
         target.clock.sleep(wait).await;
-        wait = next_wait(wait);
     }
 }
 
```

### L3_fixed_min_reconnect

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -36,7 +36,7 @@ pub(super) async fn keep<C: Clock>(
             .saturating_duration_since(connected_at);
         target
             .clock
-            .sleep(MIN_RECONNECT.saturating_sub(lasted))
+            .sleep(MIN_RECONNECT)
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
```

### L4_connected_at_before_attempt

```diff
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -144,8 +144,8 @@ impl Listener {
     where
         C: Clock + Clone + 'static,
     {
-        let (client, messages) = attempt(&target).await?;
         let connected_at = target.clock.instant();
+        let (client, messages) = attempt(&target).await?;
         let task =
             tokio::spawn(
                 async move { match keep(target, client, messages, connected_at).await {} },
```

### L5_no_wake_on_reconnect

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```

### L6_unbiased

```diff
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -211,7 +211,6 @@ async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Fai
     // The attempt first, as `tokio::time::timeout` polls it: a reply ready
     // when the deadline ends is taken.
     tokio::select! {
-        biased;
         connected = connecting => connected,
         () = target.clock.sleep(ATTEMPT_DEADLINE) => Err(Arc::new(NoReply)),
     }
```

### L7_deadline_min

```diff
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -213,7 +213,7 @@ async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Fai
     tokio::select! {
         biased;
         connected = connecting => connected,
-        () = target.clock.sleep(ATTEMPT_DEADLINE) => Err(Arc::new(NoReply)),
+        () = target.clock.sleep(MIN_RECONNECT) => Err(Arc::new(NoReply)),
     }
 }
 
```

### L8_sleep_before_report

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -51,9 +51,8 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     loop {
         match attempt(target).await {
             Ok(connected) => return connected,
-            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
+            Err(failure) => { target.clock.sleep(wait).await; (target.report)(Lapse::Reconnecting, failure) }
         }
-        target.clock.sleep(wait).await;
         wait = next_wait(wait);
     }
 }
```

### L9_real_sleep_backoff

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -53,7 +53,7 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
             Ok(connected) => return connected,
             Err(failure) => (target.report)(Lapse::Reconnecting, failure),
         }
-        target.clock.sleep(wait).await;
+        tokio::time::sleep(wait).await;
         wait = next_wait(wait);
     }
 }
```

### L10_unsaturating_sub

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -36,7 +36,7 @@ pub(super) async fn keep<C: Clock>(
             .saturating_duration_since(connected_at);
         target
             .clock
-            .sleep(MIN_RECONNECT.saturating_sub(lasted))
+            .sleep(MIN_RECONNECT - lasted)
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
```

### L11_connected_at_before_reconnect

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -38,8 +38,8 @@ pub(super) async fn keep<C: Clock>(
             .clock
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
-        (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
+        (client, messages) = reconnect(&target).await;
         target.wake.notify_one();
     }
 }
```

### L12_no_reconnecting_report

```diff
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -51,7 +51,7 @@ async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     loop {
         match attempt(target).await {
             Ok(connected) => return connected,
-            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
+            Err(_failure) => {}
         }
         target.clock.sleep(wait).await;
         wait = next_wait(wait);
```

### N1_deadline_first

```diff
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -78,14 +78,14 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
 
     fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
         let this = &mut *self;
-        if let Poll::Ready(item) = Pin::new(&mut *this.stream).poll_next(context) {
-            return Poll::Ready(item);
-        }
         let within = this.within;
         let deadline = this
             .deadline
             .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
         let passed = deadline.as_mut().poll(context).is_ready();
+        if !passed { if let Poll::Ready(item) = Pin::new(&mut *this.stream).poll_next(context) {
+            return Poll::Ready(item);
+        } }
         assert!(
             !passed,
             "no item of the stream within {within:?}, read at {}",
```

### N2_rearm_each_poll

```diff
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -84,7 +84,7 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
         let within = this.within;
         let deadline = this
             .deadline
-            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
+            .insert(Box::pin(tokio::time::sleep(within)));
         let passed = deadline.as_mut().poll(context).is_ready();
         assert!(
             !passed,
```

### N3_deadline_plus

```diff
--- a/crates/gotoes-testkit/src/next_within.rs
+++ b/crates/gotoes-testkit/src/next_within.rs
@@ -84,7 +84,7 @@ impl<S: Stream + Unpin + ?Sized> Future for NextWithin<'_, S> {
         let within = this.within;
         let deadline = this
             .deadline
-            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
+            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within + Duration::from_millis(1))));
         let passed = deadline.as_mut().poll(context).is_ready();
         assert!(
             !passed,
```

### R1_erase_no_refuse

```diff
--- a/crates/gotoes-postgres/src/store/traits.rs
+++ b/crates/gotoes-postgres/src/store/traits.rs
@@ -80,7 +80,6 @@ where
     /// `refuseWriteIfReadOnly`; otherwise the erasure of
     /// [`Store::erase_aggregate_events`].
     async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, Error> {
-        self.refuse_while_down(Purpose::Write("EraseAggregateEvents"))?;
         Ok(Self::erase_aggregate_events(self, scope).await?)
     }
 }
```

### R2_erase_wrong_purpose

```diff
--- a/crates/gotoes-postgres/src/store/traits.rs
+++ b/crates/gotoes-postgres/src/store/traits.rs
@@ -80,7 +80,7 @@ where
     /// `refuseWriteIfReadOnly`; otherwise the erasure of
     /// [`Store::erase_aggregate_events`].
     async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, Error> {
-        self.refuse_while_down(Purpose::Write("EraseAggregateEvents"))?;
+        self.refuse_while_down(Purpose::Write("EraseExpiredEvents"))?;
         Ok(Self::erase_aggregate_events(self, scope).await?)
     }
 }
```

### R3_any_branch_and

```diff
--- a/crates/gotoes-postgres/src/filter_sql.rs
+++ b/crates/gotoes-postgres/src/filter_sql.rs
@@ -116,7 +116,7 @@ pub(crate) fn any_branch(
         .enumerate()
         .map(|(index, filter)| branch(index, filter, &mut args))
         .collect();
-    (Some(format!("({})", conditions.join(" OR "))), args)
+    (Some(format!("({})", conditions.join(" AND "))), args)
 }
 
 /// One filter's conditions joined with `AND`, or `TRUE` when it has none.
```

### R4_filter_condition_empty

```diff
--- a/crates/gotoes-postgres/src/filter_sql.rs
+++ b/crates/gotoes-postgres/src/filter_sql.rs
@@ -122,7 +122,6 @@ pub(crate) fn any_branch(
 /// One filter's conditions joined with `AND`, or `TRUE` when it has none.
 pub(crate) fn filter_condition(filter: &Filter, args: &mut QueryArgs) -> String {
     match filter_conditions(filter, true, args).join(" AND ") {
-        none if none.is_empty() => "TRUE".to_owned(),
         conditions => conditions,
     }
 }
```

### R5_any_branch_no_parens

```diff
--- a/crates/gotoes-postgres/src/filter_sql.rs
+++ b/crates/gotoes-postgres/src/filter_sql.rs
@@ -116,7 +116,7 @@ pub(crate) fn any_branch(
         .enumerate()
         .map(|(index, filter)| branch(index, filter, &mut args))
         .collect();
-    (Some(format!("({})", conditions.join(" OR "))), args)
+    (Some(conditions.join(" OR ")), args)
 }
 
 /// One filter's conditions joined with `AND`, or `TRUE` when it has none.
```

### R6_bounded_empty_no_branch

```diff
--- a/crates/gotoes-postgres/src/query_sql.rs
+++ b/crates/gotoes-postgres/src/query_sql.rs
@@ -118,7 +118,7 @@ impl ReadQuery<'_> {
     fn bounded_branches(&self, boundaries: &[Option<Seq>]) -> (Option<String>, QueryArgs) {
         let every_event = [Filter::default()];
         let branches = match self.filters {
-            [] => &every_event[..],
+            [] => &[][..],
             filters => filters,
         };
         any_branch(branches, |index, filter, args| {
```

### R7_boundary_index_off

```diff
--- a/crates/gotoes-postgres/src/query_sql.rs
+++ b/crates/gotoes-postgres/src/query_sql.rs
@@ -123,7 +123,7 @@ impl ReadQuery<'_> {
         };
         any_branch(branches, |index, filter, args| {
             let ordinary = filter_condition(filter, args);
-            match boundaries.get(index).copied().flatten() {
+            match boundaries.first().copied().flatten() {
                 Some(boundary) => {
                     let placeholder = add_seq(args, boundary.get());
                     format!("(seq = {placeholder} OR (seq > {placeholder} AND {ordinary}))")
```

### R8_checkpoint_swap

```diff
--- a/crates/gotoes-postgres/src/checkpoint.rs
+++ b/crates/gotoes-postgres/src/checkpoint.rs
@@ -156,7 +156,7 @@ pub(crate) fn watermark_of_checkpoint(
 /// `loadPersistedWatermark`.
 pub(crate) fn load_query(table_name: &TableName) -> String {
     format!(
-        "\n\t\tSELECT seq, id, data FROM {table_name}\n\t\tWHERE owner = '{OWNER}' AND namespace = '{NAMESPACE}' AND aggregate_type = '{AGGREGATE_TYPE}' AND aggregate_id = '{AGGREGATE_ID}'\n\t\tAND schema_type = $1\n\t\tORDER BY id DESC LIMIT 1"
+        "\n\t\tSELECT seq, id, data FROM {table_name}\n\t\tWHERE owner = '{OWNER}' AND namespace = '{NAMESPACE}' AND aggregate_type = '{AGGREGATE_ID}' AND aggregate_id = '{AGGREGATE_TYPE}'\n\t\tAND schema_type = $1\n\t\tORDER BY id DESC LIMIT 1"
     )
 }
 
```

### R9_insert_swap

```diff
--- a/crates/gotoes-postgres/src/checkpoint.rs
+++ b/crates/gotoes-postgres/src/checkpoint.rs
@@ -167,6 +167,6 @@ pub(crate) fn load_query(table_name: &TableName) -> String {
 /// event key does nothing. Go: the statement of `recordWatermark`.
 pub(crate) fn insert_statement(table_name: &TableName) -> String {
     format!(
-        "\n\t\t\tINSERT INTO {table_name} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n\t\t\tVALUES ($1, '{OWNER}', $2, $3, '{AGGREGATE_TYPE}', '{AGGREGATE_ID}', '{NAMESPACE}', $4)\n\t\t\tON CONFLICT (owner, namespace, aggregate_type, aggregate_id, id) DO NOTHING"
+        "\n\t\t\tINSERT INTO {table_name} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n\t\t\tVALUES ($1, '{OWNER}', $2, $3, '{AGGREGATE_ID}', '{AGGREGATE_TYPE}', '{NAMESPACE}', $4)\n\t\t\tON CONFLICT (owner, namespace, aggregate_type, aggregate_id, id) DO NOTHING"
     )
 }
```

### R10_write_step

```diff
--- a/crates/gotoes-postgres/src/error/start.rs
+++ b/crates/gotoes-postgres/src/error/start.rs
@@ -171,7 +171,7 @@ pub(super) fn write_step(
     table_name: &TableName,
     source: &ReadError,
 ) -> fmt::Result {
-    write!(formatter, "{step} of {table_name}: {source}")
+    write!(formatter, "{step} on {table_name}: {source}")
 }
 
 impl std::error::Error for StartError {
```

### R11_go_age_unknown

```diff
--- a/crates/gotoes-postgres/src/reader_failure.rs
+++ b/crates/gotoes-postgres/src/reader_failure.rs
@@ -176,7 +176,7 @@ pub enum ErasureOverdue {
 /// there was none.
 pub(crate) const fn go_age(measured: Option<ErasureOverdue>) -> Duration {
     match measured {
-        Some(ErasureOverdue::By(age)) => age,
+        Some(ErasureOverdue::By(_)) => Duration::ZERO,
         Some(ErasureOverdue::NotDue | ErasureOverdue::Unknown) | None => Duration::ZERO,
     }
 }
```

### R12_locked_panics

```diff
--- a/crates/gotoes-postgres/src/sync.rs
+++ b/crates/gotoes-postgres/src/sync.rs
@@ -9,5 +9,5 @@ use std::sync::{Mutex, MutexGuard, PoisonError};
 /// handler runs: a panic there is caught and the store goes on (founder
 /// decision 72), and the callback is called again as it stands.
 pub(crate) fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
-    mutex.lock().unwrap_or_else(PoisonError::into_inner)
+    mutex.lock().unwrap_or_else(|e| panic!("{e}"))
 }
```

### R13_timestamp_wall

```diff
--- a/crates/gotoes-postgres/src/timestamp.rs
+++ b/crates/gotoes-postgres/src/timestamp.rs
@@ -21,7 +21,7 @@ impl Timestamp {
     /// Now by `clock`, read on both of its clocks.
     pub(crate) fn read<C: Clock>(clock: &C) -> Self {
         Self {
-            wall: clock.now(),
+            wall: time::OffsetDateTime::now_utc(),
             monotonic: clock.instant(),
         }
     }
```

### R14_timestamp_mono

```diff
--- a/crates/gotoes-postgres/src/timestamp.rs
+++ b/crates/gotoes-postgres/src/timestamp.rs
@@ -22,7 +22,7 @@ impl Timestamp {
     pub(crate) fn read<C: Clock>(clock: &C) -> Self {
         Self {
             wall: clock.now(),
-            monotonic: clock.instant(),
+            monotonic: std::time::Instant::now(),
         }
     }
 }
```

### R15_since_latest

```diff
--- a/crates/gotoes-postgres/src/endpoint.rs
+++ b/crates/gotoes-postgres/src/endpoint.rs
@@ -74,7 +74,7 @@ impl Endpoint {
     /// follow the latest attempt.
     fn record_down(&self, cause: StartError, at: Timestamp, check_failed: bool) {
         let mut down = locked(&self.down);
-        let since = down.as_ref().map_or(at, |down| down.since);
+        let since = at;
         *down = Some(Down {
             since,
             cause,
```

### R16_primary_name

```diff
--- a/crates/gotoes-postgres/src/error/primary.rs
+++ b/crates/gotoes-postgres/src/error/primary.rs
@@ -34,7 +34,7 @@ use crate::{StartError, TableName};
 pub struct PrimaryUnavailable(Arc<Refused>);
 
 /// The name of the store's one endpoint, as Go names a store's primary.
-pub(crate) const PRIMARY: &str = "primary";
+pub(crate) const PRIMARY: &str = "Primary";
 
 /// Why the endpoint is down, after its latest attempt. Go: the fields of
 /// `reachability` that `recordDown` sets.
```

### R17_display_check_failed

```diff
--- a/crates/gotoes-postgres/src/error/primary.rs
+++ b/crates/gotoes-postgres/src/error/primary.rs
@@ -102,7 +102,7 @@ impl fmt::Display for PrimaryUnavailable {
             )?,
             Purpose::PrimaryRead => {}
         }
-        let case = if refused.down.check_failed {
+        let case = if !refused.down.check_failed {
             "answered and failed a check"
         } else {
             "cannot be reached"
```

### S1_error_breaks

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(_error)))) => break,
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

### S2_error_skipped

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -112,7 +112,7 @@ async fn read_streamed<S: EventStore>(
         });
         match step.await {
             Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
-            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
+            Some(Ok(Some(Err(_error)))) => continue,
             None | Some(Ok(None) | Err(_)) => break,
         }
     }
```

### S3_writer_ignored

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -107,7 +107,7 @@ async fn read_streamed<S: EventStore>(
         let next = poll_fn(|context| events.as_mut().poll_next(context));
         let mut next = pin!(tokio::time::timeout_at(reading_ends, next));
         let step = poll_fn(|context| match writer.poll_failed(context) {
-            Poll::Ready(()) => Poll::Ready(None),
+            Poll::Ready(()) => next.as_mut().poll(context).map(Some),
             Poll::Pending => next.as_mut().poll(context).map(Some),
         });
         match step.await {
```

### S4_per_item_deadline

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -105,7 +105,7 @@ async fn read_streamed<S: EventStore>(
     let mut read = Vec::new();
     while read.len() < 3 {
         let next = poll_fn(|context| events.as_mut().poll_next(context));
-        let mut next = pin!(tokio::time::timeout_at(reading_ends, next));
+        let _ = reading_ends; let mut next = pin!(tokio::time::timeout(ITEM_DEADLINE, next));
         let step = poll_fn(|context| match writer.poll_failed(context) {
             Poll::Ready(()) => Poll::Ready(None),
             Poll::Pending => next.as_mut().poll(context).map(Some),
```

### S5_failed_any_end

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -73,7 +73,7 @@ impl Writer {
             return Poll::Pending;
         };
         let written = std::task::ready!(Pin::new(task).poll(context));
-        let failed = !matches!(written, Ok(Ok(_)));
+        let failed = true;
         *self = Self::Ended(written);
         if failed {
             Poll::Ready(())
```

### S6_no_writer_start

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -123,7 +123,6 @@ async fn read_streamed<S: EventStore>(
 /// appends three events 10 ms apart. The sequences appended, or the first
 /// refusal.
 async fn write_streamed<S: EventStore>(store: Arc<S>) -> Result<Vec<Seq>, String> {
-    tokio::time::sleep(STREAM_WRITER_START).await;
     let mut appended = Vec::new();
     for index in 0..3 {
         let id = format!("stream-event-{index}");
```

### S7_reading_ends_long

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -41,7 +41,7 @@ pub(in crate::contract) async fn streamed<F: StoreFactory>(factory: &F) {
             .with_delivery(Delivery::Live);
         let mut events = open(&*store, filters, options).await;
         let mut writer = Writer::Running(tokio::spawn(write_streamed(Arc::clone(&store))));
-        let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE;
+        let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE * 4;
         let (read, failed) =
             read_streamed::<F::Store>(&mut events, &mut writer, reading_ends).await;
         let appended = writer.join().await.expect("the writer does not panic");
```

### S8_join_no_deadline

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -87,9 +87,7 @@ impl Writer {
     async fn join(self) -> Written {
         match self {
             Self::Ended(written) => written,
-            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE, task)
-                .await
-                .unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}")),
+            Self::Running(task) => task.await,
         }
     }
 }
```

### S9_ended_status_lost

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -74,7 +74,7 @@ impl Writer {
         };
         let written = std::task::ready!(Pin::new(task).poll(context));
         let failed = !matches!(written, Ok(Ok(_)));
-        *self = Self::Ended(written);
+        *self = Self::Ended(Ok(Ok(Vec::new())));
         if failed {
             Poll::Ready(())
         } else {
```

### S10_stream_error_first

```diff
--- a/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
+++ b/crates/gotoes-testkit/src/contract/all_stores/streamed.rs
@@ -45,10 +45,10 @@ pub(in crate::contract) async fn streamed<F: StoreFactory>(factory: &F) {
         let (read, failed) =
             read_streamed::<F::Store>(&mut events, &mut writer, reading_ends).await;
         let appended = writer.join().await.expect("the writer does not panic");
-        let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
         if let Some(error) = failed {
             panic!("the stream failed after {read:?}: {error}");
         }
+        let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
         assert_eq!(read, appended, "the sequences delivered");
     })
     .await;
```

### T1_read_events_ignores_within

```diff
--- a/crates/gotoes-testkit/src/contract/support.rs
+++ b/crates/gotoes-testkit/src/contract/support.rs
@@ -214,7 +214,7 @@ pub(crate) async fn read_events<S: EventStore>(
 ) -> Vec<Event> {
     let mut events = open(store, filters, options).await;
     let mut read = Vec::new();
-    while let Some(item) = next_within(&mut events, within).await {
+    let _ = within; while let Some(item) = next_within(&mut events, DEADLINE).await {
         match item {
             Ok(item) => read.push(item.event),
             Err(error) => {
```

### T2_read_events_error_skipped

```diff
--- a/crates/gotoes-testkit/src/contract/support.rs
+++ b/crates/gotoes-testkit/src/contract/support.rs
@@ -217,7 +217,7 @@ pub(crate) async fn read_events<S: EventStore>(
     while let Some(item) = next_within(&mut events, within).await {
         match item {
             Ok(item) => read.push(item.event),
-            Err(error) => {
+            Err(error) if false => {
                 let ids: Vec<_> = read.iter().map(|event| &event.metadata.id).collect();
                 panic!("a historical read failed after {ids:?}: {error}")
             }
```

