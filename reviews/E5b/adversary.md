Commit: 03722dd8c125ab9994a2177217ffbfe9a9709a7e
Verdict: pass

## Confirmation at 03722dd

`git diff 43f5c5f 03722dd -- crates/gotoes-postgres` is empty. The rest of the change since 43f5c5f is:
- the merge of main (slice T13): `crates/gotoes/src/idempotency.rs`, where `equal_json` is rewritten with the same result, and test code in `crates/gotoes-testkit/src/contract/fault_tests.rs`;
- the removal of the gate's feature stages from `scripts/check` (decision 70);
- wording in `FACTORY.md`, `PLAN.md`, `MAPPING.md` and `TIDY.md`.

None of these touches the wrappers or their tests.

To confirm, I re-ran both round-1 survivors against the full suite (747 tests) in a scratch worktree at 03722dd:
- `with_warning_handler` as `drop(handler); self` is refused by `given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill`.
- `filters` replaced by `Vec::new()` in `append_event_from_snapshot` is refused by `given_filters_on_the_public_store_then_the_snapshot_holds_only_the_events_they_match`.

The findings below stand unchanged.

## Confirmation at 43f5c5f

The only change in code since dc82ca8 (`git diff dc82ca8 43f5c5f -- crates/`) is in `src/database_tests/public_store_tests.rs`. The refused-fill test now watches the read's wait for 300 ms (`QUIET`) in place of 2 s, and no assertion changed. I re-ran the two round-1 survivors in a scratch worktree at 43f5c5f, with the full suite (747 tests) each time:

- `with_warning_handler` as `drop(handler); self` is still refused by `given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill`, which fails in 0.5 s.
- `filters` replaced by `Vec::new()` in `append_event_from_snapshot` is still refused by `given_filters_on_the_public_store_then_the_snapshot_holds_only_the_events_they_match`.

The unchanged code passes the refused-fill test five runs in five within the 300 ms window. The findings below, made at dc82ca8, stand unchanged.

Test-adversary review of slice E5b, round 2 (the last under the two-round cap). The round-1 report, at 80f8213, is committed at 7cee797. This round:
- re-tries the two round-1 survivors at dc82ca8;
- tries new variants of the snapshot pass-through;
- tries new variants of the public `Debug` of `PostgresStore` and `QueryStream`, which dc82ca8 rewrote.

Each attempt was made in a scratch worktree at dc82ca8 and run with `timeout 600 cargo nextest run -p gotoes-postgres --no-fail-fast` (CARGO_BUILD_JOBS=4). Baseline: 747 tests, all pass.

No wrong implementation of class (a) or (b) passed. One class (c) variant passed; it is listed below.

## Round-1 survivors, re-tried

| # | Change (`src/postgres_store.rs`) | Caught by |
|---|--------|-----------|
| 1 | `with_warning_handler`: `Self::wrapping(self.core.with_warning_handler(handler))` replaced by `drop(handler); self` | `public_store_tests::given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill` |
| 2 | `append_event_from_snapshot`: `filters` replaced by `{ drop(filters); Vec::new() }` | `public_store_tests::given_filters_on_the_public_store_then_the_snapshot_holds_only_the_events_they_match` |

## New attempts the tests refused

| # | Change | Caught by |
|---|--------|-----------|
| 3 | `src/postgres_store.rs`: the written `Debug` for `PostgresStore` removed and `#[derive(Debug)]` put back, which prints `PostgresStore { core: PostgresStore { parts: .. } }` | `public_store_tests::given_a_historical_read_of_an_empty_table_through_the_public_store_then_its_stream_ends_terminated` (`starts_with("PostgresStore { parts: StoreParts {")`) |
| 4 | `src/postgres_store/stream.rs`: `self.core.fmt(formatter)` replaced by `formatter.debug_struct("QueryStream").field("core", &self.core).finish()` | the same test (`assert_eq!` on `QueryStream { state: "reading" }`) |

The core's `Debug` text (`QueryStream { state: .. }` for refused, reading and ended) is pinned by `query_stream/tests.rs`. The public `Debug` passes it through, as attempt 4 shows.

## Variants of class (c) that passed

### 5. `append_event_from_snapshot` keeps only the first filter (class c)

```diff
         let wrapped = move |events| build(QueryStream::wrapping(events));
-        self.core.append_event_from_snapshot(filters, wrapped).await
+        self.core.append_event_from_snapshot(filters.into_iter().take(1).collect(), wrapped).await
```

Result: 747 passed.

The one public-store snapshot test that reads the stream has a single filter. The core's snapshot tests, which use scopes, run on `Store`, not through the wrapper.

Class (c): a pass-through has no path by which an author would truncate the list by accident. Writing `take(1)` is an edit that singles out the tested size.

Test that would refuse it: in the same public-store snapshot test, use two filters (for example aggregate ids `delivery-1` and `delivery-2`) with an event out of scope, and assert that the stream holds the events of both filters.

Not tried again: the 13 attempts refused in round 1. The wrapper code they mutate is unchanged at dc82ca8, apart from the `Debug` covered above.

The scratch worktrees were removed. The main tree is unchanged apart from this file.
