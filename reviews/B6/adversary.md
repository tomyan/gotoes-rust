Commit: 276263d0a294be36a0c65c3728319b793e3e4cd6
Verdict: capped

# Slice B6: test adversary, round 2 (the last)

Base c776911. Since round 1 (e360a92), the library has changed only in doc
comments (`gotoes/src/live_start.rs`, `gotoes-memorystore/src/stream.rs`).
The new tests are in 891ea8d and 276263d. As in round 1, I used a scratch
worktree with its own `CARGO_TARGET_DIR`, filtered nextest runs on the crate
each variant touches, and `CARGO_BUILD_JOBS=4`. I re-ran each round-1
survivor as the same diff, then tried new variants against what the new
tests leave open. I have removed the worktree and the probe tests.

Two variants of class (b) still pass: A3 from round 1 and the new N1. None of
class (a) remain, and none are class (c).

## Round-1 survivors against the new tests

| Variant | Class (round 1) | Round 2 | Refused by |
|---|---|---|---|
| A1, Postgres `resolve` reports the current position | (a) | caught | `database_tests::live_tests::reported_start_tests::given_a_stream_that_has_delivered_then_it_still_reports_its_start` |
| A2, Postgres `LiveStream::start` without `ended()` | (a) | caught | `database_tests::live_tests::reported_start_tests::given_a_store_not_started_or_closed_then_the_stream_gives_the_error_its_poll_gives` |
| A3, Postgres `starting_step` drops the held item | (b) | **passes** | none |
| A5, client historical refused open reports `NotLive` | (a) | caught | `live_start::given_a_historical_query_refused_then_the_stream_reports_the_refusal` |
| A6, client snapshot reports `Ok(None)` | (b) | caught | three tests in `snapshot::` (through `assert_not_live`) |
| A7, server sends no heartbeat while opening | (a) | caught | `routes::stream::reported_start_tests::given_a_start_not_yet_reported_then_the_200_is_sent_and_heartbeats_come_before_any_start_frame` |
| A8, server does not check the start against `MAX_SEQUENCE` | (b) | caught | `routes::stream::reported_start_tests::given_a_start_above_the_protocol_highest_sequence_then_gotoes_error_internal_is_sent_in_its_place` (both sides of the boundary) |
| A9, start failure closes as `StreamEnded` | (a) | caught | `routes::stream::close_reason_tests::given_an_unstarted_store_then_the_connection_closes_as_stream_error` |
| A10b, memory store `LatestN` reported as one below the first | (a) | caught | `live::reported_start_tests::given_a_gap_left_by_an_erasure_then_a_stream_of_the_latest_n_reports_the_stored_event_before_them` |

The diff of each variant is in round 1 below.

## New attempts

### N1, class (b), passes: Postgres `LiveStream::start` checks only that the store is closed, not that the reader has failed

```diff
--- a/crates/gotoes-postgres/src/live_stream.rs
+++ b/crates/gotoes-postgres/src/live_stream.rs
@@ -170,8 +170,8 @@
     pub(crate) async fn start(&mut self) -> Result<Option<Seq>, Error> {
-        if let Some(ended) = self.ended() {
-            return Err(ended);
+        if *self.closed.borrow() {
+            return Err(Error::StreamClosed);
         }
```

The new A2 test closes the store, so it catches the deleted check but not
this narrower one. With N1, once the shared reader has failed, a `Now` or
`AfterSeq` stream that was open before the failure reports `Ok(start)` in
place of `Error::Read`. The server then sends a start frame and, on the first
poll, `gotoes.error`. The correct behaviour is `gotoes.error` in place of the
start frame. Round 1 pointed at this half of `ended()` ("a case for a failed
reader (`Error::Read`) on a `Now` stream"), but no such test was added.
N1 is a plausible slip: the author thinks of the store closing, which the
doc's errors name first. It changes results only after the reader has failed
for good (for example, its table dropped), so I class it (b).

I confirmed it with a probe in `database_tests/live_tests/failure_tests.rs`.
The probe passes on 276263d and fails on N1:

```rust
let table = LiveTable::started().await;
assert_eq!(super::listening_backends(&table).await, 1);
let mut waiting = table.stream(Vec::new(), Start::Now).await;
let mut now = table.stream(Vec::new(), Start::Now).await;
let mut after = table.stream(Vec::new(), Start::AfterSeq(seq(1))).await;
table.execute("DROP TABLE {table}").await;
let _failed = next(&mut waiting).await.expect_err("the reader's failure");
for stream in [&mut now, &mut after] {
    let start = tokio::time::timeout(DELIVERY, stream.start_after()).await.expect("in time");
    assert!(matches!(start, Err(Error::Read(_))), "{start:?}");
}
```

### Other variants considered

- An A1 variant that caches the start for `LatestN` only. The new test
  covers `latest(2)` and `Beginning`, so a cache for one kind of start alone
  would have to single out the start type. That is deliberate, class (c), and
  I did not run it.
- An A5 variant that passes through only `Error::Refused`. It would need a
  match on one error variant, which is deliberate, class (c). Not run. A test
  of a historical query to an unreachable server would refuse it.
- The A7 test pins heartbeats before the start frame, and the A8 test pins
  both sides of `MAX_SEQUENCE`. I found no plausible variant past either.

## Class (c) variants

None passed. The two above were not run. They are listed with the test that
would refuse them.

## Entries for TIDY.md

1. `reviews/B6/adversary.md`, round 2, A3, class (b). The PostgreSQL
   `StoreStream::starting_step` (`store_stream/start.rs`) can drop the item it
   holds when a `start_after` future is dropped while it is pending, and no
   test refuses that. The test that would refuse it: a live stream whose read
   in progress fails in its start query (the proxy of `unreachable_tests`).
   Call `start_after` while the read is in flight, drop that future while the
   start is resolved again, then poll the stream. The failed read's error must
   be the next item.
2. `reviews/B6/adversary.md`, round 2, N1, class (b). `LiveStream::start`
   (`live_stream.rs`) can check only `closed`, not the reader's failure, and
   no test refuses that. The test that would refuse it: open `Now` and
   `AfterSeq` streams, drop the table so that the shared reader fails (as
   `failure_tests::given_its_table_is_dropped_...` does), and then
   `start_after` on each gives `Error::Read`.

---

# Round 1 (e360a92), kept as written

Round 1 Commit: e360a92f1ffb0dbbe52e6e19ccfdb58308bd17ea
Round 1 Verdict: fail


Base c776911. I made each attempt in a scratch worktree with its own
`CARGO_TARGET_DIR` and ran `cargo nextest run` on the crates it touches
(`-p gotoes-postgres`, `-p gotoes-client`, `-p gotoes-server -p gotoes-postgres`,
`-p gotoes-memorystore -p gotoes-server`). Unchanged, the four crates pass
1667 of 1667 tests. Where I was not sure a variant really behaves wrongly,
I added a probe test. The probe passes on the reviewed commit and fails on
the variant, which shows the variant is wrong and the test would refuse it.
I have removed the probes and the worktree.

Eleven attempts. Nine wrong implementations pass the suite: six of class (a)
and three of class (b). Two are caught.

## Caught

### A10: the memory store reports `LatestN` as its read position

```diff
--- a/crates/gotoes-memorystore/src/live/cursor.rs
+++ b/crates/gotoes-memorystore/src/live/cursor.rs
@@ -46,7 +46,7 @@ pub(super) fn reported_start(
     match start {
         Start::AfterSeq(seq) => Some(*seq),
-        Start::LatestN(latest) => {
+        Start::LatestN(latest) if false => {
```

(This is the same as deleting the branch, so that `LatestN` falls through to
`position`.) Caught by
`live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_the_stored_event_before_the_first_of_them`,
in the case `(carrier("parcel_co"), 1, None)`.

### Postgres `Start::Now` and `AfterSeq` sent through `resolve`

I did not run this as a separate diff. The test
`given_a_reader_not_ready_then_now_and_after_seq_report_at_once_and_latest_n_waits`
pins that both answer at once on a reader that is not ready.

## Passed: class (a)

### A1: the PostgreSQL stream reports its current position, not its start, once resolved

```diff
--- a/crates/gotoes-postgres/src/live_stream.rs
+++ b/crates/gotoes-postgres/src/live_stream.rs
@@ -184,8 +184,8 @@
     async fn resolve(&mut self) -> Result<Option<Seq>, Error> {
-        if let Resolution::After(start) = self.start {
-            return Ok(start);
+        if let Resolution::After(_) = self.start {
+            return Ok(self.table.position());
         }
```

No test caught it. Once the stream has delivered events, `start_after` for
a `LatestN`, `Beginning`, `Time`, `Interval` or `LatestOfSchemaType` stream
reports the sequence of the last event delivered. The trait says "a stream
that has delivered events still reports where it started". The only test
that asks again after delivery uses `Start::Now`, which never reaches
`resolve`. A careless author could easily write this: they skip the cache
and read the table's position, which is the start right up to the first
delivery.

Test needed (in `database_tests/live_tests/reported_start_tests.rs`). The
probe I ran fails on A1 and passes on e360a92:

```rust
let table = LiveTable::started().await;
for id in ["first", "second", "third"] { table.append(id).await; }
table.reader_at(3).await;
let mut stream = table.stream(Vec::new(), latest(2)).await;
assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
assert_eq!(id_of(&mut stream).await, "second");
assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
```

### A2: the PostgreSQL stream reports a `Now` or `AfterSeq` start after the store has closed it

```diff
--- a/crates/gotoes-postgres/src/live_stream.rs
+++ b/crates/gotoes-postgres/src/live_stream.rs
@@ -171,9 +171,6 @@
     pub(crate) async fn start(&mut self) -> Result<Option<Seq>, Error> {
-        if let Some(ended) = self.ended() {
-            return Err(ended);
-        }
         match self.table.selection().start {
```

No test caught it. A `Now` or `AfterSeq` stream that the store closes after
it opens (or whose reader has failed, `Error::Read`) returns `Ok(start)` in
place of `StreamClosed` or `Read`. The server then sends a start frame where
it should send `gotoes.error`. The closed-store test uses `latest(1)` for
the open stream, and `resolve` checks `ended()` itself. The memory store's
closed test uses `Now`, but the PostgreSQL store has no such test.

Test needed. The probe I ran fails on A2 and passes on e360a92:

```rust
let table = LiveTable::started().await;
table.append("first").await;
let mut now = table.stream(Vec::new(), Start::Now).await;
let mut after = table.stream(Vec::new(), Start::AfterSeq(seq(1))).await;
table.store.close().await;
assert!(matches!(start_of(&mut now).await, Err(Error::StreamClosed)));
assert!(matches!(start_of(&mut after).await, Err(Error::StreamClosed)));
```

A case for a failed reader (`Error::Read`) on a `Now` stream would also
cover the `shared.failed()` half of `ended()`.

### A7: the server sends no heartbeat while the start is awaited

```diff
--- a/crates/gotoes-server/src/routes/stream/frames.rs
+++ b/crates/gotoes-server/src/routes/stream/frames.rs
@@ -192,7 +192,7 @@
             Source::Opening(opening) => match opening.as_mut().poll(context) {
                 Poll::Ready(opened) => return this.started(opened),
-                Poll::Pending => Poll::Pending,
+                Poll::Pending => return Poll::Pending,
             },
```

No test caught it (gotoes-server and gotoes-postgres, 1289 tests). The
slice says it awaits the start "with heartbeats meanwhile"
(`frames.rs` module doc, `stream` doc). On the PostgreSQL store, a
`latest_n`, time or schema-type start on a reader that is not ready waits
with no deadline, and with this variant the client gets no bytes at all
until then. Every stream that the route tests use reports its start at once:
the memory store, `Items`, `PacedStream`, `PulledStream`, and Postgres `Now`
in `served_start_tests.rs`.

Test needed: a route test over a stream whose `start_after` stays pending
(for example a scripted stream gated on a `Notify`, or the Postgres store
with a `latest_n` start on a reader that is not ready). It asserts that
heartbeat frames arrive before the start frame, and that the start frame
follows once the start resolves.

### A9: a start that fails closes the connection as `StreamEnded`

```diff
--- a/crates/gotoes-server/src/routes/stream/frames.rs
+++ b/crates/gotoes-server/src/routes/stream/frames.rs
@@ -227,7 +227,7 @@
             Err(body) => {
-                self.close(CloseReason::StreamError);
+                self.close(CloseReason::StreamEnded);
```

No test caught it. An observer is told the wrong close reason when a stream
cannot report its start, for example when the store closes. The close-reason
tests cover only an error item after the start frame.

Test needed (`close_reason_tests.rs`): a stream whose `start_after` fails,
for example the memory store closed before the request, gives an observer
`ConnectionClosed` with `CloseReason::StreamError`.

### A10b: the memory store reports `LatestN` as one below the first of the latest n

```diff
--- a/crates/gotoes-memorystore/src/live/cursor.rs
+++ b/crates/gotoes-memorystore/src/live/cursor.rs
@@ -59,7 +59,7 @@
-            Some(state.events.get(first.checked_sub(1)?)?.metadata.seq)
+            Seq::try_from(state.events.get(*first)?.metadata.seq.get() - 1).ok()
```

No test caught it (gotoes-memorystore and gotoes-server). The variant
differs from Go's `cursorBeforeLatestN` only when the stored sequences have
a gap, and an erasure (`erase_aggregate_events`, or expiry) makes one. In
every test the sequences have no gap, so "the stored event before" and "one
below" give the same value. I class it (a), not (b). Erasing events and then
opening a `latest_n` stream is an ordinary use. Also, the doc comment on
`impl LiveStart for QueryStream` in `crates/gotoes-memorystore/src/stream.rs`
describes this variant: "one below the first of the last `n` events the
query selected, `None` when it selected fewer". That doc disagrees with
`cursor.rs`, which uses the stored predecessor and gives `None` when `n` *or
fewer* are selected. An author following the doc would write this variant.

Test needed. The probe I ran fails on A10b and passes on e360a92:

```rust
let store = started();
for carrier in ["acme", "parcel_co", "acme"] {
    let params = EventParams::new("delivery", carrier, quote_received(carrier, "12.50"))
        .with_namespace("quotes").with_owner("owner-a");
    store.add_event_now(params).expect("appended");
}
assert_eq!(store.erase_now(&scope("owner-a", "quotes", "delivery", "parcel_co")), 1);
let mut stream = live_from(&store, Vec::new(), Start::LatestN(1.try_into().unwrap()));
assert_eq!(start_of(&mut stream), Ok(Some(seq(1))));  // A10b gives Some(seq(2))
```

The doc on `QueryStream::start_after` should also be corrected to match
`cursor.rs`.

### A5: the client's historical stream reports "not live" when its open was refused

```diff
--- a/crates/gotoes-client/src/stream.rs
+++ b/crates/gotoes-client/src/stream.rs
@@ -156,10 +156,7 @@
             Ok(Route::Historical(body)) => {
                 let reader = Historical::open(client, body).await;
-                let start = match &reader {
-                    Reader::Failed(error) => Err(error.clone()),
-                    _ => Err(not_live()),
-                };
+                let start = Err(not_live());
```

No test caught it. The doc promises "the error of a stream that failed to
open" for every stream. A historical query that the server refuses (403, 503,
or unreachable) reports `NotSupported(NotLive)` in place of the refusal. Code
that is generic over `EventStore` gets a different error from the client than
from the stores, which return their refusal first. It is a plausible
simplification, so I class it (a).

Test needed (`tests/client/live_start.rs`): a historical query answered with
403 reports `Error::Refused` with that status from `start_after`.

## Passed: class (b)

### A3: the PostgreSQL stream drops the held item when a start fetch completes in a poll

```diff
--- a/crates/gotoes-postgres/src/store_stream/start.rs
+++ b/crates/gotoes-postgres/src/store_stream/start.rs
@@ -106,7 +106,8 @@
             Poll::Ready((stream, _)) => {
-                self.state = after_start(stream, held);
+                drop(held);
+                self.state = after_start(stream, None);
```

No test caught it. This path runs only when the `start_after` future is
dropped while `LiveStarting` holds an item, followed by a `poll_next`. A held
item with a start still pending occurs only when the read in progress
returned an error from `resolve`, for example a failed start query. The start
then has to be resolved again, and the caller drops that wait. The variant
loses that one error item. A careless slip, but its inputs are far from
ordinary use.

Test needed: a stream whose first read fails in its start query (the proxy in
`unreachable_tests`). Call `start_after` while that read is in progress, drop
it while the new start is still pending, then poll the stream. The failed
read's error is the next item.

### A6: the client's snapshot stream reports a start before the first sequence

```diff
--- a/crates/gotoes-client/src/stream.rs
+++ b/crates/gotoes-client/src/stream.rs
@@ -170,7 +170,7 @@
     pub(crate) fn read(events: VecDeque<StreamEvent>) -> Self {
-        Self::new(Reader::Read(events), Err(not_live()))
+        Self::new(Reader::Read(events), Ok(None))
```

No test caught it. `start_after` on a stream from a client snapshot returns
`Ok(None)` in place of `NotSupported(NotLive)`. No test asks a snapshot
stream for its start.

Test needed: `start_after` on a client snapshot's stream gives
`Error::NotSupported` with `UnsupportedReason::NotLive`.

### A8: the server sends a start above the protocol's highest sequence

```diff
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -127,9 +127,6 @@
         .map_err(|error| store_error_body(&error, Request::Single))?;
-    if let Some(seq) = start.filter(|seq| !may_issue(*seq)) {
-        return Err(sequence_too_large(seq));
-    }
```

(With the import of `sequence_too_large` removed.) No test caught it. A
store that reports a start above `MAX_SEQUENCE` gets an `id:` the protocol
forbids, in place of `gotoes.error` (`internal`). Only a store that reports
a sequence above 2^53 - 1 does this.

Test needed: a scripted stream whose `start_after` returns
`Seq` `MAX_SEQUENCE + 1`. The route sends `gotoes.error` with kind
`internal`, the message of `sequence_too_large`, and then ends.

## Passed: class (c)

None.

## Not a fault of the tests, for the author

The doc on `impl LiveStart for QueryStream` in
`crates/gotoes-memorystore/src/stream.rs` describes `LatestN` differently
from the code and from its tests (see A10b).
