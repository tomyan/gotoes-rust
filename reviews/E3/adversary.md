Commit: 0353d0bf57a559318dca0a22d01319d9b6418f5a
Verdict: fail

# Slice E3: test adversary, round 1

I reviewed commit 0353d0b on slice-E3, against Go `/home/user/gotoes` at
d9c89c7. I worked in a detached worktree. Each wrong implementation was
run with `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p
gotoes-postgres --no-fail-fast`. The baseline run was 620 tests, all of
which passed. Every change was reverted, and the worktree has been
removed.

30 wrong implementations were tried. 10 were caught. 20 passed: 16 of
class (a) and 4 of class (b). None of the survivors is class (c).

## Finding outside the attempts: two watermark tests check nothing

`watermark_read_tests.rs`, `counted_store`, builds its relay config as
`let mut config = cluster_config(); config.host("127.0.0.1").port(port);`.
`tokio_postgres::Config::host` and `port` *append* a host. They do not
replace one. So the store connects to the first host, which is the
cluster's Unix socket, and never uses the relay.

I printed the count. `measure_filtered_read` returns **0 bytes**, with
the code as committed and with every variant. That makes these two tests
vacuous:

- `given_a_persisted_watermark_when_a_new_store_reads_then_it_starts_from_it`
- `given_four_and_five_digit_checkpoints_when_a_new_store_reads_then_it_starts_from_the_highest`

To check the fix, I built the config from a fresh `Config::new()`: host
127.0.0.1, the relay port, the cluster's user, and dbname `postgres`.
With that config, the committed code receives about 2,060 bytes and
passes. Variant a09 receives 382,610 bytes and fails. The test should
also assert that the count is above 0, so that a relay that is bypassed
fails the test.

## Survivors

Each survivor's diff is given against 0353d0b.

### a01: a `LatestN` start ignores the filters (class a)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
@@ resolve_start, Start::LatestN
                 let query = ReadQuery {
-                    filters: &self.selection.filters,
+                    filters: &[],
```

No test caught it. Every `LatestN` test reads with no filters. With a
filter, the start is taken before the latest N events of the whole table.
The read then returns fewer than N matching events, or none.

**Test needed:** `five_events`, with a filter on `quote_received_v1` and
`LatestN(2)`, reads `["q3", "q5"]`.

### a02: the at-least check compares with the highest row, not the highest sequence assigned (class a)

```diff
--- a/crates/gotoes-postgres/src/store/read.rs
@@ highest_assigned
-            .map(|row| row.try_get::<_, i64>(1))
+            .map(|row| row.try_get::<_, i64>(0))
```

No test caught it. Go's `refuseUncommitted` says why the assigned value
is used: "an append's row can be erased since, the tip's included, and
its sequence was still returned; a rolled-back append's sequence counts
too". Under this variant, a read-your-writes read with `at_least` equal
to an erased tip is refused with `SequenceNotCommitted`.

**Test needed:** append q1 and q2, delete the row at q2 (or roll back an
append above q2), and read with `at_least(q2)`. The read should succeed.

### a03: the schema-type boundaries ignore `to_seq` (class a)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
-            .latest_schema_boundaries(&self.selection.filters, schema_type, self.selection.to_seq)
+            .latest_schema_boundaries(&self.selection.filters, schema_type, None)
--- a/crates/gotoes-postgres/src/store/traits.rs
-                .latest_schema_boundaries(&selection.filters, schema_type, selection.to_seq)
+                .latest_schema_boundaries(&selection.filters, schema_type, None)
```

No test caught it. Only the SQL text of `boundary_query` with a bound is
tested; no read combines `LatestOfSchemaType` with `to_seq`. If a newer
event of the type is above `to_seq`, the read returns nothing.

**Test needed:** `five_events`, `LatestOfSchemaType("quote_received_v1")`
with `to_seq(3)`, reads `["q3"]`. The same case with `at_least` covers
the deferred path.

### a05: no fill waits; a held sequence is polled every 100 ms (class a)

```diff
--- a/crates/gotoes-postgres/src/store/contiguity.rs
@@ pass_gaps_below
-            let wait = watermark == from;
-            match self.pass_or_fill(persisted, missing, wait).await {
+            match self.pass_or_fill(persisted, missing, false).await {
```

No test caught it.

- The events returned are the same.
- Every read that reaches an in-flight append polls on the store's clock
  every 100 ms. It does not wait on the transaction, as Go's
  `advanceWatermark` and the `QueryStream` row require ("waits for a
  transaction that holds a sequence"). That adds up to 100 ms to each
  read and puts polling load on the server.
- I class it (a) because it breaks the documented waiting behaviour that
  applications rely on for latency.

**Test needed:** a seam test with the step clock. A read meets a held
sequence directly above its watermark, and the holder commits. The read
gives the event, and the store's clock records no 100 ms sleep.

### a07: an erased sequence exactly at the persisted watermark is filled (class b)

```diff
--- a/crates/gotoes-postgres/src/store/contiguity.rs
@@ pass_or_fill
-        if bound.is_some_and(|bound| missing <= bound) {
+        if bound.is_some_and(|bound| missing < bound) {
```

No test caught it. Go uses `seq <= b.value` (`persistedBound.covers`).
The only erased-hole tests erase a sequence strictly below the persisted
watermark.

- On a writable store, a marker is written into an erased sequence.
- On a read-only store, the refused fill makes the read wait there.
- The input needs the erased event to sit exactly at a checkpoint's
  watermark. That is realistic but rare, so I class it (b).

**Test needed:** extend
`given_a_cached_watermark_below_an_erased_sequence_then_the_read_passes_it_without_a_marker`
so that the erased sequence equals the checkpoint's watermark. Then
assert that no row is at that sequence afterwards.

### a09: the read's watermark starts at its start, not at the persisted watermark (class a)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
-        self.watermark = start.max(persisted);
+        self.watermark = start;
```

No test caught it, because of the vacuous relay described above. Every
read from the beginning rescans the contiguity of the whole table, which
is what the persisted watermark exists to prevent. With the relay
corrected, the read received 382,610 bytes against a bound of 57,000.

**Test needed:** the two watermark tests above, with the relay config
built from `Config::new()`, and an assertion that the count is above 0.

### a14: an error ends the stream (class a)

```diff
--- a/crates/gotoes-postgres/src/query_stream.rs
-                Poll::Ready((reader, Err(error))) => {
-                    // Go's next `Next` reads again from where the read was.
-                    self.state = State::Idle(Box::new(reader), VecDeque::new());
+                Poll::Ready((_reader, Err(error))) => {
+                    self.state = State::Ended;
```

No test caught it. This is round 1 finding 1 of the rows review, and the
`QueryStream` row now states the rule: an error other than a refusal or a
scan failure is given once, and the next poll reads again. No test fails
a read once and then polls again. An application that logs the error and
polls on receives `None` and takes the read as complete.

**Test needed:** a read whose statement fails once (a `ConnectionSource`
whose first `connection()` fails, as the seam tests already wrap one).
The test asserts one `Err` item, then the events, then `None`.

### a15: rows that do not scan are skipped (class b)

```diff
--- a/crates/gotoes-postgres/src/store/read.rs
@@ read_matching
-                Err(source) => return Ok((events, Some(ReadError::scan("", source)))),
+                Err(_) => {}
```

No test caught it, because no read test has a row that does not scan.

- Under this variant, the bad row is dropped without an error.
- A full batch that holds a bad row is then shorter than 100, so the
  position jumps to `upper`. The good matches between the batch's last
  row and `upper` are lost as well.
- Every column is NOT NULL, so a bad row needs a value written outside
  the API, such as a `created` of `infinity`. That is why I class it (b).

**Test needed:** insert a row with `created = 'infinity'` between two
quotes. The read should give the first quote, then an error from every
later poll.

### a16: a scan failure drops the events before it, and is not repeated (class b)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader.rs
@@ next_batch_below
-        if failure.is_some() {
-            // Go returns the events before the row, then the failure.
-            self.failure = failure;
-            return Ok(events);
+        if let Some(failure) = failure {
+            return Err(Error::Read(failure));
         }
```

No test caught it. The input is the same as for a15, so this is class (b)
for the same reason.

**Test needed:** the a15 test. It should also assert that the stream is
not terminated while it repeats the error.

### a17: a historical stream's end is not terminal (class a)

```diff
--- a/crates/gotoes-postgres/src/query_stream.rs
@@ first_of
         let Some(event) = batch.pop_front() else {
+            self.state = State::Idle(Box::new(reader), batch);
             return ControlFlow::Break(Poll::Ready(None));
         };
```

No test caught it. Only the snapshot (`of_events`) stream's
`is_terminated` is tested. Under this variant, a historical stream
reports `is_terminated() == false` after `None`. It also reads the
database again on the next poll, and can give events after `None`. That
breaks the `FusedStream` contract that `futures::select!` relies on, and
the rule recorded in rows.md's note.

**Test needed:** drain a historical read from the database, and assert
`is_terminated()` after `Ready(None)`. Then append an event, and assert
that the next poll is still `Ready(None)`.

### a18: a time start is not rounded (class b)

```diff
--- a/crates/gotoes-postgres/src/store/traits.rs
-        let start = match crate::round_time::round_time_start(options.start) {
+        let start = match options.start {
```

No test caught it. `round_time_start` is tested only on its own.
PostgreSQL rounds timestamp input half to even. I checked this on the
run's cluster: `.0000025` reads as `.000002`, and `.0000035` as
`.000004`. Go rounds half up first.

- The two differ only for a start whose remainder is exactly 500 ns at an
  even microsecond.
- They differ only when an event was created in that microsecond.

**Test needed:** an event created (by the store's clock) at
`…09:00:00.000002`, read from `Start::Time(…09:00:00.0000025)`, is not
returned.

### a19: a read event has no expiry (class a)

```diff
--- a/crates/gotoes-postgres/src/event_row.rs
-    let mut metadata = EventMetadata::new(seq, key, created, row.try_get::<_, String>(4)?, origin);
-    if let Some(expires_at) = row.try_get::<_, Option<PgTimestamp>>(9)? {
-        metadata = metadata.with_erasure(ErasureConfig::at(expires_at.0));
-    }
+    let metadata = EventMetadata::new(seq, key, created, row.try_get::<_, String>(4)?, origin);
```

(The unused `ErasureConfig` import is removed as well.) No test caught
it.

**Test needed:** the "whole event" test below.

### a20: a read event loses its origin agent (class a)

```diff
-    let origin =
-        Origin::new(row.try_get::<_, String>(10)?).with_agent(row.try_get::<_, String>(11)?);
+    let origin = Origin::new(row.try_get::<_, String>(10)?);
```

No test caught it.

**Test needed:** the "whole event" test below.

### a21: owner and namespace swapped in the read event (class a)

```diff
-        owner: row.try_get(2)?,
+        owner: row.try_get(7)?,
...
-        namespace: row.try_get(7)?,
+        namespace: row.try_get(2)?,
```

No test caught it.

**Test needed:** the "whole event" test below.

### a22: aggregate type and aggregate id swapped in the read event (class a)

```diff
-        aggregate_type: row.try_get(5)?,
-        aggregate_id: row.try_get(6)?,
+        aggregate_type: row.try_get(6)?,
+        aggregate_id: row.try_get(5)?,
```

No test caught it.

**"Whole event" test, for a19 to a22:** no read test compares a read
event's metadata with what was appended. Only `id`, `seq`, `data` and the
position are checked. The test should append a quote with its own owner,
namespace, aggregate type and id, origin actor and agent, and an expiry
in the future. It should then assert that `event_by_seq` and a historical
read each return exactly that metadata, with the `created` time the store
gave it.

### a23: the snapshot append ignores its filters (class a)

```diff
--- a/crates/gotoes-postgres/src/store/snapshot.rs
@@ read_snapshot
-        let mut stream = self.query_events(filters, options).await;
+        let _ = filters;
+        let mut stream = self.query_events(Vec::new(), options).await;
```

No test caught it. The only scoped snapshot test,
`given_an_append_while_the_builder_runs_…`, has only in-scope events in
the table when the snapshot is read. The equivalent slip at the call site
is `read_snapshot(Vec::new())`. A scoped builder is then given every
event in the table.

**Test needed:** a table with an out-of-scope event before the snapshot.
The builder is given only the in-scope events.

### a24: boundaries resolved when the query is made, even with `at_least` (class a)

```diff
--- a/crates/gotoes-postgres/src/store/traits.rs
-        if let (Start::LatestOfSchemaType(schema_type), None) = (&selection.start, at_least) {
+        if let (Start::LatestOfSchemaType(schema_type), _) = (&selection.start, at_least) {
```

No test caught it.

- The test `…the_boundary_is_resolved_at_the_first_poll` gets the same
  answer whenever the boundary is resolved.
- The row and Go's `resolveDeferredBoundaries` resolve the boundary after
  the at-least check, at the first poll.
- Under this variant, an event of the type appended between
  `query_events` and the first poll is not the boundary.
- A failed boundary read also becomes the stream's refusal in place of
  `SequenceNotCommitted`.

**Test needed:** query with `at_least` and `LatestOfSchemaType`, append a
newer event of that type before the first poll, and assert that the read
starts at the newer one.

### a27: every failed fill statement is treated as a refusal (class a)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader.rs
@@ refused_fill
-        let Some(seq) = fill.refused_seq() else {
+        let refused = match &fill {
+            GapFillError::Statement { seq, .. } => Some(*seq),
+            _ => None,
+        };
+        let Some(seq) = refused else {
```

No test caught it. Under this variant, a fill that fails other than as a
write refusal makes the read wait and retry every 100 ms, with no end,
under a "refused" warning. Examples are a statement timeout, a constraint
or trigger error, and a full disk. Go returns the error.

**Test needed:** a trigger on the table that raises for gap-marker
inserts (any SQLSTATE that is not a refusal), and a read over a
rolled-back hole. The read fails, naming the fill, within the test's
deadline, and no `FillRefused` warning is given.

### a29: a failed boundary read gives an empty stream (class a)

```diff
--- a/crates/gotoes-postgres/src/store/traits.rs
-                Err(error) => return QueryStream::refused(Refusal::Read(error)),
+                Err(_) => return QueryStream::of_events(Vec::new()),
```

No test caught it. The row says "a failed boundary read is the stream's
refusal". Under this variant, an application is told that there are no
events.

**Test needed:** `LatestOfSchemaType` on a dropped table. Every poll gives
`Error::Read`, and the stream is not terminated.

### a32: the fill refusal is warned once per store, not once per read (class a)

```diff
--- a/crates/gotoes-postgres/src/store.rs
     checkpoint_refusal_warned: AtomicBool,
+    fill_refusal_warned: AtomicBool,
--- a/crates/gotoes-postgres/src/store/refusals.rs
     pub(crate) fn warn_fill_refused(&self, seq: Seq, error: tokio_postgres::Error) {
+        if self.parts.shared.fill_refusal_warned.swap(true, Ordering::SeqCst) {
+            return;
+        }
```

No test caught it. Each fill-refusal test makes one read. A careless
author could copy the checkpoint's once-per-store pattern.

**Test needed:** two reads, one after the other, on one read-only store,
each held at a refused fill. Two `FillRefused` warnings are given.

## Caught

| Variant | Wrong implementation | Caught by |
|---|---|---|
| a06 | every fill waits (`pass_or_fill(.., true)`) | `given_a_held_sequence_above_the_upper_bound_…`, `given_events_below_a_held_sequence_…` |
| a08 | `anchored = start < persisted` | 7 tests, among them `given_a_read_only_connection_when_a_read_would_record_a_checkpoint_…` |
| a10 | records a checkpoint without the `anchored` check | `given_a_read_starting_above_a_held_sequence_when_it_reads_far_…` |
| a11 | warns at every refused fill | `given_a_read_only_connection_when_its_fill_is_refused_then_it_waits_warns_once_…` |
| a12 | warns at every refused checkpoint | `given_a_read_only_connection_when_reads_pass_several_intervals_then_the_store_warns_once` |
| a25 | position set to the last event of every batch | `seam_tests::given_a_filtered_read_then_it_sends_the_statements_go_sends` |
| a26 | sleeps at an unfilled sequence after progress | `seam_tests::given_a_refused_fill_then_the_read_waits_100_ms_…` |
| a28 | any error from a fill that does not wait reads as held | `given_a_read_only_connection_then_each_fill_fails_naming_the_sequence_and_the_refusal` |
| a30 | the persisted bound read from the cache | `given_a_cached_watermark_below_an_erased_sequence_…` |
| a31 | the snapshot append uses `Attempts::UntilKept` | both snapshot sequence-taken tests |

## Class (c) variants that passed

None.
