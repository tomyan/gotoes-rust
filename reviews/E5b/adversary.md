Commit: 80f82137fb5923fe754b25d94b865b32620140cf
Verdict: fail

Test-adversary review of slice E5b, round 1. The slice is `git diff origin/main...80f8213`, crate `crates/gotoes-postgres`. Each attempt was made in a scratch worktree at 80f8213 and run with `timeout 600 cargo nextest run -p gotoes-postgres --no-fail-fast` (CARGO_BUILD_JOBS=4). Baseline: 745 tests, all pass.

Two wrong implementations passed. Both are class (a). Thirteen were caught.

## Wrong implementations the tests accept

### 1. `with_warning_handler` drops the handler (class a)

File: `crates/gotoes-postgres/src/postgres_store.rs`.

```diff
     pub fn with_warning_handler(self, handler: impl Fn(Warning) + Send + Sync + 'static) -> Self {
-        Self::wrapping(self.core.with_warning_handler(handler))
+        drop(handler); self
     }
```

Result: 745 passed.

Why the tests accept it: three tests give a handler and read the warnings it receives (`database_tests/live_tests.rs:96`, `read_tests.rs:129` and `append_tests/store_append_tests/notify_tests.rs:112`). All three give it to the crate-private core (`Store::from_source(..).with_warning_handler`), not to `PostgresStore`. The only public call is in `tests/append_api.rs:59`. That test builds the store and never triggers a warning.

Effect: an application that sets a handler on the public store gets no `NotifyFailed`, `FillRefused`, `CheckpointRefused` or `ListenFailed`. They are dropped silently.

Class (a): returning `self` from a builder step is an easy stub or slip. It changes what every application with a handler observes.

Test needed: in `src/database_tests/public_store_tests.rs`, build a store through `PostgresStore::new(..).with_warning_handler(..)` whose handler pushes into a shared `Vec`. Trigger one warning. For example:
- start the store with a config whose `LISTEN` connection cannot be made, giving `Warning::ListenFailed`; or
- use a read-only or failing NOTIFY set-up, as `notify_tests.rs` does on the core.

Then assert that the handler received that warning.

### 2. `append_event_from_snapshot` drops its filters (class a)

File: `crates/gotoes-postgres/src/postgres_store.rs`.

```diff
         let wrapped = move |events| build(QueryStream::wrapping(events));
-        self.core.append_event_from_snapshot(filters, wrapped).await
+        self.core.append_event_from_snapshot({ drop(filters); Vec::new() }, wrapped).await
```

Result: 745 passed.

Why the tests accept it: two things leave the public path unchecked.
- The tests that read the stream `build` receives against a scope (`read_tests/snapshot_tests.rs:164,213`) run on the core `Store`.
- Every snapshot append through `PostgresStore` comes from the testkit (`gotoes_testkit::assert_snapshot_append` and the reserved-key contract in `contract/appends.rs`). Those appends either pass `Vec::new()` or pass a scope but ignore the stream (`|_|`).

So no test reads, through the public store, the stream that is wrapped and given to `build`. The same gap would accept other wrong streams given to `build`. The filters are the argument a pass-through can most easily lose.

Effect: every scoped snapshot built through the public store is built from every event in the table, so the event it appends is wrong.

Class (a): it ignores an argument of a pass-through, needs no knowledge of the tests' values, and changes the result for every scoped call an application makes.

Test needed: in `public_store_tests.rs`, through a `PostgresStore`:
1. Append events for two aggregates.
2. Call `append_event_from_snapshot` with a filter on one aggregate.
3. In `build`, read the wrapped `QueryStream` to its end and record the ids.
4. Assert that only that aggregate's events were given.

This is the public-store counterpart of `snapshot_tests.rs:164`.

## Variants of class (c)

None tried passed.

## Attempts the tests refused

Each diff replaces the one call shown, in `src/postgres_store.rs` unless another file is named.

| # | Change | Caught by |
|---|--------|-----------|
| 3 | `with_default_owner`: `drop(owner); self` | `append_api::given_the_builder_steps_when_a_store_is_made_then_its_appends_take_params_and_batches` (Debug lacks `parcel_co`) |
| 4 | `with_buffer_bytes`: `drop(bytes); self` | `kit_tests::given_the_behind_consumer_contract_then_the_store_keeps_it` |
| 5 | `query_events`: `options` replaced by `QueryOptions::default()` | 8 tests, among them `read_api::given_a_store_not_started_when_a_live_query_is_made_then_its_stream_refuses_each_poll` and kit start-position, ordering and lifecycle |
| 6 | `query_events`: `filters` replaced by `Vec::new()` | kit start-position, latest-schema-type and stream-ordering contracts |
| 7 | `add_event_batch`: `drop(batch); Ok(Vec::new())` | kit behind-consumer, reserved-key and seq-ref-encoding contracts |
| 8 | `buffer_stats`: `None` | `close_tests::given_a_first_poll_waiting_for_a_connection_when_closed_then_it_ends_at_once` and kit ordering, start-position and behind-consumer |
| 9 | `close`: body removed | `live_api::given_a_store_that_is_closed_before_it_starts_then_start_is_refused`, kit lifecycle, `close_tests::given_a_first_poll_waiting_...` |
| 10 | `src/postgres_store/stream.rs` `is_terminated`: `false` | `public_store_tests::given_a_historical_read_of_an_empty_table_through_the_public_store_then_its_stream_ends_terminated` |
| 11 | `event_by_seq`: `seq` replaced by `Seq::try_from(1)` | kit seq-ref-encoding and start-position contracts |
| 12 | `src/store/construct.rs` `build`: `.wait_timeout(None)` (ignores `connection_wait`) | `settings_tests::given_a_builder_of_one_connection_and_a_short_wait_then_a_second_append_fails_while_the_first_holds_it` |
| 13 | `src/store/construct.rs` `build`: `max_size` not applied (ignores `max_connections`) | the same `settings_tests` test |
| 14 | `src/store/construct.rs` `build`: `tokio_postgres::NoTls` given to `Store::from_source` in place of `self.tls` (the LISTEN connection ignores the TLS choice) | `settings_tests::given_a_tls_choice_then_the_pool_and_the_listen_connection_use_it` |
| 15 | `wait_for_sequence` returning `Ok(())` without waiting (by inspection: the public test asserts the timeout error text) | `public_store_tests::given_a_sequence_never_appended_when_waited_for_through_the_public_store_then_it_fails` |

Not tried:
- `with_clock` can only be wrong by a type-changing edit, since the method must return `PostgresStore<D>`. The kit runs on `ManualClock` through it, and `public_store_tests` uses `LeapingClock` through it.
- `start`, `add_event` and `poll_next` have no plausible wrong pass-through that is not a constant, and the kit and live tests drive all three through the public store.

The scratch worktree was removed; the main tree is unchanged apart from this file.
