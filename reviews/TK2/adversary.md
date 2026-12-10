Commit: 4fe8bdaae471d8a0d7be6de3d7dbd3dd86519753
Verdict: capped

## Confirm at 4fe8bda (2026-12-10)

A confirm of no new code, not a new round. `git diff 54af124 4fe8bda --stat -- crates` is empty: since 54af124 the branch has only docs commits (f0b1b5e, f2bb1ba, 43a8367) and the merge 4fe8bda of origin/main 2022bb6 (PLAN.md decision 75 and a TIDY line). The five survivors of round 2 (t1, q1/q2/st1, nw1, p3', st3) are each still entered in `TIDY.md` "2026-12-10, slice TK2" item 6, with their class and the test that would refuse them. I ran no new attacks and no tests. The verdict stays `capped` with the same survivors; the round-2 report at 54af124 follows unchanged.

## Round 2 at 54af124

Test adversary review, round 2 (the last), of slice TK2 (`assert_all_stores`, `next_within` / `NextWithin`). Round 1 failed at f068323. 54af124 adds the tests that answer round 1 (3252eb0, 83e8928) and merges origin/main (dcdd5a5, slice E8). Go reference d9c89c7.

Method: a detached worktree of 54af124 under the session scratch directory, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. I applied each wrong implementation alone and ran `timeout 600 cargo nextest run -p gotoes-testkit --no-fail-fast`. Baseline: 200/200 kit tests pass. I ran the suite variants that passed the kit again as one combined set on `gotoes-testkit`, `gotoes-memorystore` and `gotoes-client`, the crates that call `assert_all_stores` (561 tests). The `next_within` variants that passed the kit I ran on the whole workspace (2634 tests), because five crates call `next_within`. I reverted each edit after its run and removed the worktree at the end.

## Round-1 survivors at 54af124: all refused

| # | Wrong implementation | Refused by |
|---|---|---|
| m01 | `Ok(again) => assert_eq!(again, first, …)` becomes `Ok(_again) => {}` | `identical_retry_refuses_a_retry_answered_with_another_sequence` |
| m24 | `Ok(again) => panic!("{again}")` | `identical_retry_keeps_a_retry_answered_as_success` |
| m02 | drop `assert_eq!(exists.seq, Some(first), …)` | `identical_retry_refuses_a_detail_naming_another_sequence` |
| m09 | drop the namespace check of the events read | `namespace_query_reads_the_namespace` |
| m10 | `orders.len() >= 3` | `aggregate_type_query_refuses_a_duplicate` |
| m12 | `orders.len() <= 3` | `aggregate_type_query_reads_the_third` |
| m11 | drop the aggregate-type check of the events read | `aggregate_type_query_reads_the_aggregate_type` |
| m20 | sort `read` before the comparison | `streamed_refuses_another_order` |
| m27 | `Err(_) => break` in `historical` | `namespace_query_refuses_an_error_at_the_end` |
| m23 | `Start::Beginning` becomes `Start::Now` | `streamed_reads_from_the_beginning` |
| n01 | `deadline: Some(Box::pin(sleep(within)))` in the constructor | `given_a_read_made_before_it_is_awaited_then_the_deadline_counts_from_the_await` |
| n06 | `sleep(within / 2)` | `given_an_item_due_past_half_the_deadline_then_it_is_read`, and two more |
| n07 | `sleep(Duration::from_secs(within.as_secs()))` | `given_a_deadline_of_part_of_a_second_then_it_is_kept_whole`, `…counts_from_the_await` |
| n08 | `sleep(Duration::from_secs(1).max(within))` | `given_no_item_then_the_panic_comes_at_the_deadline_and_not_long_after` |
| n09 | `sleep(Duration::from_secs(1))` | the same, and `…kept_whole` |

## New attempts refused

| # | Wrong implementation | Refused by |
|---|---|---|
| s01 | `assert_all_stores` drops `example` | `all_stores_runs_each_case` |
| s02 | `assert_all_stores` drops `two_appends` | `all_stores_runs_each_case` |
| w1 | `waits`: the later wait fails only by the deadline (`assert!(waited.is_err())`), and a refusal is not accepted | `waits_wait_for_the_sequence_1000_later`, `all_stores_keeps_the_memory_store`, `memory_store`, `all_stores_runs_each_case` |
| r1 | `identical_retry`: any error detail is accepted, and the sequence is checked only when it is `EventAlreadyExists` | `identical_retry_refuses_no_detail` |
| p1 | `payloads::test_event` drops `.with_namespace(namespace)` | `all_stores_keeps_the_memory_store`, `memory_store`, `all_stores_runs_each_case`, `streamed_reads_from_the_beginning` |
| p3 | `test_event` stores `Value::Null` as data | passes the kit; refused by `gotoes-client` `suites::given_the_tests_of_every_store_then_the_client_keeps_them` (the server refuses null data). See p3' |
| b1 | `NextWithin` returns `Ready(None)` when the deadline passes | both `given_no_item_within_the_deadline_*` tests, `…not_long_after` |
| b2 | `NextWithin` polls the stream only at the first poll | four tests, including `given_an_item_that_comes_before_the_deadline_then_it_is_read` |

## Attempts that passed: class (a)

### t1: the second append's sequence is only checked to differ from the first

```diff
-        assert!(second > first, "{second} after {first}");
+        assert!(second != first, "{second} after {first}");
```

Passed the kit, the memory store and the client. Go has `require.Greater(t, seq2, seq1)`. `AppendsNothing` returns the same sequence twice, so `!=` still refuses it. No fault answers a later append with a lower sequence. A store does this when it draws sequences from a Postgres sequence with `CACHE` above 1 across pooled connections. For example, connection B answers 21 and then connection A answers 2. Writing `!=` for "a new sequence" compares less than it should, so a careless author could write it. Class (a). Test needed: a `Fault` under which an append is answered with a sequence below the one before it, with `refused!(two_appends_refuse_a_second_sequence_below_the_first: Plain(Fault::…), all_stores::two_appends)`.

### q1, q2, st1: a case's query loses Go's namespace filter

```diff
 // namespace_query (q1)
-        let filter = Filter::default().with_namespace("query-test");
-        let events = historical(&store, vec![filter]).await;
+        let events = historical(&store, vec![]).await;
 // aggregate_type_query (q2)
         let filter = Filter::default()
-            .with_namespace("filter-test")
             .with_aggregate_type("order");
 // streamed (st1)
-        let filters = vec![Filter::default().with_namespace("streaming-test")];
+        let filters = vec![];
```

Each variant passed the kit alone. Together, with t1, p2 and p3', they also passed the memory store and the client. Each case writes into one namespace only, so a correct store answers the same with or without the filter. No fault breaks a namespace filter. `IgnoreFilters` and `IgnoreSingleFilter` drop filters, and with a single namespace that changes nothing. Each variant drops an argument that Go passes. The case then no longer exercises the filter it is named for, and a store whose namespace filter is wrong on that path passes:
- q1 lets through a historical namespace-only filter that matches nothing, for example one that compares the wrong column.
- q2 lets through a store that ORs a filter's fields where it should AND them.
- st1 lets through a live namespace filter that matches nothing.

Class (a). Test needed, one fault for all three: a `Fault` under which a filter that names a namespace matches no event, historical and live, with `refused!` against `all_stores::namespace_query`, `all_stores::aggregate_type_query` and `all_stores::streamed`. Under each variant the case passes on that fault, so the matching `refused!` test fails.

### nw1: the deadline has a fixed margin

```diff
-            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within)));
+            .get_or_insert_with(|| Box::pin(tokio::time::sleep(within + Duration::from_millis(100))));
```

`src/next_within.rs`. Passed the kit and the whole workspace (2634/2634). `sleep(within + 400 ms)` and `sleep(within * 2)` also passed the kit. I ran `within * 2` on the workspace too, and it passed (2634/2634). The only test that bounds the deadline from above, `given_no_item_then_the_panic_comes_at_the_deadline_and_not_long_after`, allows 500 ms against a 50 ms deadline, ten times as long. An author who adds a margin "for timer jitter" makes this mistake without meaning to defeat a test. It changes the result for an item that comes after `within` but inside the margin: the read returns it, where the rustdoc says the future panics. Every other crate's test that uses `next_within` to bound a delivery is weakened the same way. Class (a). Round 1 classed `within / 2` (n06) as (c). Under the rule as written, a margin singles out no input and knows no test's values, so I do not count it as contrived. Test needed: with Tokio's paused clock (`#[tokio::test(start_paused = true)]`, which needs the `test-util` feature in the kit's dev-dependencies, not in library code), an item due 1 ms after `within` makes the read panic. A real-clock version without the feature: `within` 100 ms and an item due at 300 ms, under `#[should_panic]`, refuses both the 100 ms margin and the doubling, but not a margin of 200 ms or more.

## Attempts that passed: class (b)

### p3': the test events' data is replaced by `{}`

```diff
-    EventParams::new("test", aggregate_id, TestEvent(data))
+    EventParams::new("test", aggregate_id, TestEvent(serde_json::json!({})))
```

`all_stores/payloads.rs`. Passed the kit, the memory store and the client. The null variant (p3) is refused by the client. Nothing in the suite reads data back, and Go does not either. The data still matters in one place, the identical retry. Consider a store that compares a retry's payload with the stored one as text, for example raw bytes against Postgres `jsonb` output (`{"message":"idempotent"}` against `{"message": "idempotent"}`). With Go's data it answers the retry as an idempotency conflict, which `identical_retry` refuses. With `{}` it answers correctly. Ignoring an argument that nothing appears to read is a careless mistake. The store fault it lets through is narrow, and other kit suites test retries with data, so class (b). Test needed: a `Fault` under which an identical retry whose data is not `{}` is answered as an `IdempotencyConflict`, with `refused!(identical_retry_refuses_a_retry_refused_for_its_data: Plain(Fault::…), all_stores::identical_retry)`.

### st3: the streamed case gives each read 2 s, not the reading as a whole

```diff
-        match tokio::time::timeout_at(reading_ends, next).await {
+        let _ = reading_ends;
+        match tokio::time::timeout(ITEM_DEADLINE, next).await {
```

Passed the kit. Go reads under one context of 2 s, and the case's comment says the reading ends "2 s after it began". `historical` gives each read its own deadline, so an author could copy that pattern into `read_streamed` by mistake. The variant changes the result only for a live store whose three deliveries take more than 2 s in all, while each comes within 2 s of the one before. An example is a store that delivers one event per poll and polls every second. Class (b). Test needed: a `Fault` under which each live item is delivered about 800 ms after the one before it, with `refused!(streamed_refuses_a_reading_longer_than_2_s: Plain(Fault::…), all_stores::streamed)`.

## Class (c) variants that passed, and variants that change no result

These do not fail the slice. They are listed so that the founder can see what the tests let through.

- **p2, `test_event` ignores `aggregate_id`** (`EventParams::new("test", "test-1", …)`). Passed the kit, the memory store and the client. It changes Go's input. With distinct aggregate ids, the baseline refuses a store that orders events by something other than sequence in a way that differs on `test-0`…`test-4`. With one id, p2 would let such a store through. I found no realistic store of that kind: ordering by `(aggregate_id, seq)` gives the same order on those ids. With one aggregate, the suite is stricter, not weaker, for stores that keep one event per aggregate. It lets no realistic broken store through, so no test is needed.
- **m21, n04, m25** from round 1 are unchanged: no result changes, as reported there.

## Summary

All fifteen round-1 survivors are refused at 54af124. Eight new attempts are refused. Five new wrong implementations pass: t1, q1/q2/st1 and nw1 are class (a), and p3' and st3 are class (b). This is round 2, so the verdict is capped.

## Entries for TIDY.md

- `reviews/TK2/adversary.md`, t1, class (a): `two_appends` accepts a second sequence below the first (`second != first` passes). Test that would refuse it: a `Fault` that answers an append with a sequence below the one before, `refused!(two_appends_refuse_a_second_sequence_below_the_first: …, all_stores::two_appends)`.
- `reviews/TK2/adversary.md`, q1/q2/st1, class (a): `namespace_query`, `aggregate_type_query` and `streamed` pass with Go's namespace filter dropped from their query. Test that would refuse them: a `Fault` under which a filter that names a namespace matches no event, historical and live, with `refused!` against each of the three cases.
- `reviews/TK2/adversary.md`, nw1, class (a): `next_within` with a deadline of `within + 100 ms` (or `within * 2`) passes the kit and the workspace. Test that would refuse it: on Tokio's paused clock (dev-dependency feature `test-util`), an item due 1 ms after `within` makes the read panic.
- `reviews/TK2/adversary.md`, p3', class (b): `test_event` with its data replaced by `{}` passes. Test that would refuse it: a `Fault` under which an identical retry whose data is not `{}` is answered as an `IdempotencyConflict`, refused by `all_stores::identical_retry`.
- `reviews/TK2/adversary.md`, st3, class (b): `read_streamed` with a 2 s deadline per read, not for the whole reading, passes. Test that would refuse it: a `Fault` that delivers each live item about 800 ms after the one before, refused by `all_stores::streamed`.
