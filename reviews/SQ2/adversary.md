Commit: 7bad5a9801d1dee216cd44aafcbe5a8b2f6b4b90
Verdict: fail

# Slice SQ2: test adversary review, round 1

Base 0a3b67e, reviewed commit 7bad5a9 (detached worktree, own target
directory). Every attempt was run with
`cargo nextest run -p gotoes-sqlite --no-fail-fast` under a 600 s timeout.
That runs the unit tests, the shared memory-store tests and the kit contract
suites (`tests/contracts.rs`). The baseline is 256 tests, all passed.

## What the tests cannot see

The select text tests (`sql/select_tests.rs`) fix the exact text and
parameters of every statement, so an edit inside `select.rs` fails them.
The gap is one level up: which `Conditions` and `Candidates` are passed to
the statements. The callers apply `Selection::accepts` again to the rows SQL
returns, so a statement that is wider than the selection gives the right
result only while the read has no limit. Three reads put a limit in the SQL:

- the boundary read (`LIMIT 1` per filter)
- the historical `selected` read (`LIMIT options.limit` per filter)
- the live poll (`LIMIT 1` per filter)

If one of these statements loses a condition, the read silently returns
fewer events, or the wrong start. The tests catch this for the live poll and
for `LatestN`, but not for the boundary read or for the historical read with
a limit (survivors 1, 3 and 4).

## Survivors

### S1 (M13): the boundary read ignores `to_seq`. Class (a)

```diff
--- a/crates/gotoes-sqlite/src/sql/read.rs
+++ b/crates/gotoes-sqlite/src/sql/read.rs
@@ pub(crate) fn boundary<T>(
-    let only = SchemaTypes::Only(schema_type);
+    let only = SchemaTypes::Only(schema_type);
+    let c2 = Conditions::from(candidates.conditions.filters.clone());
+    let cand = Candidates { conditions: &c2, ..*candidates };
+    let candidates = &cand;
```

(A boundary built from the filters alone, as the snapshot builds its
conditions.) Every test passed (256 of 256). The statement returns the newest
event of the type, which can be above `to_seq`. `Boundary::resolve` refuses
that event and has nothing more to read, so no boundary is found and the read
starts from the beginning. The kit's `to_seq_below_a_later_boundary` and the
memory store's
`given_an_upper_bound_below_the_last_boundary_then_the_read_starts_from_the_last_boundary_within_it`
do not catch it: in both, the boundary within `to_seq` is the first event,
so "from that boundary" and "from the beginning" give the same events.

Test needed: a `LatestOfSchemaType` read with `to_seq`, where an event comes
before the boundary within `to_seq` and a later boundary is above `to_seq`.
For example: `before` (a step), `boundary-1` (a quote), `tail` (a step,
`to_seq`), then `boundary-2` (a quote). The read must give
`["boundary-1", "tail"]`. I wrote this test as
`adversary_boundary_below_to_seq_with_an_earlier_event`; it passes at
7bad5a9 and fails under S1.

### S2 (M21): the boundary read ignores the filters. Class (a)

```diff
--- a/crates/gotoes-sqlite/src/sql/read.rs
+++ b/crates/gotoes-sqlite/src/sql/read.rs
@@ pub(crate) fn boundary<T>(
-    let only = SchemaTypes::Only(schema_type);
+    let only = SchemaTypes::Only(schema_type);
+    let c2 = Conditions { filters: Vec::new(), ..candidates.conditions.clone() };
+    let cand = Candidates { conditions: &c2, ..*candidates };
+    let candidates = &cand;
```

This is the lazy form, `SELECT ... WHERE schema_type = ? ORDER BY seq DESC
LIMIT 1`, with no filter conditions. Every test passed (258 of 258). If
another owner's event of the type is newer, it is the only row returned. The
filters refuse it, no boundary is found, and the read starts from the
beginning. A store that holds several owners and reads from each owner's
latest snapshot meets this case all the time.

Test needed: owner `carrier:acme` appends `before`, then `boundary` (a
quote), then `tail`; owner `carrier:swift` then appends a quote. A read
filtered to `carrier:acme` from `LatestOfSchemaType("quote_received_v1")`
must give `["boundary", "tail"]`. I wrote this test as
`adversary_boundary_of_another_owner_is_newer`; it passes at 7bad5a9 and
fails under S2.

### S3 (M24): the historical read with a limit ignores the filters in SQL. Class (a)

```diff
--- a/crates/gotoes-sqlite/src/query.rs
+++ b/crates/gotoes-sqlite/src/query.rs
@@ impl<C: Clock> SqliteStore<C> {
+        let bare = Conditions { filters: Vec::new(), ..conditions.clone() };
         let from_start = Candidates {
-            conditions: &conditions,
+            conditions: &bare,
             after: started.after,
             now,
         };
```

Every test passed (259 of 259). `LIMIT n` takes the first n events of the
whole table, and the filters, applied afterwards in Rust, drop some of them.
The read returns fewer than n events even though more match. Every filtered
paged read is affected.

Test needed: append events for `delivery-2`, `delivery-1` and `delivery-1`,
then read with the filter `delivery-1` and limit 2. The read must give
`["q2", "q3"]`. I wrote this test as
`adversary_limit_with_a_filter_that_leaves_out_the_first`; it passes at
7bad5a9 and fails under S3.

### S4 (M26): the historical read with a limit ignores a `Time` start in SQL. Class (a)

```diff
--- a/crates/gotoes-sqlite/src/query.rs
+++ b/crates/gotoes-sqlite/src/query.rs
@@ impl<C: Clock> SqliteStore<C> {
+        let bare = Conditions { created_from: None, ..conditions.clone() };
         let from_start = Candidates {
-            conditions: &conditions,
+            conditions: &bare,
             after: started.after,
             now,
         };
```

Every test passed (260 of 260). `Start::Time` with a limit returns events
created before the time from SQL, Rust drops them, and the read comes back
short or empty. M04, which drops `created_from` everywhere, is caught only by
the live and kit paths. No test reads a `Time` start with a limit.

Test needed: `before` is created at START and `at` at START + 1 s. A read
from `Start::Time(START + 1 s)` with limit 1 must give `["at"]`. I wrote
this test as `adversary_time_start_with_a_limit`; it passes at 7bad5a9 and
fails under S4.

### S5 (M19): times stored as local wall-clock seconds while statements compare UTC seconds. Class (b)

```diff
--- a/crates/gotoes-sqlite/src/sql/row.rs
+++ b/crates/gotoes-sqlite/src/sql/row.rs
@@ impl Written {
-            .map(time);
-        let (created_seconds, created_nanos, created_offset) = time(metadata.created);
+            .map(local);
+        let (created_seconds, created_nanos, created_offset) = local(metadata.created);
@@
+fn local(at: OffsetDateTime) -> Time {
+    let (s, n, o) = time(at);
+    (s + o, n, o)
+}
@@ pub(super) fn at(stored: Time) -> Result<OffsetDateTime, Error> {
-    let local = seconds
-        .checked_add(i64::from(offset.whole_seconds()))
+    let local = Some(seconds)
```

Every test passed (257 of 257). The round trip is exact, so `row_tests` and
the far-times test pass. The `created_seconds` column then holds the
wall-clock seconds of the time in its own offset, while the `Time`-start
condition binds UTC seconds. An expiry is always converted to UTC by
`gotoes::prepare`, so only the creation time is affected, and only when the
store's `Clock` returns a time that is not in UTC. The `Clock` documentation
says it returns UTC, which is why this is class (b) and not (a). The store
does accept such a clock and keeps its offset (requirement 3, and
`given_metadata_with_an_empty_agent_and_far_times...`). With a clock west of
UTC, a `Time` start leaves out events created at or after the time. The
existing offset tests do not catch it because they put the offset on the
query's time or the expiry, never on the clock.

Test needed: a store on a clock at START in UTC-05:00. Append `before`,
advance 1 ns, append `at`. A read from `Start::Time(START + 1 ns)` (UTC)
must give `["at"]`. I wrote this test as
`adversary_time_start_on_a_clock_west_of_utc`; it passes at 7bad5a9 and
fails under S5.

## Class (c) variants that passed

None.

## Attempts that the tests caught

| Id | Wrong implementation | Caught by (one of) |
|----|----------------------|--------------------|
| M01 | `live.rs`: `after: self.position` (drops `.max(self.start)`) | `live::tests::given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come`, 4 contracts |
| M02 | `query.rs`: `from_start.after = None` | `limit_tests::given_a_limit_after_a_sequence_then_it_counts_from_the_start` |
| M03 | `Conditions::new`: `to_seq: None` | `query::start_tests::given_a_latest_window_and_an_upper_bound_when_read_then_the_window_ends_at_the_bound` (the only test) |
| M04 | `Conditions::new`: `created_from` always `None` | contracts `start_position`, `tests_of_every_store` |
| M05 | `merge.rs`: no `skip` (duplicates) | `reads_tests::given_overlapping_filters_*` |
| M06 | `merge.rs`: `Newest` compares as `Oldest` | `reads_tests::given_overlapping_filters_when_the_latest_are_read_then_each_event_counts_once` |
| M07 | `merge.rs`: a failed row skipped (`continue`) | 10 `storage_tests` |
| M08 | `query.rs` `selected`: no `.take(limit)` after the merge | `reads_tests::given_overlapping_filters_when_read_from_the_beginning_then_each_event_once_in_order` (the only test) |
| M09 | `DUE`: compares seconds only | `erasure::expired_tests::given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept` |
| M10 | `newest`: statements ordered `ASC` | 15 tests |
| M11 | `boundary`: statements ordered `ASC` | `query::latest_schema_tests::given_two_boundaries_then_the_read_starts_from_the_last` and others |
| M12 | `boundary`: the filter's schema types in place of `Only(t)` | 8 tests |
| M15 | `row::time` gives local seconds (shared by reads and writes) | `select_tests::given_every_bound_then_each_condition_in_order_with_its_parameters` (the only test) |
| M16 | `row::at` through `from_unix_timestamp(..).to_offset(..)` | `row_tests::given_the_extreme_times_in_the_extreme_offsets...` |
| M17 | an empty agent written as `NULL` | `row_tests::given_empty_text_in_every_field_and_an_empty_agent...` |
| M18 | `erasure` column = has an expiry | `row_tests::given_an_erasure_without_a_time_then_it_reads_back_apart_from_no_erasure` |
| M20 | `from_start.after` only for `AfterSeq` (forgets the boundary) | contract `tests_of_every_store` |
| M22 | `newest` (`LatestN`) ignores the filters | 4 tests |
| M23 | live poll ignores the filters | 5 tests |
| M25 | live poll ignores `created_from` | contracts `start_position`, `tests_of_every_store` |
| M27 | historical read: system time in place of the store's clock | `traits::tests::given_a_store_on_its_own_clock_when_read_historically...` |
| M28 | live poll: system time in place of the store's clock | 3 `live::start_tests` |
| M29 | boundary: only the first filter's statement | contract `latest_schema_type` |
| M30 | `run`: only the first statement's rows | 7 tests |

Equivalent edits, not counted as wrong implementations:

- `DUE` with `<=`: `erasable` filters the rows again, so it is equivalent.
- `to_seq` dropped only from the live poll, or only from the unlimited
  historical read: `to_seq` is an upper bound on an oldest-first read, so it
  is equivalent.
- `skip` limited to later statements: `first` breaks ties towards the lowest
  index, so it is equivalent.
- `self.position.or(self.start)` in the live poll: equivalent to `max`.

## Tests to add (round 1, verdict fail)

1. S1: a `LatestOfSchemaType` read with `to_seq` below a later boundary,
   where an event comes before the boundary within `to_seq`.
2. S2: a `LatestOfSchemaType` read whose filter refuses a newer event of
   the type, for example another owner's, where an event comes before the
   accepted boundary.
3. S3: a historical read with a filter and a limit, where the first stored
   event is one the filter refuses.
4. S4: a historical `Time`-start read with a limit, where an earlier event
   comes before the time.
5. S5: a `Time`-start read on a store whose clock is west of UTC.

These five tests, written against 7bad5a9, each pass there and each fail
under its variant.
