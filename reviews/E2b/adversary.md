Commit: ffa127dc83f9dc59b08ce1494b0ce1e26446ef19
Verdict: fail

# Slice E2b: test adversary, round 1

Base 795ec5c. Each attempt was applied in a scratch worktree at
ffa127d. Then `cargo nextest run --workspace --no-fail-fast` ran under
`timeout 600` with CARGO_BUILD_JOBS=4 and PostgreSQL 16 from
/usr/lib/postgresql/16/bin. The unchanged commit passes all 1087 tests.

## Survivors

Three wrong implementations passed. None of them changes the rows stored
or the values returned. They change which statements a connection holds
and runs, and how many round trips an append costs. Those are the things
slice E2b adds: its statement cache, founder decision 2's LRU, and a
catalogue the store keeps across appends. The slice's own tests treat
them as results (they assert `pg_prepared_statements`). So I class each
one (a): a careless author could make it without meaning to, it shows up
on the batches applications send, and it undoes the behaviour the slice
exists for. The founder may read FACTORY.md's "changes results" more
narrowly. That reading would leave the whole statement cache unguarded
(see S1), so I have not taken it.

### S1 (a): the statement is prepared through the cache but run unprepared

```diff
@@ -87,17 +87,17 @@ impl<S: ConnectionSource> SendStatement for Cached<'_, S> {
         values: &[Option<String>],
     ) -> Result<Vec<Row>, StatementFailure> {
         let types = vec![Type::TEXT; values.len()];
-        let statement = self
+        let _statement = self
             .cache
             .statement(self.source, self.connection, sql, &types)
             .await
             .map_err(StatementFailure::Prepare)?;
-        let bound: Vec<&(dyn ToSql + Sync)> = values
+        let bound: Vec<(&(dyn ToSql + Sync), Type)> = values
             .iter()
-            .map(|value| value as &(dyn ToSql + Sync))
+            .map(|value| (value as &(dyn ToSql + Sync), Type::TEXT))
             .collect();
         client
-            .query(&statement, &bound)
+            .query_typed(sql, &bound)
             .await
             .map_err(StatementFailure::Run)
     }
```

No test caught it. This is the old E2a send left in place after the cache
call was added. Every append still parses and plans its statement as the
unnamed statement. The prepared statement sits on the connection and is
never run, so Go's measured 0.7 ms of planning is paid on every append.
Every test passes because the tests only check that the statement *is
prepared* (`pg_prepared_statements` rows and their parameter counts),
never that it *is run*.

Test needed: append the same batch shape twice through a
`PostgresStore`. Then on the same connection read
`generic_plans + custom_plans` from `pg_prepared_statements` (PostgreSQL
14 and later) for the append statement's row, and assert it is 2, or at
least greater than 0. With S1 it is 0.

### S2 (a): reusing a shape that is not the oldest corrupts the LRU order

```diff
@@ -80,7 +80,7 @@ impl AppendStatementCache {
             .iter()
             .position(|shape| shape.text == text && shape.types == types)
         {
-            Some(index) => shapes.remove(index),
+            Some(index) => shapes.swap_remove_front(index),
             None => None,
         };
         shapes.push_back(used.unwrap_or_else(|| Shape {
```

No test caught it. `swap_remove_front` is a plausible "cheaper" choice
than `remove`. It moves the oldest shape into the place of the one reused,
so the oldest shape now looks younger than shapes used after it. Once the
cache is full, a shape used more recently is evicted ahead of an older one,
and the store prepares it again. That breaks founder decision 2, which says
the cache keeps the 32 shapes used last. The tests only ever reuse the
shape at index 0, where `swap_remove_front(0)` is the same as `remove(0)`,
or reuse a shape in a cache of one. (`swap_remove_back` was caught: see
attempt 9.)

Test needed, in `statement_cache/tests.rs`: fill the cache with `shape-0`
to `shape-31`, then reuse `shape-5` (any index from 2 upwards). Then
record two new shapes and assert they evict `shape-0` and then `shape-1`.
With S2 the second eviction is `shape-2`, and `shape-0` survives in the
middle of the queue. Checking the whole order with `texts(&cache)` after
the reuse would also refuse it.

### S3 (a): the store does not keep the catalogue across appends

```diff
@@ -125,9 +125,10 @@ impl<S: ConnectionSource> PostgresStore<S> {
                 .map_err(|error| AppendError::Connection {
                     source: Box::new(error),
                 })?;
+        let catalogue = AppendCatalogue::default();
         let appender = Appender {
             client: S::client(&connection),
-            catalogue: &parts.catalogue,
+            catalogue: &catalogue,
             table_name: &parts.table_name,
             statements: Cached {
                 source: &parts.source,
```

No test caught it. If the `Appender` is built fresh on each call, a
fresh catalogue is easy to build with it. Every append then reads the
identity sequence's name again, and every classification reads the
primary key again. That adds a catalogue round trip per append, and
store.rs's documentation ("kept across appends", Go's `primaryKeyCache`)
is no longer true. The catalogue's own tests drive an `Appender` that
holds a catalogue; no test drives two appends through one
`PostgresStore`.

Test needed, in `database_tests/append_tests/store_tests.rs`: append
through a store, then assert that the store's catalogue holds the
sequence name. For example, read `store.parts.catalogue`, which is
crate-private and visible to the crate's tests.

## Caught

| # | Wrong implementation | Caught by |
|---|---|---|
| 2 | `statement` records the shape (and evicts) before preparing, so a failed prepare is recorded | `statement_cache_tests::given_preparing_fails_when_asked_then_the_error_is_returned_and_nothing_is_cached`, `..._given_the_cache_fills_while_a_shape_is_prepared_...` |
| 3 | `prepare` ignores `BatchContext`'s time and reads `OffsetDateTime::now_utc()` | `prepare::tests::given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given` and 3 others |
| 4 | the cache keys a shape by its text only, not its types | `statement_cache::tests::given_one_text_with_other_types_then_it_is_another_shape` |
| 5 | `Cached` prepares with no declared types (the server infers them) | `given_a_shape_seen_before_when_appended_again_then_it_is_not_prepared_again`, `given_more_batch_shapes_...`, `store_tests::given_a_pool_of_one_connection_...` |
| 7 | `PostgresStore::append_batch` sends through `Unprepared`, not `Cached` | `given_a_shape_seen_before_...`, `given_preparing_fails_when_appended_...`, `given_more_batch_shapes_...` |
| 9 | reusing a shape uses `swap_remove_back` | `statement_cache::tests::given_the_bound_reached_when_the_oldest_shape_is_used_again_then_the_next_oldest_is_evicted` |
| 21 | `parameter_values` sends an absent origin agent as NULL rather than `""` | `parameter_tests::given_a_batch_then_each_value_is_the_one_its_parameter_describes` and about 20 database tests |

I did not run attempts on these, because the tests already fix them: an
empty batch taking a connection
(`store_tests::given_a_source_that_gives_no_connection_...`), the eviction
bound off by one (`full_cache` asserts `None` for each of the first 32),
evicting the newest rather than the oldest, never calling
`remove_cached`, `DriverStep::PrepareStatement` reported as the run step
(`given_preparing_fails_when_appended_then_the_error_is_gos_...` checks
the text), `AppendError::Connection`'s text and source
(`text_tests::given_no_connection_...`), `ReaderStep` written without
padding (`given_a_width_then_the_step_s_name_is_padded`), a marker or
column value taken from the wrong event or index (the parameter test's two
events differ in every column, and the second has two different markers),
and `BatchContext` ignoring its default owner (`context_tests`).

## Class (c) variants that passed

None was run. One comes close: comparing a shape's types by length only
(`shape.types.len() == types.len()`). The test with `[TEXT]` and
`[TEXT, TEXT]` would let it through. But `Cached` always declares every
parameter `text`, and the text fixes how many parameters there are, so no
input the crate can send tells the two apart. A test would refuse it with
one text under `[TEXT]` and then under `[INT8]`.

## Tests needed (round 1)

1. S1: a store append run twice with one shape uses the prepared statement
   (`pg_prepared_statements.generic_plans + custom_plans > 0`).
2. S2: in a full cache, reusing a shape at index 2 or above moves only that
   shape, and the evictions that follow are the oldest first.
3. S3: two appends through one `PostgresStore` share its catalogue.
