Commit: 383a2815a19625d6684aa85935cfd653f4b92a0d
Verdict: capped

# Test adversary, slice SR1, round 2

Commit 383a281 (branch `slice-SR1`), against round 1's commit 9286009.
This is the last round (two rounds at most, founder decision 2026-12-02).
383a281 changes no code: only comments, `MAPPING.md` wording, and tests.

## Method

I used a separate worktree with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=2`, with `timeout` on every test command. Every variant
ran against `cargo nextest run -p gotoes -p gotoes-memorystore
--no-fail-fast` (709 tests). Each variant that passed that run also ran
against `cargo nextest run --workspace` (3086 tests). I reran all of
round 1's variants: the five survivors and the 25 that were caught.

## Round 1's survivors are now refused

| Variant | Refused by |
|---|---|
| m01 (a revision fixes only the first filter that accepts it) | `boundaries_tests::given_two_filters_accepting_the_same_revision_then_it_is_the_boundary_of_both` |
| m27 (stop at the first revision that is not visible) | `boundaries_tests::given_a_revision_expired_at_the_read_then_the_one_before_it_is_the_boundary`, `given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary` |
| m27b (newest revision, or none if not visible) | the same two tests |
| m22 (live: highest stored, not highest assigned) | `gotoes-memorystore live::reported_start_tests::given_the_newest_event_erased_then_a_stream_reports_the_highest_sequence_assigned` |
| m23b (historical `ResolvedStart`: highest stored) | the same test |

Round 1's 25 caught variants (m02 to m21, m24 to m26, m28, m29) are all
still caught.

## New variants that passed (survivors)

### n13: one revision that fixes several filters counts as one. Class (a)

```diff
--- a/crates/gotoes/src/store/query_rules/boundaries.rs
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
@@ -64,8 +64,12 @@ impl Boundaries {
                 .iter_mut()
                 .zip(&any_schema_type)
                 .filter(|(boundary, filter)| boundary.is_none() && filter.matches(metadata));
+            let mut fixed = false;
             for (boundary, _) in unfixed {
                 *boundary = Some(metadata.seq);
+                fixed = true;
+            }
+            if fixed {
                 unresolved -= 1;
             }
         }
```

No test caught it; the workspace passed. This is an easy slip: counting
"events that fixed a boundary" where the code should count "boundaries
fixed". It changes no selected event. When one revision fixes two
filters (overlapping filters, such as one delivery and every delivery),
`unresolved` never reaches zero, and `Selection::new` reads every
remaining event to the end of the store.

The MAPPING row specifies when the read stops: "it reads until every
filter has its boundary or the events end". The row gives this as the
reason the rules take a lazy iterator: "so a store resolves a start
without reading the whole table where the start allows". The unit tests
check the stop by counting reads. For the memory store the variant costs
time only. For the SQLite store this slice prepares, a `LatestOfSchemaType`
query with overlapping filters reads the whole table. Overlapping filters
are an ordinary input. I class it (a) because the slice specifies the
read stop and tests it as behaviour. The founder may judge that a read
cost without a wrong result is not (a); the effect is cost, not results.

Test that refuses it, in `query_rules/boundaries_tests.rs`: events
`received(1, d1)`, `quote(2, d1, REVISED)`, `received(3, d1)`,
`quote(4, d1, REVISED)`, filters `[delivery("delivery-1"),
Filter::default()]`, read through `counted`; `read.get()` is 1. I checked
this test: it passes on 383a281 and fails on n13.

### Note: the historical `Now` answer (earlier code, as in round 1)

n00 is round 1's m23, rebuilt for 383a281: `after: state.highest` changed
to the highest stored sequence in the historical `Now` branch of
`query.rs`. It still passes. The new memory-store test covers live `Now`
and live and historical `LatestN`, but not historical `Now`. 383a281
rewrote only the comment above that line, so the behaviour is earlier
code, and I do not count it against this slice. One more assertion in
`given_the_newest_event_erased_then_a_stream_reports_the_highest_sequence_assigned`
would refuse it: a historical `Now` read reports `Some(2)`.

## New variants that were caught

| Variant | Wrong implementation | Caught by |
|---|---|---|
| n06 | `resumable` judged on the filters with their schema types removed (always resumable for one filter) | `start_tests::given_a_latest_schema_type_start_then_it_reports_one_below_the_boundary_only_for_one_filter` |
| n09 | window count is `min(n, limit)`, not the number selected | `latest_n_tests::given_fewer_than_n_selected_then_it_starts_one_below_the_first_and_keeps_them_all` |
| n12 | the boundary filter drops `boundary.is_none()`, so an older revision overwrites a fixed boundary and is counted again | `gotoes-server routes::query_start_tests::given_a_read_scope_that_narrows_the_filters_then_the_start_is_judged_on_what_it_leaves` (workspace only; `gotoes` and `gotoes-memorystore` pass it) |
| n29 | `LatestN` stops after reading `n` events, selected or not | `gotoes-memorystore live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`, and others |
| n30 | boundary read stops once the first filter has its boundary | `boundaries_tests::given_every_filter_has_its_boundary_then_no_older_event_is_read` |
| n31 | boundary read stops (`break`) at the first event above `to_seq` | `boundaries_tests::given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary` |
| n32 | `LatestN` position `None` (a live stream reads from the first event) | the kit's start-position contract, and others |
| n33 | `Boundaries::selects` with `all` in place of `any` | `gotoes-memorystore query::latest_schema_tests::given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned`, and others |
| n34 | `LatestN` stops at the first event the selection refuses | `gotoes-memorystore live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`, and others |

n12 is caught only by a test in `gotoes-server`, far from the rule. A
`gotoes` unit test would catch it next to the code. That test: filters
`[delivery("delivery-1"), delivery("delivery-2")]` over `quote(1, d2,
REVISED)`, `quote(2, d1, REVISED)`, `received(3, d2)`, `quote(4, d1,
REVISED)`, `received(5, d1)` select `[1, 3, 4, 5]`. I checked it: it
passes on 383a281 and fails on n12. This is not a survivor.

On n12's workspace run one other test failed:
`gotoes-postgres database_tests::live_tests::listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`.
It times reconnects, and the PostgreSQL store does not use
`query_rules`. I count it as a timing failure under load, like round 1's
golden-test timeout, and not as a catch.

## Class (c) variants that passed

None, in either round.

---


# Test adversary, slice SR1, round 1

Round 1 reviewed commit 928600978bc96ec3c04c0db9957d49a1c21ec4b2 and gave `Verdict: fail`.

Base 5211ab4, commit 9286009 (branch `slice-SR1`). Go reference d9c89c7.

## Method

I made each variant in a scratch worktree with its own `CARGO_TARGET_DIR`
and `CARGO_BUILD_JOBS=2`, and ran it under `timeout`. Every variant ran
against `cargo nextest run -p gotoes -p gotoes-memorystore --no-fail-fast`
(707 tests, including the memory store's `contracts` binary, which runs
the kit's `assert_all_stores`). Each variant that survived that run also
ran against `cargo nextest run --workspace` (3084 tests), except m27b,
which behaves the same as m27 on every input the tests use.

On the workspace runs for m22 and m23b one test failed:
`gotoes-postgres buffer::tests::golden::every_script_with_a_rust_form_gives_the_stats_floor_and_reads_go_recorded_after_each_step`
timed out at its 10 s limit. That test does not depend on the variant:
`gotoes-postgres` does not depend on `gotoes-memorystore`, and with m22
applied the test passes alone in 3 s. I count those variants as passing
the suite. (A test that hits its timeout under load is a separate matter
for the gate. I do not count it against this slice.)

## Variants that passed (survivors)

### m01: a revision fixes the boundary of only the first filter that accepts it. Class (a)

```diff
--- a/crates/gotoes/src/store/query_rules/boundaries.rs
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
@@ -64,10 +64,10 @@ impl Boundaries {
                 .iter_mut()
                 .zip(&any_schema_type)
                 .filter(|(boundary, filter)| boundary.is_none() && filter.matches(metadata));
-            for (boundary, _) in unfixed {
+            if let Some((boundary, _)) = unfixed.into_iter().next() {
                 *boundary = Some(metadata.seq);
                 unresolved -= 1;
-            }
+        }
         }
```

No test caught it; the workspace passed. Using `find` or `next` where
every match should count is an easy mistake. It changes the result
whenever two filters of a `LatestOfSchemaType` read overlap, for example
one delivery and every delivery, or a delivery and its carrier. The
second filter then starts at an older revision and the read returns
events before the true boundary. Go's `resolveLatestSchemaBoundaries`
fixes each filter independently. Every multi-filter test
(`given_two_filters_then_each_starts_at_its_own_revision_and_the_reads_are_joined`,
the kit's latest-schema suite) uses filters that no single event
satisfies together.

Test needed, in `query_rules/boundaries_tests.rs`: two filters that both
accept the newest revision. For example events `quote(1, d1, REVISED)`,
`received(2, d1)`, `quote(3, d1, REVISED)`, `received(4, d1)` with filters
`[delivery("delivery-1"), Filter::default()]` select `[3, 4]`; the variant
selects `[1, 2, 3, 4]`. I checked this test: it passes on 9286009 and
fails on m01.

### m27 and m27b: the newest revision is the boundary, or none if it is not visible. Class (a)

m27b, the natural form:

```diff
--- a/crates/gotoes/src/store/query_rules/boundaries.rs
+++ b/crates/gotoes/src/store/query_rules/boundaries.rs
-        let mut boundaries: Vec<Option<Seq>> = vec![None; filters.len()];
+        let mut boundaries: Vec<Option<Option<Seq>>> = vec![None; filters.len()];
@@
-            if !within(metadata, to_seq, now) || metadata.schema_type != schema_type {
+            if metadata.schema_type != schema_type {
                 continue;
             }
@@
-                *boundary = Some(metadata.seq);
+                *boundary = Some(within(metadata, to_seq, now).then_some(metadata.seq));
                 unresolved -= 1;
@@
-            branches: filters.into_iter().zip(boundaries).collect(),
+            branches: filters.into_iter().zip(boundaries.into_iter().map(Option::flatten)).collect(),
```

m27, the same fault written as a `break`:

```diff
             if !within(metadata, to_seq, now) || metadata.schema_type != schema_type {
+                if metadata.schema_type == schema_type { break; }
                 continue;
             }
```

No test caught either. m27 passed the workspace; m27b passed `gotoes` and
`gotoes-memorystore`. This is a plausible misreading of the rule: "the
boundary is the filter's last revision; if that revision is expired or
above `to_seq`, the filter has no boundary". The correct rule takes the
last *visible* revision. The two give different results whenever the
newest revision is expired or above `to_seq` and an older visible
revision is not the filter's first event. A historical read with
`to_seq` below the latest revision is an ordinary application input.

The two tests that cover this case
(`given_a_revision_expired_at_the_read_then_the_one_before_it_is_the_boundary`
and `given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary`)
put the older revision at sequence 1, the filter's first event. "Boundary
at 1" and "no boundary, so the filter alone decides" then select the same
events, and the tests cannot tell them apart.

Test needed, in `query_rules/boundaries_tests.rs`: the older revision
preceded by an event the filter accepts. For example events
`received(1, d1)`, `quote(2, d1, REVISED)`, `received(3, d1)`,
`quote(4, d1, REVISED)`, `expiring(quote(5, d1, REVISED), NOW)`,
`received(6, d1)`, filter `delivery("delivery-1")`: with `to_seq(3)` it
selects `[2, 3]` (the variants give `[1, 2, 3]`), and without `to_seq` it
selects `[4, 6]` (the variants give `[1, 2, 3, 4, 6]`). I checked this
test: it passes on 9286009 and fails on m27.

### m22: the memory store's live stream passes the highest stored sequence, not the highest assigned. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/live.rs
+++ b/crates/gotoes-memorystore/src/live.rs
@@ -99,7 +99,7 @@ impl<C: Clock + 'static> MemoryStore<C> {
         let Ok(resolved) = ResolvedStart::new(
             &selection,
-            state.highest,
+            state.events.last().map(|event| event.metadata.seq),
             now,
             newest_first::<Infallible>(&state),
         );
```

No test caught it; the workspace passed, apart from the unrelated
timeout noted above. The MAPPING row makes `highest` an argument
precisely because "it can be above every stored event once the newest
are erased". Any store author, including the author of the coming SQLite
store with `MAX(seq)`, can easily pass the highest stored sequence. After
an erasure of the newest events, a live `Now` stream, and a live
`LatestN` stream with no events selected, then report a lower
`start_after` than the highest assigned (Go: `nextSeq - 1`). Erasure is a
public operation (`EraserStore`). The unit tests of `ResolvedStart` take
`highest` as given (`Some(seq(9))` over five events), so the rules
themselves are tested; the store's wiring is not.

Test needed, in `gotoes-memorystore` `live/reported_start_tests.rs`, or
better in the kit's `assert_query_start` so that every store runs it:
append two events, erase the aggregate of the newest, then a live `Now`
stream and a live `LatestN(1)` stream whose filter matches nothing both
report `Some(2)`. I checked this test in the memory store: it passes on
9286009 and fails on m22.

### m23b: the same wrong `highest` in the memory store's historical read. Class (a)

```diff
--- a/crates/gotoes-memorystore/src/query.rs
+++ b/crates/gotoes-memorystore/src/query.rs
         let Ok(resolved) = ResolvedStart::new(
             &selection,
-            state.highest,
+            state.events.last().map(|event| event.metadata.seq),
             now,
             newest_first::<Infallible>(&state),
         );
```

No test caught it; the workspace passed, apart from the unrelated
timeout. A historical `LatestN` read with no events selected, after an
erasure of the newest events, reports the highest stored sequence and
not the highest assigned. Test needed: the case from m22, read
historically with `LatestN(1)` and a filter that matches nothing,
expecting `Some(2)`; the kit case would cover both.

### Note: m23, the historical `Now` answer (code this slice did not change)

Changing `after: state.highest` to the highest stored sequence in the
historical `Now` branch of `query.rs`, which is earlier code this slice
did not touch, also passes the workspace. It is the same gap as m22 and
m23b, and the same kit case refuses it. I record it here but do not
count it against this slice.

## Variants that were caught

All ran against `gotoes` and `gotoes-memorystore`. Each row names one
test that failed.

| Variant | Wrong implementation | Caught by |
|---|---|---|
| m02 | `resumable`: only empty schema types, not "holds the type" | `start_tests::given_a_latest_schema_type_start_then_it_reports_one_below_the_boundary_only_for_one_filter` |
| m03 | `Boundaries::resolve` skips a failed read (`let Ok(event) = event else { continue }`) | `boundaries_tests::given_a_failed_read_then_the_selection_fails_with_it` |
| m04 | `ResolvedStart::latest` skips a failed read | `start_tests::given_a_failed_read_then_the_start_fails_with_it` |
| m05 | `ResolvedStart::latest` treats a failed read as the end (`break`) | `start_tests::given_a_failed_read_then_the_start_fails_with_it` |
| m06 | `LatestN` reads while `ends.len() <= wanted` (one too many) | `latest_n_tests::given_n_selected_then_no_older_event_is_read`, and 21 others |
| m07 | limit applied before the reverse (keeps the newest `limit`) | `latest_n_tests::given_a_limit_then_the_window_and_events_are_the_oldest_of_the_last_n` |
| m08 | `LatestN` with none selected reports `None`, not `highest` | `latest_n_tests::given_none_selected_then_it_reads_from_and_reports_the_highest_sequence` |
| m09 | `AfterSeq`: `seq >= after` | `tests::given_an_after_seq_start_then_only_later_events_the_filters_accept_are_selected` |
| m10 | `Time`: `created > from` | `tests::given_a_time_start_then_events_created_at_or_after_it_that_the_filters_accept_are_selected` |
| m11 | `is_expired`: `expires_at < now` | `tests::given_an_expiry_then_an_event_is_expired_from_that_instant_and_not_before_it`, and others |
| m12 | `to_seq`: `seq < to_seq` | `tests::given_a_to_seq_then_an_event_at_it_is_selected_and_one_above_it_is_not`, and others |
| m13 | boundaries resolved with no `to_seq` | `boundaries_tests::given_a_revision_above_the_to_seq_then_the_one_at_or_below_it_is_the_boundary` |
| m14 | boundaries resolved without the expiry check | `boundaries_tests::given_a_revision_expired_at_the_read_then_the_one_before_it_is_the_boundary` |
| m15 | the boundary event selected only when the filter, with its schema types, accepts it | `boundaries_tests::given_a_filter_of_other_schema_types_then_its_boundary_is_still_the_revision_and_is_selected` |
| m16 | boundary read does not stop when every filter has one (`loop`) | `boundaries_tests::given_every_filter_has_its_boundary_then_no_older_event_is_read` |
| m17 | `start_after` ignores `resumable` | `start_tests::given_a_latest_schema_type_start_then_it_reports_one_below_the_boundary_only_for_one_filter` |
| m18 | `LatestN` counts by `matches_filters` alone (no expiry, no `to_seq`) | `latest_n_tests::given_a_to_seq_then_the_last_n_are_at_or_below_it` |
| m19 | `historical: true` always (a live query keeps events) | `latest_n_tests::given_a_live_query_then_it_keeps_the_window_and_not_the_events` |
| m20 | limit truncates the events but not the window | `latest_n_tests::given_a_limit_then_the_window_and_events_are_the_oldest_of_the_last_n` |
| m21 | memory store's `newest_first` yields oldest first | `gotoes-memorystore limit_tests::given_a_limit_with_latest_n_then_the_oldest_of_the_latest_n_are_returned`, and 18 others |
| m24 | memory store's `selected` drops `.take(limit)` | `gotoes-memorystore limit_tests::given_a_limit_after_a_sequence_then_it_counts_from_the_start` |
| m25 | `erasable`: `expires_at <= before` | `gotoes-memorystore erasure::expired_tests::given_an_event_that_expired_exactly_the_margin_ago_then_it_is_kept` |
| m26 | window computed before the limit | `latest_n_tests::given_a_limit_then_the_window_and_events_are_the_oldest_of_the_last_n` |
| m28 | read by sequence ignores expiry | `gotoes-memorystore query::tests::given_an_expired_event_written_in_another_zone_when_read_then_it_is_hidden_by_sequence_and_query` |
| m29 | limit truncates the window only for a historical query (live window keeps all `n`) | `gotoes-memorystore::contracts given_the_tests_of_every_store_then_the_store_keeps_them` |

## Class (c) variants that passed

None.

## Tests needed

1. `query_rules/boundaries_tests.rs`: two overlapping filters that both
   accept the newest revision each start at it (refuses m01).
2. `query_rules/boundaries_tests.rs`: an expired revision, and one above
   `to_seq`, with an older visible revision that is not the filter's
   first event; the older revision is the boundary (refuses m27 and m27b).
3. The kit's `assert_query_start`, or the memory store's
   `live/reported_start_tests.rs` and query tests: after an erasure of the
   newest event, live and historical `LatestN` with none selected, and
   live `Now`, report the highest sequence assigned, not the highest
   stored (refuses m22, m23b, and the earlier m23).

## Entries for TIDY.md

1. `reviews/SR1/adversary.md`, round 2, variant n13, class (a): one
   revision that fixes several filters lowers the count of unresolved
   filters by one, not by the number fixed. With overlapping filters the
   `LatestOfSchemaType` boundary read then reads to the end of the
   events. No result changes; the read stop the MAPPING row specifies
   does. Test that refuses it, in `query_rules/boundaries_tests.rs`:
   filters `[delivery("delivery-1"), Filter::default()]` over
   `received(1)`, `quote(2, REVISED)`, `received(3)`, `quote(4, REVISED)`,
   read through `counted`, read exactly 1 event.
