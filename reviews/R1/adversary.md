Commit: f46ac416c7e4587e0c77af2d0c8ceeb83bf86954
Verdict: fail

# Test-adversary review, slice R1, round 1

Base 034704c. Worked in a worktree of f46ac41 with its own target
directory. Baseline: `cargo nextest run -p gotoes-memorystore -p
gotoes-server -p gotoes-client` 819 passed; `-p gotoes-postgres -p
gotoes-testkit` 1281 passed (PostgreSQL through the nextest setup script).
Each attempt below was applied alone (C3 and P3 together), run with
`cargo nextest run --no-fail-fast` on the crates named, then reverted.

Nine wrong implementations passed: eight of class (a) and one of class (b).

## Wrong implementations that passed

### S1. Server: a single filter with empty `schema_types` is not resumable (class a)

Crates run: gotoes-server, gotoes-client. 634 passed. No test caught it.

```diff
--- a/crates/gotoes-server/src/routes/window.rs
+++ b/crates/gotoes-server/src/routes/window.rs
@@ -199,8 +199,7 @@ pub(super) fn starts_at_sequence(filters: &[Filter], start: &Start) -> bool {
         Start::LatestOfSchemaType(schema_type) => match filters {
             [] => true,
             [only] => {
-                only.schema_types.is_empty()
-                    || only.schema_types.iter().any(|held| held == schema_type)
+                only.schema_types.iter().any(|held| held == schema_type)
             }
             _ => false,
         },
```

What goes wrong: `from_latest_schema_type` with one filter that has no
schema types (for example `{"namespaces":["quotes"]}`, the usual shape) gets
an empty `id:` and `after: null` even though the store reports a start. A
reconnect before the first event then works out the start again, which is
the gap decision 92 closes. The route tests use only no filter, `[{}, {}]`
and `[{"schema_types":["quote_withdrawn_v1"]}]`. The kit's
`LatestOfSchemaType` case uses no filter and `[of::<Tail>()]` but never one
filter with empty schema types, so the served kit runs do not catch it
either.

Test needed: add one filter with empty schema types and another field set
(e.g. `Filter::default().with_namespace(..)` or an aggregate type) to the
kit case `latest_of_schema_type` (`resolved_start.rs`), expecting
`Some(seq(1))`. Through `served_kit_tests` and the client's contract suite
this refuses S1 and P1. Alternatively add a route test with
`[{"namespaces":[...]}]` that expects `id: <n>`.

### P1. PostgreSQL: the same omission in `boundary_start` (class a)

Crate run: gotoes-postgres (includes `kit_tests` and `served_kit_tests`).
994 passed. No test caught it.

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
@@ -187,8 +187,7 @@ impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
         let resumable = match self.selection.filters.as_slice() {
             [] => true,
             [only] => {
-                only.schema_types.is_empty()
-                    || only.schema_types.iter().any(|held| held == schema_type)
+                only.schema_types.iter().any(|held| held == schema_type)
             }
             _ => false,
         };
```

What goes wrong: a PostgreSQL `LatestOfSchemaType` stream with one filter
that has no schema types reports `None`. The server's own rule still treats
that filter as resumable, so it writes `id: 0` / `after: 0`. A client that
reconnects or resumes before the first event then reads from the first
event and delivers events from below the boundary. The memory store has the
same expression, but there the no-filter case also goes through it (its
branches become `[Filter::default()]`), so the kit catches the memory
version. Inspection only, not run.

Test needed: the kit case given under S1.

### M1. One filter holding the type with other types is not resumable (class a)

Crates run: gotoes-memorystore, gotoes-testkit, gotoes-client,
gotoes-server. 1106 passed. No test caught it.

```diff
--- a/crates/gotoes-memorystore/src/latest_schema.rs
+++ b/crates/gotoes-memorystore/src/latest_schema.rs
@@ -37,7 +37,7 @@ impl LatestSchemaBoundaries {
         let resumable = match branches.as_slice() {
             [only] => {
                 only.schema_types.is_empty()
-                    || only.schema_types.iter().any(|held| held == schema_type)
+                    || only.schema_types == [schema_type.clone()]
             }
             _ => false,
         };
```

What goes wrong: a filter of several schema types, one of them the start's
type (e.g. `["quote_received_v1","quote_withdrawn_v1"]` from the latest
`quote_received_v1`), reports `None`, so the stream cannot be resumed. No
test anywhere uses a filter with more than one schema type together with
`LatestOfSchemaType`. The same edit in the PostgreSQL `boundary_start` and
the server's `starts_at_sequence` is uncovered for the same reason
(inspection; not run). A server-only version gives `id:` empty against a
store that reports a start, and a PostgreSQL-only version gives `id: 0` (as
P1).

Test needed: add `Filter::default().with_schema_types([Tail::SCHEMA_TYPE,
Boundary::SCHEMA_TYPE])` to the kit case `latest_of_schema_type`, expecting
`Some(seq(1))`. It runs on both stores and through the server.

### S2. Server: resumability judged on the request's filters, not the narrowed ones (class a)

Crates run: gotoes-server, gotoes-client. 634 passed. No test caught it.

```diff
--- a/crates/gotoes-server/src/routes/query.rs
+++ b/crates/gotoes-server/src/routes/query.rs
@@ -44,8 +44,8 @@ pub(crate) async fn query<S: EventStore>(
         let caller = identify(&shared, &head).await?;
         let (filters, options) = read_query(body, shared.limits.max_body_bytes.get()).await?;
+        let at_sequence = starts_at_sequence(&filters, &options.start);
         let access = read_access(caller.as_ref(), filters).await?;
-        let at_sequence = starts_at_sequence(&access.filters, &options.start);
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -120,9 +120,9 @@ async fn open<S: EventStore>(
     let to_seq = options.to_seq;
+    let at_sequence = starts_at_sequence(&filters, &options.start);
     let reads = async {
         let access = read_access(caller.as_ref(), filters).await?;
-        let at_sequence = starts_at_sequence(&access.filters, &options.start);
```

This is where the code stood before the slice, with only the new argument
added, so it is an easy mistake to make. What goes wrong: on an authorised
server, a read grant can narrow a request with no filter into several
filters, or into one whose schema types leave the type out (`grant.narrow`
in `authorisation.rs`). The server then decides "at a sequence" while the
store reports `None`, and writes `id: 0` / `after: 0`. A reconnect or resume
before the first event then reads from the first event. No route test
combines `from_latest_schema_type` with a read scope.

Test needed: a stream-route test and a query-route test on an authorised
server whose read grant narrows `[]` to two filters (or to a filter whose
schema types leave the type out). They should expect an empty `id:` and
`"after": null` for `from_latest_schema_type`, and, the other way round, a
sequence when the narrowed query is resumable.

### C1. Client: `from_time` optional on the first start (class a)

Crate run: gotoes-client. 275 passed. No test caught it.

```diff
--- a/crates/gotoes-client/src/stream/window.rs
+++ b/crates/gotoes-client/src/stream/window.rs
@@ -145,9 +145,7 @@ pub(super) fn read_from_time(
     if !asked.at_time {
         return Ok(None);
     }
-    fields
+    Ok(fields
         .and_then(|fields| field(fields, "from_time"))
-        .and_then(time)
-        .map(Some)
-        .ok_or("the first start of a query from a time without a from_time that is a time")
+        .and_then(time))
 }
```

What goes wrong: MAPPING's client row and TIDY item 4 say that a first
start line or start frame of a `from_time`/`from_interval_ms` query without
a readable `from_time` is `Error::Response` and is not retried. With this
edit the client accepts it: `start_time` gives `None`, a reconnect sends
the original interval again, and a `from_time` that does not parse is
silently ignored. Against a server built before this slice, which TIDY item
4 says is refused, the stream runs and selects events again from a
different time. No client test sends a time-start response without
`from_time` or with one that does not parse.

Test needed: client tests in `resolved_start.rs` (historical and live) in
which the first start line `{"start":{"after":null}}`, and the first start
frame `id:\n\n`, of a `from_interval_ms` query, and one with
`"from_time":"not a time"`, give `Error::Response` after exactly one
request.

### C2. Client: a historical `after: 0` from a schema type is resent as asked (class a)

Crate run: gotoes-client. 275 passed. No test caught it.

```diff
--- a/crates/gotoes-client/src/stream/resend.rs
+++ b/crates/gotoes-client/src/stream/resend.rs
@@ -83,8 +83,10 @@ impl Resend {
             (Start::Time(_) | Start::Interval(_), Some(time)) => {
                 self.options.start = Start::Time(time);
             }
-            (Start::LatestOfSchemaType(_), _) if started.at_sequence => {
-                self.options.start = started.after.map_or(Start::Beginning, Start::AfterSeq);
+            (Start::LatestOfSchemaType(_), _) => {
+                if let Some(after) = started.after {
+                    self.options.start = Start::AfterSeq(after);
+                }
             }
             _ => {}
         }
```

What goes wrong: the server sends `after: 0` when no event of the type
exists yet or the boundary is sequence 1. A cut-off historical query then
sends `from_latest_schema_type` again in place of a start from the first
event. If an event of the type was appended in between, the resumed query
starts at that event and drops the earlier ones. This mistake comes
naturally from `Started.after` being `None` for both null and 0. The test
`given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence`
covers `after: 4` and `after: null` only.

Test needed: a third case in that test, `{"after":0}`, expecting the second
request to have neither `from_latest_schema_type` nor `since_sequence`
(`{}`).

### P2. PostgreSQL: an empty historical `LatestN` reports the persisted watermark (class a)

Crate run: gotoes-postgres. 994 passed. No test caught it.

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/start.rs
@@ -86,8 +86,7 @@ impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
         if self.window != Some(StartWindow::Empty) {
             return Ok(start);
         }
-        let highest = self.store.highest_assigned().await?;
-        Ok(highest.map_or(0, Seq::get))
+        Ok(self.watermark)
     }
```

What goes wrong: `self.watermark` here is the cached persisted watermark,
which can be behind the highest sequence assigned (in-flight transactions,
or the cache's refresh interval). The MAPPING row and TIDY item 3 say that
an empty historical `LatestN` reports the highest sequence assigned, as a
historical `Now` read does. With this edit it reports less soon after an
append. The kit case `latest_n_without_matches` waits for the reader to
catch up (`holding` calls `caught_up`), so the two values are equal there.
A historical `latest_n` query is not resumed, so only the reported value
changes, but it changes for ordinary queries made just after a write.

Test needed: a PostgreSQL test (`database_tests`) that appends, then
straight away (inside the watermark cache's refresh interval, or with a
transaction held open below a committed one) makes a historical
`LatestN(1)` query that matches nothing. It should expect `start_after` to
equal the highest assigned sequence, the same value a historical `Now`
query reports at that moment.

### S3. Server: the year-0 clamp removed (class a)

Crates run: gotoes-server, gotoes-client. 634 passed. No test caught it.

```diff
--- a/crates/gotoes-server/src/routes/window.rs
+++ b/crates/gotoes-server/src/routes/window.rs
@@ -159,9 +159,7 @@
 fn time_json(time: OffsetDateTime) -> Result<String, ErrorBody> {
     let not_written = || internal("a time cannot be written as RFC 3339 in UTC");
-    let year_zero = OffsetDateTime::from_unix_timestamp(YEAR_ZERO).map_err(|_| not_written())?;
     let utc = time
-        .max(year_zero)
         .checked_to_offset(UtcOffset::UTC)
         .ok_or_else(not_written)?;
```

(The constant was kept with an `#[expect(dead_code)]` so that the edit
compiles; an author would delete it.)

What goes wrong: a `from_interval_ms` that reaches back before year 0 (the
server accepts up to 2^64 − 1 ms, and a client may send such a value to mean
"everything") is no longer written as `0000-01-01T00:00:00Z`. Instead the
store's saturated time is written in a form that is not RFC 3339, or is
refused as `internal`. TIDY item 5 says such requests are served today, so
the slice would break them. No test sends an interval that reaches before
year 0.

Test needed: route tests (stream and query) with `from_interval_ms`
18446744073709551615, expecting `"from_time":"0000-01-01T00:00:00Z"` on
the start frame's `data:` line and on the start line.

### S4. Server: the clamp at the wrong bound (class b)

Crates run: gotoes-server, gotoes-client. 634 passed. No test caught it.

```diff
--- a/crates/gotoes-server/src/routes/window.rs
+++ b/crates/gotoes-server/src/routes/window.rs
@@ -174,7 +174,7 @@
-const YEAR_ZERO: i64 = -62_167_219_200;
+const YEAR_ZERO: i64 = 0;
```

What goes wrong: every `from_time`, and every window `created`, before 1970
is written as `1970-01-01T00:00:00Z`. A wrong constant like this is an
accident, not intent. The events selected change only if some event was
created before 1970, but the reported `from_time`, and so the client's
`start_time`, is wrong for any request with an earlier time, such as
`"from_time":"1900-01-01T00:00:00Z"`. Times before 1970 are outside
realistic use for event times, so this is class (b).

Test needed: a route test with `"from_time":"1900-01-01T00:00:00Z"`
expecting that time written back, together with the year-0 test under S3.
The two tests together pin the bound.

## Wrong implementations that were caught

- **M2.** Memory store: an empty `LatestN` reports `None`
  (`None => state.highest` changed to `None => None` in `live/cursor.rs`).
  Caught by
  `live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`,
  `contract::fault_tests::resolved_start_tests::resolved_start_keeps_the_memory_store`,
  `the_memory_store_keeps_the_query_start_contract` and four other tests.
- **C3.** Client: a historical schema-type query with `after: null` resumed
  from the first event (the `if started.at_sequence` guard removed in
  `resend.rs`). Caught by
  `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence`
  and
  `live_empty_start::given_a_connection_closed_after_an_empty_start_frame_then_the_reconnect_repeats_the_request_without_last_event_id`.
- **P3.** PostgreSQL: an empty live `LatestN` starts at 0, not at the bound
  (the `bound.get()` branch in `ordered_reader/live.rs` replaced by
  `start`). Run together with C3. Caught by
  `database_tests::kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`
  and `served_kit_tests`.

Also looked at, not run, because the tests clearly refuse them:
- Dropping the `[] => true` arm, in the server or in PostgreSQL. The no-filter
  route test (`id: 2`) and the kit's no-filter case refuse it.
- Ignoring `resumable` in the memory store's `start_after`. The kit's
  `[of::<Boundary>()]` case refuses it.
- Resending only an `Interval` and not a `Time` (`set_started`). The client
  test of a live stream from a time refuses it.
- Dropping `from_time` from the historical start line. The table in
  `query_start_tests` refuses it.
- `start_time` returning `None` for `Time` on live PostgreSQL. The kit's
  `StartTime` case refuses it on both deliveries.

## Class (c) variants that passed

None were attempted. One point for the founder: no test checks that the
PostgreSQL `start_time` is rounded to the microsecond. The kit uses whole
microseconds on purpose. `time_start` reads the selection, which is already
rounded, so leaving the rounding out would take a deliberate move of the
rounding step. A kit or PostgreSQL test with `Start::Time` at
`…00.1234567` expecting `…00.123457` would refuse it.

## Tests needed (summary)

1. Kit `latest_of_schema_type`: one filter with empty schema types and
   another field set, and one filter holding the type and another type,
   each expecting `Some(seq(1))`. Refuses S1, P1 and M1, and M1 also in its
   server and PostgreSQL forms.
2. Server route tests on an authorised server whose read grant narrows the
   filters, for `from_latest_schema_type` (stream and query). Refuses S2.
3. Client tests: a first time-start start line or start frame without a
   `from_time`, or with one that does not parse, gives `Error::Response`.
   Refuses C1.
4. Client test: a historical schema-type query whose start line has
   `after: 0`, cut off, is resent with no start option. Refuses C2.
5. PostgreSQL test: an empty historical `LatestN` made before the persisted
   watermark has caught up reports the highest sequence assigned. Refuses
   P2.
6. Server route tests: `from_interval_ms` 2^64 − 1 writes
   `0000-01-01T00:00:00Z`, and a `from_time` in 1900 is written back as
   sent. Refuses S3 and S4.
