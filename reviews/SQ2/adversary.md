Commit: d852cf72ee2352ceb2bf780601673d65209c48d7
Verdict: pass

## Re-check at d852cf7 (not a new round)

`git diff 6cb6949 d852cf7 -- . ':!reviews'` changes only the `//!` header
comment of `crates/gotoes-sqlite/src/erasure.rs`: 5 lines added, 3 removed.
The comment now says where the margin and `erasable_before` are copied
from. No code and no test changed, so the pass at 6cb6949 holds.

No class (a) or (b) survivor remains, and no class (c) variant passed.
Verdict at d852cf7: pass.

---

## Re-check at 6cb6949: the merge of origin/main, slice T24 (not a new round)

`git diff 85c21d6 6cb6949 -- crates/gotoes-sqlite` is empty. The merge does
change test code that this crate runs:

- the memory store's `live/reported_start_tests.rs`, which `gotoes-sqlite`
  compiles by `#[path]`
- the kit's contract suites (`contract/latest_schema/*`, `limit.rs`,
  `window.rs`, `resolved_start.rs`, `support.rs`), which
  `tests/contracts.rs` runs

I read these changes. They are:

- a doc comment
- helpers (`count`, `case`, `from_the_latest_request`) moved into the
  shared support code
- one contract case that now checks across both streams
  (`nothing_more_from_any`) where it used to check each stream on its own
- one contract case whose boundary is now another carrier's request, so
  that the two filter lists resolve different starts

None of them loosens a test. `lifecycle/tests.rs` is not one of the files
`gotoes-sqlite` compiles by `#[path]`.

I re-ran a sample of the earlier variants in a fresh worktree at 6cb6949.
I chose the variants that the shared tests and the kit contracts had caught,
with `cargo nextest run -p gotoes-sqlite --no-fail-fast` under a 600 s
timeout. The baseline is 268 tests. Every variant is still refused:

| Variant | Wrong implementation | Refused by (one of) |
|---------|----------------------|---------------------|
| M01 | live poll without `.max(self.start)` | `live::tests::given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come`, `live::start_tests` (2), 4 contracts |
| M02 | historical lower bound `None` | `limit_tests::given_a_limit_after_a_sequence_then_it_counts_from_the_start`, contract `tests_of_every_store` |
| M03 | `to_seq` dropped from `Conditions` | `query::start_tests::given_a_latest_window_and_an_upper_bound_when_read_then_the_window_ends_at_the_bound`, `reads_tests::given_to_seq_below_the_newest_quote_...` |
| M04 | `created_from` dropped | contracts `start_position`, `tests_of_every_store`; `reads_tests::given_a_time_start_and_a_limit_...` |
| M09 | erasure due-check compares seconds only | `erasure::expired_tests::given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept` |
| M20 | historical lower bound only for `AfterSeq` | contract `tests_of_every_store` |
| M25 | live poll ignores `created_from` | contracts `start_position`, `tests_of_every_store` |
| M27 | historical read on the system clock | `traits::tests::given_a_store_on_its_own_clock_when_read_historically_...`, `query::latest_schema_tests::given_a_store_on_its_own_clock_...`, `reads_tests` |
| M28 | live poll on the system clock | 3 `live::start_tests` |
| M29 | boundary reads only the first filter | contract `latest_schema_type` |
| M31 | `LatestN` resolved on the system clock | `live::start_tests::given_a_store_on_its_own_clock_when_read_live_from_the_latest_two_...`, `reads_tests::given_an_expiry_at_the_clocks_time_...` |
| M37 | live poll keeps only the indexed filter columns | `live::contract_tests::given_the_filter_contract_...`, `live::start_tests`, contract `latest_schema_type` |

No class (a) or (b) survivor remains, and no class (c) variant passed.
Verdict at 6cb6949: pass.

---

# History

## Re-check at 85c21d6 (not a new round)

`git diff f0f23ea 85c21d6 -- . ':!reviews'` adds two tests to
`crates/gotoes-sqlite/src/storage_tests.rs` and changes nothing else. I
re-ran the two S6 variants in a fresh worktree at 85c21d6, with
`cargo nextest run -p gotoes-sqlite --no-fail-fast` under a 600 s timeout.
The baseline is 268 tests.

| Variant | Wrong implementation | Now refused by |
|---------|----------------------|----------------|
| V2 (S6) | failed row ranked `i64::MAX` | `storage_tests::given_two_filters_and_the_oldest_row_unreadable_when_one_event_is_read_then_storage` and `storage_tests::given_two_filters_and_the_newest_row_unreadable_when_the_latest_is_read_then_storage` (266 of 268 passed) |
| V5 (S6) | failed row ranked `0` | `storage_tests::given_two_filters_and_the_newest_row_unreadable_when_the_latest_is_read_then_storage` (267 of 268 passed) |

The added tests cannot make a wrong implementation pass. The earlier
searches therefore hold at 85c21d6.

No class (a) or (b) survivor remains, and no class (c) variant passed.
Verdict at 85c21d6: pass.

The S6 entry for TIDY.md is removed from the f0f23ea section below, because
S6 is now refused.

---

## Re-check at f0f23ea: the merge rewrite (not a new round)

`git diff c4bf89e f0f23ea` changes only `crates/gotoes-sqlite/src/sql/merge.rs`.
`Merged::first` now takes `min_by_key` over a rank. `Order::rank` gives
`seq` for `Oldest` and `-seq` for `Newest`, and a failed row has the rank
`i64::MIN`. No test changed in that diff.

I tested only the new merge code, in a fresh worktree at f0f23ea. Each
variant was run with `cargo nextest run -p gotoes-sqlite --no-fail-fast`
under a 600 s timeout. The baseline is 266 tests, all passed.

| Id | Wrong variant | Result |
|----|---------------|--------|
| V1/V6 | ties go to the last statement listed (`max_by_key` over the negated rank) | passed; equivalent: equal heads hold the same event, and `skip` takes it from the others |
| V2 | a failed row ranked `i64::MAX` (taken last) | **passed (266 of 266)**: survivor S6 below |
| V3 | a failed row dropped from the candidates (`Err(_) => None`) | caught by 10 `storage_tests`, for example `given_an_unreadable_row_when_read_historically_then_storage_until_it_is_mended` |
| V4 | `Newest` ranked as `Oldest` (`seq.get()`) | caught by `reads_tests::given_overlapping_filters_when_the_latest_are_read_then_each_event_counts_once` and 2 others |
| V5 | a failed row ranked `0` (`seq.map_or(0, ...)`) | **passed (266 of 266)**: survivor S6 below |

### S6 (V2, V5): a failed row is not taken before the other statements' rows. Class (b)

```diff
--- a/crates/gotoes-sqlite/src/sql/merge.rs
+++ b/crates/gotoes-sqlite/src/sql/merge.rs
-            .min_by_key(|&(_, seq)| seq.map_or(i64::MIN, |seq| order.rank(seq)))
+            .min_by_key(|&(_, seq)| seq.map_or(0, |seq| order.rank(seq)))
```

V5 is shown. V2 is the same edit with `i64::MAX`.

V5 is wrong only for `Newest`, where every rank is negative and so comes
before 0. V2 is wrong for both orders. In both cases, another statement's
row is yielded before the failed row. A read that stops early then returns
a later event where it should fail with `Storage`. A read stops early in two
ways:

- a limit is reached (`LatestN`, `take(limit)`)
- the live poll's `find` reaches an accepted row

The live poll would then move past the row it cannot read, and never
deliver that row once it is mended. This breaks the promise in the
`storage_tests` of `Storage` and then the same event.

Why the tests miss it: every `storage_tests` case reads through one filter,
so the failed row is the only row at the head.

Why class (b): it changes results only when a stored row cannot be read and
the read has two or more filters, which happens only with a damaged file.

Tests that would refuse it, both written in the scratch copy. Each passes
at f0f23ea. The fixture for both: `quote-1` for `delivery-1` (seq 1) and
`quote-2` for `delivery-2` (seq 2), read with the filters
`[delivery-1, delivery-2]`.

1. Spoil seq 1 and read from the beginning with limit 1. The read must fail
   with `Storage`. This refuses V2.
2. Spoil seq 2 and read with `LatestN(1)`. The read must fail with
   `Storage`. This refuses V2 and V5.

The older form of `first` returned a failed row at once, so it did not have
this fault. The two tests were missing at f3e1543 too.

`cargo mutants` on this file reported 13 caught and 3 unviable. Its
mutations do not include a changed constant in `map_or`, which is why it
did not find V2 or V5.

---

# Earlier history

## Re-check at f3e1543 (not a third round)

The round-2 verdict was `capped`, committed at cde7650. The cold review then
changed the slice again, to f3e1543.

`git diff 8b9b838 f3e1543 -- . ':!reviews'` changes only three test files:
`reads_tests.rs`, `sql/row_tests.rs` and `sql/select_tests.rs`. The library
code is the same as at 8b9b838.

Nothing is loosened:

- The `row_tests` cases moved into the `NOT_WRITTEN_BY_THE_STORE` table with
  none removed, and two cases were added.
- The `select_tests` changes are comments only.

The added tests cannot make a wrong implementation pass. So the round-2
search holds at f3e1543, apart from the two survivors, which I re-ran below
in a fresh worktree at f3e1543 (265 of 266 passed in each run).

| Variant | Wrong implementation | Now refused by |
|---------|----------------------|----------------|
| M34 (R2-1) | limited historical read keeps only aggregate IDs and schema types | `reads_tests::given_a_limit_and_each_filter_field_leaving_out_the_first_event_then_the_limit_counts_its_events` |
| M34a (R2-1) | ... drops only owners | the same test |
| M38 (R2-1) | ... drops only schema types | the same test |
| M39 (R2-1) | ... drops namespace and aggregate type | the same test |
| M39a (R2-1) | ... drops only namespace | the same test |
| M39b (R2-1) | ... drops only aggregate type | the same test |
| M32 (R2-2) | `decode` checks only `expires_seconds` for an expiry without an erasure | `sql::row_tests::given_a_row_the_store_did_not_write_then_its_read_is_storage` |
| M32b (R2-2) | `decode` checks only `expires_nanos` | the same test |

No class (a) or (b) survivor remains, and no class (c) variant passed.
Verdict at f3e1543: pass.

The round-2 report follows as it was written for 8b9b838. Its "Entries for
TIDY.md" section is removed, because both of its survivors are now refused.

---

# Slice SQ2: test adversary review, round 2 (the last), with its re-check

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

## New survivors at 8b9b838 (both refused at f3e1543)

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
