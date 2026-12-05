Commit: 4316c06b74a901399f04f0e06564cd59c05d9a17
Verdict: pass

# Slice E2b: test adversary, round 2, confirmed on the merge

This report confirms the round 2 result on the merge commit 4316c06.
That commit merges origin/main (8fa936d, slice I7) into 8d57895, which
round 2 passed. Within slice E2b, the only change the merge makes is in
`database_tests/append_tests/order_tests.rs`: `quote_event` now builds
`ErasureConfig::at(expires_at)` where it wrote the struct literal
before. I7 made `ErasureConfig` `#[non_exhaustive]`, and `at` sets
`expires_at: Some(expires_at)`, so the helper builds the same value.

All 1096 tests pass on the merge. I ran every attempt below again on the
merge, and each is caught by the same tests as on 8d57895, with S1 to S3
among them. The merge adds no library code to slice E2b, so it leaves
nothing new to attack.

Round 1 reviewed ffa127d and failed it with three class (a) survivors
(S1 to S3). Round 2 reviews 8d57895, which adds a test for each survivor
and changes the prepare failure's text to Go's "append statement: prepare
append statement: ...".

Each attempt was applied in a scratch worktree at 8d57895, and again at 4316c06. Then
`cargo nextest run --workspace --no-fail-fast` ran under `timeout 600`
with CARGO_BUILD_JOBS=4 and PostgreSQL 16. Unchanged, 8d57895 passes
all 1089 tests and 4316c06 passes all 1096.

## Round 1's survivors are now refused

### S1: the statement is prepared through the cache but run unprepared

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

Caught by
`database_tests::append_tests::statement_cache_tests::given_a_shape_seen_before_when_appended_again_then_it_is_not_prepared_again`
(`generic_plans + custom_plans` is 2).

### S2: reusing a shape with `swap_remove_front` corrupts the LRU order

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

Caught by
`statement_cache::tests::given_a_shape_in_the_middle_used_again_then_the_others_are_evicted_oldest_first`.

### S3: the store does not keep the catalogue across appends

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

Caught by
`database_tests::append_tests::store_tests::given_a_store_that_has_appended_when_its_sequence_is_renamed_then_the_next_append_uses_the_name_it_kept`.

## Round 1's other attempts, run again (all caught)

| Wrong implementation | Caught by |
|---|---|
| `statement` records the shape before preparing it | `statement_cache_tests::given_preparing_fails_when_asked_then_the_error_is_returned_and_nothing_is_cached`, `..._given_the_cache_fills_while_a_shape_is_prepared_...` |
| `prepare` ignores `BatchContext`'s time (`OffsetDateTime::now_utc()`) | `prepare::tests::given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given` and 3 others |
| the cache keys a shape by its text only | `statement_cache::tests::given_one_text_with_other_types_then_it_is_another_shape` |
| `Cached` prepares with no declared types | 4 database tests, among them `given_a_shape_seen_before_...` and `given_more_batch_shapes_...` |
| the store sends through `Unprepared` | `given_a_shape_seen_before_...`, `given_preparing_fails_when_appended_...`, `given_more_batch_shapes_...` |
| reusing a shape with `swap_remove_back` | `given_the_bound_reached_when_the_oldest_shape_is_used_again_...`, `given_a_shape_in_the_middle_used_again_...` |
| an absent origin agent sent as NULL | `parameter_tests::given_a_batch_then_each_value_is_the_one_its_parameter_describes` and about 40 others |

## New attempt in round 2

### N1: a failed prepare is still recorded in the cache

```diff
@@ -65,11 +65,11 @@ impl AppendStatementCache {
         text: &str,
         types: &[Type],
     ) -> Result<Statement, tokio_postgres::Error> {
-        let statement = source.prepare_cached(connection, text, types).await?;
+        let statement = source.prepare_cached(connection, text, types).await;
         if let Some(evicted) = self.record_use(text, types) {
             source.remove_cached(&evicted.text, &evicted.types);
         }
-        Ok(statement)
+        statement
     }
 
     /// Makes the shape the most recently used, and returns the shape
```

This version returns the error but records the shape anyway. It was
caught by
`statement_cache_tests::given_preparing_fails_when_asked_then_the_error_is_returned_and_nothing_is_cached`.

The new text of `DriverStep::PrepareStatement` is fixed by two tests:
`text_tests::given_each_driver_step_then_its_context_is_gos` and
`statement_cache_tests::given_preparing_fails_when_appended_then_the_error_is_gos_and_nothing_is_stored`.
The second checks the full text through the store, so the error cannot be
classified as a run failure or given round 1's text without a test
failing.

## Class (c) variants that passed

None was run. One comes close: comparing a shape's types by length only.
`Cached` always declares every parameter `text`, and the statement's
text fixes how many parameters there are, so no input the crate can send
tells the two apart. A test would refuse it with one text recorded under
`[TEXT]` and then under `[INT8]`.

## Result

No wrong implementation of class (a) or (b) passed.
