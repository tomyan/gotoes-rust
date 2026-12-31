Commit: 8b9b838a301291ce24d3838a50fd41011c660626
Verdict: capped

# Slice SQ2: test adversary review, round 2 (the last)

I reviewed 8b9b838 against 7bad5a9, in a fresh detached worktree with its
own target directory. Every attempt was run with
`cargo nextest run -p gotoes-sqlite --no-fail-fast` under a 600 s timeout.
The baseline is 265 tests, all passed.

In this round the library code changed only in `row::decode`, which now
refuses a row that holds an expiry but no erasure. The rest of the change is
tests.

## Round-one survivors: all refused now

| Round 1 | Variant | Now refused by |
|---------|---------|----------------|
| S1 (M13) | the boundary read ignores `to_seq` | `reads_tests::given_to_seq_below_the_newest_quote_then_the_boundary_is_the_newest_quote_within_it` |
| S2 (M21) | the boundary read ignores the filters | `reads_tests::given_a_newer_quote_of_another_owner_then_the_boundary_is_the_filtered_owners_quote` |
| S3 (M24) | the limited historical read ignores the filters in SQL | `reads_tests::given_a_limit_and_a_filter_that_leaves_out_the_first_events_then_the_limit_counts_its_events` |
| S4 (M26) | the limited historical read ignores a `Time` start in SQL | `reads_tests::given_a_time_start_and_a_limit_then_the_limit_counts_from_the_time` |
| S5 (M19) | times stored as local wall-clock seconds | `reads_tests::given_a_clock_west_of_utc_then_a_time_start_compares_instants` |

I ran the same diffs as in round one against 8b9b838. Each variant fails
exactly the new test named in its row.

## New survivors

### R2-1 (M34, M38, M39): the limited historical read pushes only some filter fields into SQL. Class (a)

The new test for S3 filters only by aggregate ID. If the historical read's
statements keep the aggregate IDs but drop any other field of the filter,
every test still passes. The fields that can be dropped are owners,
namespace, aggregate type and schema types.

M34 is the natural form: an author who pushes only the columns that have an
index into SQL.

```diff
--- a/crates/gotoes-sqlite/src/query.rs
+++ b/crates/gotoes-sqlite/src/query.rs
@@ impl<C: Clock> SqliteStore<C> {
+        let bare = Conditions {
+            filters: conditions.filters.iter().map(|f| Filter::default()
+                .with_aggregate_ids(f.aggregate_ids.clone())
+                .with_schema_types(f.schema_types.clone())).collect(),
+            ..conditions.clone()
+        };
         let from_start = Candidates {
-            conditions: &conditions,
+            conditions: &bare,
```

Result: 265 of 265 passed. Two narrower forms also passed 265 of 265:

- M38 clears only `schema_types` from each filter.
- M39 sets only `namespace` and `aggregate_type` to `None`.

How the read goes wrong: `LIMIT n` takes the first n rows that match only the
fields left in the SQL. The fields the SQL dropped are then applied in Rust,
which removes some of those rows. A paged read filtered by owner, by
namespace or by schema type then returns fewer events than it should.

Test needed: one limited historical read for each such field, where the
first stored event is one that the field refuses. For the owner case, append
`q1` (owner `carrier:swift`), then `q2` and `q3` (owner `carrier:acme`). A
read filtered to `carrier:acme` with limit 2 must give `["q2", "q3"]`. I
wrote this test in the scratch copy; it passes at 8b9b838 and fails under
M34. The schema-type, namespace and aggregate-type tests follow the same
pattern, and they are needed for M38 and M39.

### R2-2 (M32): the new decode check reads only one expiry column. Class (b)

```diff
--- a/crates/gotoes-sqlite/src/sql/row.rs
+++ b/crates/gotoes-sqlite/src/sql/row.rs
-    } else if stored.expires != (None, None, None) {
+    } else if stored.expires.0.is_some() {
```

Result: 265 of 265 passed. Suppose a row has `erasure` 0, `expires_seconds`
NULL, and nanoseconds or an offset still stored. That row is read as an
event with no erasure, where it should fail as storage.

Only a damaged file holds such a row: this store never writes one. That puts
it outside realistic use, so it is class (b).

Test needed: in
`row_tests::given_a_row_the_store_did_not_write_then_its_read_is_storage`,
add the case `UPDATE events SET erasure = 0, expires_seconds = NULL`. The
read must fail with storage.

## Class (c) variants that passed

None.

## Other attempts in this round, all caught

| Id | Wrong implementation | Caught by (one of) |
|----|----------------------|--------------------|
| M35 | `LatestN` statements keep only aggregate IDs and schema types | `query::start_tests::given_a_latest_window_and_a_filter_when_events_it_leaves_out_are_the_newest_then_the_window_holds_the_last_n_it_accepts` |
| M36 | boundary statements keep only aggregate IDs and schema types | `reads_tests::given_a_newer_quote_of_another_owner_then_the_boundary_is_the_filtered_owners_quote` |
| M37 | the live poll keeps only aggregate IDs and schema types | `live::contract_tests::given_the_filter_contract_when_each_case_is_streamed_then_it_delivers_the_contracts_events_before_the_sentinel` |
| M31 | `LatestN` resolved at the system time in place of the store's clock | `reads_tests::given_an_expiry_at_the_clocks_time_then_hidden_and_one_nanosecond_later_shown` |

The 25 attempts that round one caught were not run again. Apart from
`decode`, the library code they edit has not changed.

## Entries for TIDY.md

- `reviews/SQ2/adversary.md`, R2-1, class (a): the limited historical read
  passes if its SQL keeps the aggregate IDs but drops the owners, namespace,
  aggregate type or schema types of a filter (variants M34, M38, M39). The
  test that would refuse it: one limited historical read for each of those
  fields, where the first stored event is one the field refuses. For owners:
  `q1` from `carrier:swift`, `q2` and `q3` from `carrier:acme`, a filter of
  `carrier:acme` with limit 2, giving `["q2", "q3"]`.
- `reviews/SQ2/adversary.md`, R2-2, class (b): `row::decode` passes if it
  refuses an expiry without an erasure only when `expires_seconds` is set
  (variant M32). The test that would refuse it: the case
  `UPDATE events SET erasure = 0, expires_seconds = NULL` in
  `row_tests::given_a_row_the_store_did_not_write_then_its_read_is_storage`,
  expecting storage.
