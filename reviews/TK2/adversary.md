Commit: f068323d69ac1347a3752cfd86d7aa7471e60099
Verdict: fail

Test adversary review, round 1, of slice TK2 (`assert_all_stores`, `next_within` / `NextWithin`). Base b761659, Go reference d9c89c7.

Method: a worktree of f068323 under the session scratch directory, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. Each wrong implementation was applied alone and run with `timeout 300 cargo nextest run -p gotoes-testkit --no-fail-fast`. Every `next_within` variant that passed the kit was then run on the whole workspace (`cargo nextest run --workspace`, 2575 tests), because other crates call `next_within`. The suite variants that passed were also run on the whole workspace, as a combined set (m01, m02, m20, m27) and alone (m24). They could only be refused there by the memory store, the client and Postgres, which keep the contracts. All passed. Baseline: 186/186 kit tests and 2575/2575 workspace tests pass at f068323. Each edit was reverted, and the worktree was removed at the end.

## Attempts refused

| # | Wrong implementation (in `src/contract/all_stores.rs` unless stated) | Refused by |
|---|---|---|
| m03 | drop `assert_eq!(error.existing_seq(), Some(first))` | `identical_retry_refuses_no_existing_sequence`, `all_stores_runs_each_case` |
| m04 | `second > first` becomes `second >= first` | `two_appends_refuse_appends_that_store_nothing` |
| m05 | drop the `second > first` assertion | the same |
| m06 | compare `ids.len()` only | `namespace_query_refuses_another_order` |
| m07 | sort `ids` before the comparison | the same |
| m08 | compare only the first four ids | `namespace_query_reads_the_fifth` |
| m13 | drop the check that the wait for the appended sequence returns | `waits_refuse_appends_that_store_nothing` |
| m14 / m15 | the later sequence is `seq + 1` / `seq + 999` | `waits_wait_for_the_sequence_1000_later` |
| m16 | drop the check that the later wait fails | `waits_refuse_a_wait_that_returns_for_any_sequence` |
| m17 | the first wait accepts `Ok(Err(_))` (`returned.is_ok()`) | `waits_refuse_appends_that_store_nothing` |
| m18 | streamed: compare `read.len()` only | `streamed_refuses_a_duplicate` |
| m19 | streamed: Go's `NotEmpty` (`!read.is_empty()`) | `streamed_refuses_a_duplicate` |
| m22 | streamed: read two items, not three | `all_stores_keeps_the_memory_store`, `memory_store` |
| m26 | `payloads.rs`: `test_event` drops `.with_id(id)` | four tests, including `all_stores_keeps_the_memory_store` |
| n02 | `next_within.rs`: a new `Sleep` on every poll (`deadline.insert(...)`) | both `given_no_item_within_the_deadline_*` tests |
| n03 | `next_within.rs`: `deadline.is_elapsed()` in place of polling it (no waker) | both `given_no_item_within_the_deadline_*` tests |
| n05 | `next_within.rs`: drop `#[track_caller]` | `..._the_panic_names_the_line_that_read`, `..._debug_names_its_deadline_and_caller` |
| n07 | `next_within.rs`: `sleep(Duration::from_secs(within.as_secs()))` | passes the kit; refused by the workspace: `gotoes-postgres database_tests::read_tests::contract_tests::given_events_below_a_held_sequence_then_the_read_gives_them_before_it_waits` |
| n09 | `next_within.rs`: ignores `within`, `sleep(Duration::from_secs(1))` | passes the kit; refused by the workspace: `gotoes-client` `live_errors::given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again` and `live_failures::given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again` |

n07 and n09 were refused only by other crates' tests, which happen to use deadlines below 1 s or depend on them. No kit test checks how long the deadline is. See n06 and n08 below.

## Attempts that passed: class (a)

### m01: the identical retry's success form accepts any sequence

```diff
-            Ok(again) => assert_eq!(again, first, "the retry's sequence"),
+            Ok(_again) => {}
```

Passed the kit and the workspace. No store in the workspace takes Go's success form for the retry: the memory store and the client both return `EventAlreadyExists`. So the `Ok` branch of `identical_retry` never runs in any test. A store that takes the success form and stores the retry again, returning a new sequence, would pass. That is the mistake Go's `TestIdempotency` exists to catch. Class (a). Needed test: a `Fault` under which an identical retry is stored again and returns `Ok(new seq)`, with `refused!(identical_retry_refuses_a_retry_stored_again: …, all_stores::identical_retry)`.

### m24: the identical retry's success form is refused

```diff
-            Ok(again) => assert_eq!(again, first, "the retry's sequence"),
+            Ok(again) => panic!("{again}"),
```

Passed the kit and the whole workspace (2575/2575). The cause is the one under m01. A suite that refuses Go's accepted success form would fail every store crate that answers a retry with success, as Go's HTTP boundary does (eventstore_test.go, TestIdempotency's `else` branch). A careless port that writes `expect_err` and keeps only Go's first branch makes this mistake. Class (a). Needed test: a `Fault` under which an identical retry returns `Ok(first)`, with `kept!(identical_retry_keeps_a_retry_reported_as_success: …, all_stores::identical_retry)`.

### m02: the duplicate's detail sequence is not checked

```diff
-                assert_eq!(exists.seq, Some(first), "{error}");
```

Passed. This line is Go's own check (`require.Equal(t, seq1, eventErr.Sequence)`). `existing_seq()` is a separate method that each store implements, so a store can return an `EventAlreadyExists` detail with no sequence, or the wrong one, and still get `existing_seq()` right. `NoExistingSeq` breaks only `existing_seq()`. `DetailNamesASequence` names sequence 1, which here is `first`. Class (a). Needed test: a `Fault` under which a duplicate's detail carries no sequence, or another one, while `existing_seq()` stays right, with `refused!(identical_retry_refuses_a_detail_without_the_sequence: …, all_stores::identical_retry)`.

### m09: the namespace of the events read is not checked

```diff
-        for event in &events {
-            assert_eq!(event.metadata.namespace, "query-test");
-        }
```

Passed. This is Go's check (`require.Equal(t, "query-test", evt.Metadata.Namespace)`). It is lost without effect on any test, because no fault changes the namespace an event is read back with. A store that filters by namespace correctly but maps the column wrongly on read (for example, it always reports the default namespace) would pass. Class (a). Needed test: a `Fault` that replaces the namespace read, with `refused!(namespace_query_refuses_another_namespace_read: …, all_stores::namespace_query)`.

### m10: the aggregate-type query accepts more than three events

```diff
-        assert_eq!(orders.len(), 3, "{orders:?}");
+        assert!(orders.len() >= 3, "{orders:?}");
```

Passed. A store that delivers an order event twice would pass. Class (a), since it compares less than it should. Needed test: `refused!(aggregate_type_query_refuses_a_duplicate: Plain(Fault::DuplicateFirst), all_stores::aggregate_type_query)`. I checked that this test passes at f068323 and refuses m10.

### m12: the aggregate-type query accepts fewer than three events

```diff
-        assert_eq!(orders.len(), 3, "{orders:?}");
+        assert!(orders.len() <= 3, "{orders:?}");
```

Passed. A store that drops events from a filtered read (for example, the last page) would pass. `namespace_query` has `StopAfter(4)`; `aggregate_type_query` has no such test. Class (a). Needed test: `refused!(aggregate_type_query_reads_the_third: Plain(Fault::StopAfter(2)), all_stores::aggregate_type_query)`. I checked that this test passes at f068323 and refuses m12.

### m11: the aggregate type of the events read is not checked

```diff
-        for event in &orders {
-            assert_eq!(event.metadata.aggregate_type, "order");
-        }
```

Passed. `IgnoreFilters`, the only fault used against this case, is refused by the count alone. A store that filters correctly but reports the wrong aggregate type on read would pass. Class (a). Needed test: a `Fault` that replaces the aggregate type read, refused by `all_stores::aggregate_type_query`.

### m20: the streamed sequences are compared without their order

```diff
-        assert_eq!(read, appended, "the sequences delivered");
+        let mut read = read; read.sort_unstable(); assert_eq!(read, appended, "the sequences delivered");
```

Passed. The row says "all three, in order". A store that delivers live events out of order would pass. An author who sorts to make a concurrent test less flaky makes this mistake. Class (a). Needed test: `refused!(streamed_refuses_another_order: Plain(Fault::SwapFirstTwo), all_stores::streamed)`. I checked that this test passes at f068323 and refuses m20.

### m27: a historical read that ends with an error counts as ended

```diff
-            Err(error) => panic!("the query failed: {error}"),
+            Err(_) => break,
```

Passed the kit and the workspace. A store whose historical stream yields every event and then an error, where it should end, passes `namespace_query` and `aggregate_type_query`. That is a realistic fault, for example an error when a cursor closes, and Go's `require.NoError` on each `Next` refuses it. Class (a). Needed test: a `Fault` whose historical stream yields an error after its last event, refused by `all_stores::namespace_query`.

### m23: the streamed case reads live from now, not from the beginning

```diff
-            .with_start(Start::Beginning)
+            .with_start(Start::Now)
```

Passed. Go reads from `SinceSequence: 0`, the beginning. The writer appends only after the open, so for a correct store the two starts deliver the same events. A store that mishandles a live read from the beginning when nothing precedes the open would pass the variant, for example by ending once the empty history is read or by refusing it. `LiveAsHistorical` is refused under either start. `LiveFromNow` applies only once an event is stored before the open. Misreading Go's `SinceSequence: &0` is a plausible porting mistake. Class (a). Needed test: a `Fault` under which a live query from the beginning on a namespace with nothing stored ends, or delivers nothing, after its history, refused by `all_stores::streamed`.

## Attempts that passed: class (b)

### n01: the deadline is counted from construction, not from the first poll

```diff
-        deadline: None,
+        deadline: Some(Box::pin(tokio::time::sleep(within))),
```

`src/next_within.rs`. Passed the kit and the workspace (2575/2575). The rustdoc promises that "`within` is counted from the first poll of the future". Every test, and every caller in the workspace, awaits the future as soon as it is made, so nothing tests that promise. It is a natural mistake to make: create the timer in the constructor. It changes results only for a caller that holds the future unpolled for a large part of `within`, or that builds it outside a runtime (the variant then panics on construction). Class (b). Needed test, checked: it passes at f068323 and refuses n01.

```rust
let mut stream = Box::pin(later(Duration::from_millis(300)));
let reading = next_within(&mut stream, Duration::from_millis(200));
tokio::time::sleep(Duration::from_millis(150)).await;
assert_eq!(reading.await, Some(7));
```

## Class (c) variants that passed, and variants that change no result

These do not fail the slice. They are listed so that the founder can see what the tests let through.

- **n06, `sleep(within / 2)`** (class c, contrived). Passed the kit and the workspace. No kit test checks the deadline's length from below. The tests accept any deadline between about 20 ms (the item at 20 ms read within 1 s) and 5 s (no item for 5 s, deadline 50 ms). Test that would refuse it, checked against n06: an item at 150 ms is read with `within` 200 ms. The same gap let n09 (ignore `within`) and n07 (truncate to whole seconds) through the kit. Only other crates refused them.
- **n08, `sleep(Duration::from_secs(1).max(within))`** (class c, contrived: a lower bound on every deadline). Passed the kit and the workspace. The should-panic test still panics, at 1 s. Test that would refuse it: with no item and `within` 50 ms, the panic comes within a bound well under 1 s, for example by measuring elapsed time around the read, or with `start_paused` (that needs tokio's `test-util` feature, which the kit's dev-dependencies do not enable).
- **n04, deadline polled before the stream, item read only if the deadline has not passed.** Passed the kit and the workspace. The two implementations differ only when the deadline has fired and the stream also has an item at the same poll. The documented contract settles neither way ("panics when neither an item nor the end has come within `within`"). `Duration::ZERO` with a ready item does not tell them apart: tokio's zero `Sleep` is not ready at its first poll. I do not count it as wrong.
- **m21, the stream error is not reported** (`let _ = failed;`). Passed. Every store refused before is still refused: an error ends the reading with fewer than three sequences, so `assert_eq!(read, appended)` fails. Only the panic text changes, and it no longer names the stream's error, which the row says comes before the comparison. A test that would refuse it: a `Fault` whose live stream yields an error, with the failure text checked for "the stream failed after", as `streamed_reports_a_refused_append_with_its_cause` does for the writer.
- **m25, `TestExample_NewStyle` without `.with_namespace("test")`**. Passed. It changes Go's input, but only a store that refuses namespace `test` alone would get through, which no realistic store does. Class (b) at most, and it lets no realistic broken store through. No test needed.

## Summary

Round 1. The `assert_all_stores` cases are too weak in ten places that matter (m01, m02, m09, m10, m11, m12, m20, m23, m24, m27), and `next_within` has one untested promise (n01). These are classes (a) and (b), so the verdict is fail. Four of the needed tests use faults that already exist (m10 `DuplicateFirst`, m12 `StopAfter(2)`, m20 `SwapFirstTwo`) or need only a new `next_within` test (n01). The others need new faults in `faulty_tests.rs` / `faulty_store_tests.rs` / `faulty_stream_tests.rs`: a retry reported as success with the first sequence (m24) and with a new one (m01), a duplicate detail without the right sequence (m02), the namespace read replaced (m09), the aggregate type read replaced (m11), a historical stream that ends with an error (m27), and a live read from the beginning that fails on an empty history (m23).
