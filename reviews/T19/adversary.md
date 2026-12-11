Commit: a271b630fea805d70f830451e04fb9d715f40fd6
Verdict: capped

# Test adversary review, slice T19, round 2 (the last)

Reviewed a271b63 (base 2cc97bc) in a scratch worktree with its own
`CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`, every run under `timeout 600`
(`cargo nextest run -p <crate> --no-fail-fast`). Each wrong implementation
was applied alone and the tree restored after each run. Since round 1
(65afcb4) the library code is unchanged; 47dfe5f changed the listener test
`given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again`
(the wake is awaited only once the new `LISTEN` is in place and 200 ms have
passed; the assertion that the `LISTEN` is in place when the reader is
woken was removed) and two comments; a271b63 changed only docs. The
unchanged tree passed in full first (1170 tests). Every refusal below is an
assertion failure in the named test (for X1: "the reconnect wakes the
reader, and the wake is kept: Elapsed"), except S7 and S8, refused by
nextest's 10 s slow-timeout, which those variants cause whatever the load
(as in round 1). No other run overlapped a result that decided a class.

Rule applied for the verdict: the known class (b) survivors that TIDY.md
"2026-12-10, slice T19" item 2 leaves on purpose are listed as known and
not counted, as in round 1. The verdict is `capped` because of two new
class (a) survivors, X6 and X11b; it would be `capped` under either reading
of the known ones.

## 1. Round 1's variants at a271b63

| ID | Round-1 result | Now caught by | Result |
|----|----------------|---------------|--------|
| X1 | passed, (a) | `listener_tests::given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again` ("the wake is kept") | refused |
| X2, X3, X4, X5 | refused | the same test | refused |
| M2, M3b | refused | the same test | refused |
| L5 | refused | `given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken` and the same test | refused |
| L8, L12 | refused | the same test and `listener_reconnect_tests::given_a_failed_reconnect_attempt_then_the_loss_and_the_attempt_are_reported_before_the_back_off_ends` | refused |
| L1, L11 | refused | `listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later` | refused |
| L2, M7 | refused | `given_failed_attempts_then_the_wait_between_them_doubles_to_a_minute` (M7 also `listener::tests::the_wait_after_a_failed_attempt_doubles_up_to_a_minute`) | refused |
| L10 | refused | `given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once` | refused |
| M1 | refused | `given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open` and a `failure_tests` case | refused |
| R12 | refused | `handler::tests::given_a_handler_that_panicked_then_it_is_called_again` | refused |
| K1, K6, S1, S2, Y4 | refused | `fault_tests::streamed_reports_a_stream_error_between_events` | refused |
| K2 | refused | `streamed_on_a_store_that_keeps_it_ends_at_the_third_event` | refused |
| K3, Y3, Y5 | refused | `streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline` | refused |
| K4, Y2 | refused | `streamed_reports_a_writer_whose_append_never_returns` | refused |
| S7, S8 | refused | the same test (nextest's 10 s timeout) | refused |
| K7, K8 | refused | `namespace_query_refuses_an_error_at_the_end` | refused |
| K9, Z1 | refused | four `next_within` tests | refused |
| K10 | refused | `given_a_read_made_before_it_is_awaited_then_the_deadline_counts_from_the_await` | refused |
| N1 | refused | `given_an_item_ready_exactly_at_the_deadline_then_it_is_read` | refused |
| Z2 | refused | `given_an_item_due_1_ms_before_the_deadline_then_it_is_read` and N1's test | refused |
| S5 | refused | `streamed_keeps_a_store_that_delivers_after_the_writer_ends` | refused |
| Y6 | refused | `streamed_reports_a_refused_append_without_waiting_out_its_deadline` and the panicking-writer test | refused |

Known survivors, still passing, as expected: class (b) L4, M5, L6, S4, T1,
S6, K5, S10 (TIDY.md "2026-12-10, slice T19" item 2; the tests that would
refuse them are in `reviews/T18/adversary.md`); class (c) Y1 and N3 (below).
M4 and M6 (in `attempt` and `wake_or_fail`, outside this slice) still pass,
as in T18 and round 1; listed for information.

## 2. New wrong implementations

| ID | Wrong implementation | Caught by | Class |
|----|----------------------|-----------|-------|
| X6 | on a reconnect only, the wake is given once the connection is made, before `LISTEN` is sent (`attempt` takes a flag; `keep` no longer wakes) | none | (a) |
| X7 | a notification wakes with `notify_waiters`, not `notify_one` | `listener_tests::given_an_open_listener_when_the_tables_channel_is_notified_then_the_reader_is_woken` | caught |
| X8 | `reconnect` wakes only when an attempt was refused first | `given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken` | caught |
| X11b | the wait before the reconnect split into two branches (`checked_sub`); the branch for a connection that lasted 10 s or more reconnects without the wake | none | (a) |
| X11 | the same fault written as a flag: the wake only when the reconnect waited out the interval | none | (a), same fault as X11b |

### X6 (class (a))

On a reconnect the reader is woken as soon as the connection is made and
before the server has the new `LISTEN`. The reader reads at once; an
append that commits after that read and before the `LISTEN` takes effect
sends a `NOTIFY` that nothing hears, so its event is delivered only at the
reader's next poll. lib/pq sends its `nil` only once `listenerConnLoop` has
listened again. This is T18's M2 (class (a)) with a shorter window: one
`LISTEN` round trip instead of the whole connect. A careless author putting
the wake "once connected again" makes it without meaning to. The changed
test passes it because the wake is kept and awaited late; the round-1 form
of the test passed it too (3 runs of 3 with X6 and the 65afcb4 test file),
so 47dfe5f's removed assertion was not what held it.

Test needed: freeze the reconnect's `LISTEN` reply and check that no wake
has come. In the scratch tree (draft `adversary_x6_...` in the appendix):
`proxy.freeze_after(<a simple query containing LISTEN>)` before the
loss, advance the 10 s interval, await the freeze's receiver, then
`assert!(not_woken(&wake).await)`. It passed 5 runs of 5 at a271b63 and
fails with X6 ("no wake before the LISTEN is answered").

### X11b and X11 (class (a))

Every wake test loses the connection at once after it opened, so the
reconnect always follows the 10 s wait. A connection that lasted 10 s or
more (in production, nearly every loss of a long-lived `LISTEN`
connection, such as a server restart) is reconnected at once; X11b
forgets the wake on that branch, and events appended while the connection
was down wait for the reader's poll, the effect of T18's L5 (class (a)).
Splitting the wait into two branches and dropping a line from one is a
mistake made without intent. The test for that branch
(`given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once`)
checks the reconnect but not the wake. X11 is the same fault written with
a flag; the same test refuses it.

Test needed: after a connection that lasted 11 s on the store's clock is
lost, the reconnect wakes the reader. Draft `adversary_x11_...` in the
appendix: open, advance 11 s, drop the connections, wait for a new
accepted connection whose backend listens, sleep 200 ms, await
`wake.notified()` within `WAIT`. It passed 5 runs of 5 at a271b63 and
fails with X11 and X11b ("the reconnect wakes the reader: Elapsed").

## Class (c) variants that passed

- **Y1** (round 1): `Writer::join` waits 2.5 s while its message says 2 s.
  Would be refused by the hung-writer case on a paused clock, timed to 4 s.
- **N3** (T18): `next_within`'s deadline set to `within` plus 1 ms. Would
  be refused by an item due 1 ms after `within` on a paused clock that the
  deadline fires before.

## Survivors

Class (a), new: X6, X11b (with X11, its other form).
Class (b), known and left on purpose: L4, M5, L6, S4, T1, S6, K5, S10.
Class (c), not failing: Y1, N3.

X1, the round-1 failure, is refused by the changed test, and every variant
refused in round 1 is still refused. Two new class (a) variants of the
reconnect's wake pass; this is round 2, so the verdict is `capped`.

## Entries for TIDY.md

1. `reviews/T19/adversary.md`, X6, class (a): on a reconnect, waking the
   reader once connected and before `LISTEN` is sent passes. Test needed:
   with the reconnect's `LISTEN` reply frozen by
   `FreezingProxy::freeze_after`, no wake has come (`not_woken`); draft
   `adversary_x6_no_wake_before_the_reconnects_listen_is_answered` in the
   report's appendix.
2. `reviews/T19/adversary.md`, X11b (and X11), class (a): a reconnect at
   once, after a connection that lasted 10 s or more, without the wake
   passes. Test needed: after a connection that lasted 11 s on the store's
   clock is lost, the reconnect wakes the reader (awaited once the new
   `LISTEN` is in place); draft
   `adversary_x11_a_reconnect_at_once_wakes_the_reader` in the report's
   appendix.

## Appendix: the diffs

As applied with `git apply` at a271b63. Round 1's diffs are in the round-1
report (`git show f55f2c3:reviews/T19/adversary.md`) and were reapplied
unchanged.

#### X1_reconnect_notify_waiters

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..aa06256 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,7 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
+        target.wake.notify_waiters();
     }
 }
 
```

#### X6_reconnect_wake_before_listen

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..a79c6a5 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -144,7 +144,7 @@ impl Listener {
     where
         C: Clock + Clone + 'static,
     {
-        let (client, messages) = attempt(&target).await?;
+        let (client, messages) = attempt(&target, false).await?;
         let connected_at = target.clock.instant();
         let task =
             tokio::spawn(
@@ -157,7 +157,7 @@ impl Listener {
     /// so that stopping that task closes it: a failed attempt is returned,
     /// and an attempt that succeeded never returns.
     pub(crate) async fn listen<C: Clock>(target: Target<C>) -> Failure {
-        match attempt(&target).await {
+        match attempt(&target, false).await {
             Ok((client, messages)) => {
                 let connected_at = target.clock.instant();
                 match keep(target, client, messages, connected_at).await {}
@@ -185,13 +185,19 @@ fn listener_config(connector: &Connector) -> tokio_postgres::Config {
 /// One connection attempt: connect, send `LISTEN` and wait for its reply,
 /// within [`ATTEMPT_DEADLINE`] on the target's clock. A notification that
 /// arrives meanwhile wakes the reader.
-async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Failure> {
+async fn attempt<C: Clock>(
+    target: &Target<C>,
+    wake_at_connect: bool,
+) -> Result<(Client, Messages), Failure> {
     let connecting = async {
         let (client, mut messages) = target
             .connector
             .connect(listener_config(&target.connector))
             .await
             .map_err(|error| Arc::new(error) as Failure)?;
+        if wake_at_connect {
+            target.wake.notify_one();
+        }
         let statement = listen_statement(notification_channel(&target.table_name));
         {
             let listen = client.batch_execute(&statement);
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..cca37b5 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
@@ -49,7 +48,7 @@ pub(super) async fn keep<C: Clock>(
 async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     let mut wait = MIN_RECONNECT;
     loop {
-        match attempt(target).await {
+        match attempt(target, true).await {
             Ok(connected) => return connected,
             Err(failure) => (target.report)(Lapse::Reconnecting, failure),
         }
```

#### X7_notification_notify_waiters

```diff
diff --git a/crates/gotoes-postgres/src/listener.rs b/crates/gotoes-postgres/src/listener.rs
index 5afe351..20bea46 100644
--- a/crates/gotoes-postgres/src/listener.rs
+++ b/crates/gotoes-postgres/src/listener.rs
@@ -234,7 +234,7 @@ fn wake_or_fail(
 ) -> Result<(), Failure> {
     match message {
         Some(Ok(AsyncMessage::Notification(_))) => {
-            wake.notify_one();
+            wake.notify_waiters();
             Ok(())
         }
         Some(Ok(_)) => Ok(()),
```

#### X8_wake_only_after_refusal

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..cac464c 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -40,7 +40,6 @@ pub(super) async fn keep<C: Clock>(
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
@@ -48,10 +47,19 @@ pub(super) async fn keep<C: Clock>(
 /// doubling the wait up to [`MAX_RECONNECT`], and reporting each failure.
 async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
     let mut wait = MIN_RECONNECT;
+    let mut refused = false;
     loop {
         match attempt(target).await {
-            Ok(connected) => return connected,
-            Err(failure) => (target.report)(Lapse::Reconnecting, failure),
+            Ok(connected) => {
+                if refused {
+                    target.wake.notify_one();
+                }
+                return connected;
+            }
+            Err(failure) => {
+                refused = true;
+                (target.report)(Lapse::Reconnecting, failure);
+            }
         }
         target.clock.sleep(wait).await;
         wait = next_wait(wait);
```

#### X11_wake_only_after_interval

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..463041b 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -34,13 +34,16 @@ pub(super) async fn keep<C: Clock>(
             .clock
             .instant()
             .saturating_duration_since(connected_at);
+        let waited = lasted < MIN_RECONNECT;
         target
             .clock
             .sleep(MIN_RECONNECT.saturating_sub(lasted))
             .await;
         (client, messages) = reconnect(&target).await;
         connected_at = target.clock.instant();
-        target.wake.notify_one();
+        if waited {
+            target.wake.notify_one();
+        }
     }
 }
 
```

#### X11b_branch_forgets_wake

```diff
diff --git a/crates/gotoes-postgres/src/listener/keep.rs b/crates/gotoes-postgres/src/listener/keep.rs
index 2336c58..e13d35e 100644
--- a/crates/gotoes-postgres/src/listener/keep.rs
+++ b/crates/gotoes-postgres/src/listener/keep.rs
@@ -34,13 +34,15 @@ pub(super) async fn keep<C: Clock>(
             .clock
             .instant()
             .saturating_duration_since(connected_at);
-        target
-            .clock
-            .sleep(MIN_RECONNECT.saturating_sub(lasted))
-            .await;
-        (client, messages) = reconnect(&target).await;
+        match MIN_RECONNECT.checked_sub(lasted) {
+            Some(wait) => {
+                target.clock.sleep(wait).await;
+                (client, messages) = reconnect(&target).await;
+                target.wake.notify_one();
+            }
+            None => (client, messages) = reconnect(&target).await,
+        }
         connected_at = target.clock.instant();
-        target.wake.notify_one();
     }
 }
 
```


#### TEST_drafts

```diff
diff --git a/crates/gotoes-postgres/src/database_tests/listener_tests.rs b/crates/gotoes-postgres/src/database_tests/listener_tests.rs
index dd8fb4e..5ec8135 100644
--- a/crates/gotoes-postgres/src/database_tests/listener_tests.rs
+++ b/crates/gotoes-postgres/src/database_tests/listener_tests.rs
@@ -259,3 +259,53 @@ async fn not_woken(wake: &Notify) -> bool {
         .await
         .is_err()
 }
+
+// Adversary draft (T19 round 2, X6): no wake while the reconnect's LISTEN
+// has no reply.
+#[tokio::test]
+async fn adversary_x6_no_wake_before_the_reconnects_listen_is_answered() {
+    let proxy = super::proxy_tests::FreezingProxy::start().await;
+    let clock = gotoes_testkit::ManualClock::default();
+    let (target, _) = target_on(proxy.config(), clock.clone());
+    let wake = Arc::clone(&target.wake);
+    let _listener = Listener::open(target).await.expect("the listener opens");
+    let interval = Duration::from_secs(10);
+    let frozen = proxy.freeze_after(|kind, body| {
+        kind == b'Q' && body.windows(b"LISTEN".len()).any(|part| part == b"LISTEN")
+    });
+    proxy.drop_connections();
+    asked_for(&clock, interval, 1).await;
+    clock.advance(interval);
+    tokio::time::timeout(WAIT, frozen)
+        .await
+        .expect("the reconnect's LISTEN reaches the proxy")
+        .expect("sent");
+    assert!(not_woken(&wake).await, "no wake before the LISTEN is answered");
+}
+
+// Adversary draft (T19 round 2, X11): a connection that lasted 11 s is
+// reconnected at once, and the reconnect wakes the reader.
+#[tokio::test]
+async fn adversary_x11_a_reconnect_at_once_wakes_the_reader() {
+    let proxy = super::proxy_tests::FreezingProxy::start().await;
+    let clock = gotoes_testkit::ManualClock::default();
+    let (target, _) = target_on(proxy.config(), clock.clone());
+    let wake = Arc::clone(&target.wake);
+    let channel = target.table_name.to_string();
+    let _listener = Listener::open(target).await.expect("the listener opens");
+    let client = connect().await;
+    let accepted = proxy.accepted();
+    clock.advance(Duration::from_secs(11));
+    proxy.drop_connections();
+    let listened = tokio::time::timeout(WAIT, async {
+        while proxy.accepted() <= accepted || listening(&client, &channel).await < 1 {
+            tokio::time::sleep(Duration::from_millis(10)).await;
+        }
+    })
+    .await;
+    assert!(listened.is_ok(), "the reconnect's LISTEN is in place");
+    tokio::time::sleep(Duration::from_millis(200)).await;
+    tokio::time::timeout(WAIT, wake.notified())
+        .await
+        .expect("the reconnect wakes the reader");
+}
```
