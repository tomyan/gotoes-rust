Commit: b8c26fa59b8e4c80df95e7ec6d1050aef49e9671
Verdict: fail

# Slice E4, test adversary, round 1

Base ea462d8. Go reference d9c89c7 (`postgresstore/persisted_watermark.go`,
`watermark_checkpoint.go`). Each attempt was applied to a detached worktree
of b8c26fa and run with `timeout 400 cargo nextest run -p gotoes-postgres
--no-fail-fast` (CARGO_BUILD_JOBS=4). Unchanged tree: 503 tests, all pass.

For each survivor I also wrote the test that would refuse it, ran it against
the unchanged tree (it passes) and against the survivor (it fails). The
"Test needed" entries below describe those tests. None of them is committed.

## Survivors of class (a)

### A03: `observe_persisted_watermark` reloads instead of reading through the cache

```diff
-        self.persisted_watermark_value(now).await.map(|_| ())
+        self.reload_persisted_watermark(now).await.map(|_| ())
```

No test caught it. Class (a). The returned value is the same, but every
advance more than one past the cache now queries the database. Go's
documented purpose for the function is "at most one query a second". The
existing test advances the clock by `WATERMARK_REFRESH` before the
observation that loads, so it cannot tell the two apart.
Test needed: with a store whose cache was loaded at t, another store records
a checkpoint, then at t (still inside the second)
`observe_persisted_watermark(cached + 2)` leaves
`cached_persisted_watermark()` unchanged.

### A04: `CheckpointError::Load` reports itself as its own source

```diff
-            Self::Load(load) => load.source(),
+            Self::Load(load) => Some(load),
```

No test caught it. Class (a). `Display` already writes the load error's
text, so a reporter that walks the chain (`{:#}`, `anyhow`) prints that text
twice whenever the load fails, for example on a lost connection. No test
gets a `Load` error out of `record_watermark_if_due` at all.
Test needed: `record_watermark_if_due` on a source that gives no connection
returns `CheckpointError::Load(WatermarkLoadError::Connection { .. })`. Its
text starts `load the persisted watermark: ` and its `source()` downcasts to
`deadpool_postgres::PoolError`.

### A05: `WatermarkLoadError::Malformed` reports itself as its own source

```diff
-            Self::Malformed(malformed) => malformed.source(),
+            Self::Malformed(malformed) => Some(malformed),
```

No test caught it. Class (a); it is the same fault as A04.
`given_an_undecodable_checkpoint_when_loaded_then_the_load_fails_naming_the_row`
asserts only `source().is_some()`, which both forms satisfy.
Test needed: that test's `source()` downcasts to `serde_json::Error`. For a
negative checkpoint the load error's `source()` is `None`.

### A10: the load's query failure is written with the driver's `Display`, not Go's text

```diff
-                cause_text(source)
+                source
```

No test caught it. Class (a). With this change a failed load query (missing
table, permission refused, dropped connection) gives tokio-postgres's
"db error: ERROR: ..." text in place of Go's
`load the persisted watermark: <server message>`. No test makes the load
query fail.
Test needed: drop the table, then `load_persisted_watermark()`. The text
must equal
`load the persisted watermark: relation "<table>" does not exist`, and the
source must carry SQLSTATE 42P01.

### A11: a failed load in `record_watermark_if_due` is ignored

```diff
-        let current = self
-            .persisted_watermark_value(now)
-            .await
-            .map_err(CheckpointError::Load)?;
+        let current = self.persisted_watermark_value(now).await.unwrap_or(None);
```

No test caught it. Class (a). Below the interval the call returns `Ok(())`
when the database cannot be reached, where Go returns the error. Above it
the call returns a `Connection` error from the insert, not the load's
error. The test for A04 refuses this too.
Test needed: the same test as A04.

### A12: a failed reload in `record_watermark_if_due` is read as "no rise"

```diff
-            let reloaded = self
-                .reload_persisted_watermark(now)
-                .await
-                .map_err(CheckpointError::Load)?;
+            let reloaded = self.reload_persisted_watermark(now).await.unwrap_or(current);
```

No test caught it. Class (a). A checkpoint due by time goes on to the insert
when the reload fails, where Go returns the load error. If the reload failed
on a malformed row, the insert succeeds and records over it. If it failed on
the connection, the caller gets a `record watermark checkpoint N:` error,
not the load's.
Test needed: first check at t0. At t0+59.5 s load the cache, then insert an
undecodable checkpoint row whose id sorts highest. At t0+60 s
`record_watermark_if_due(seq(7))` must return
`CheckpointError::Load(WatermarkLoadError::Malformed(_))` and store nothing.

## Survivors of class (b)

### A01: plain `+` for the interval sum in `record_watermark_if_due`

```diff
-        if proven.get() < level(current).wrapping_add(CHECKPOINT_INTERVAL) {
+        if proven.get() < level(current) + CHECKPOINT_INTERVAL {
```

No test caught it. Class (b). The release profile has no `overflow-checks`,
so a release build wraps as Go does. A debug build panics when the
persisted watermark is within 1000 of `i64::MAX`.
`near_the_largest_sequence_the_sums_wrap_as_gos_do` covers only
`checkpoint_due`, not this second sum in the store.
Test needed: store a checkpoint of `i64::MAX - 10` (with its own id). Then
`record_watermark_if_due(seq(i64::MAX - 5))` records it, and the stored
watermarks are `[i64::MAX - 10, i64::MAX - 5]`.

### A02: plain `+` in `observe_persisted_watermark`

```diff
-        if proven.get() <= cached.wrapping_add(1) {
+        if proven.get() <= cached + 1 {
```

No test caught it. Class (b): a debug build panics when the cached value is
`i64::MAX`.
Test needed: store a checkpoint of `i64::MAX` and load it through the
cache. Then `observe_persisted_watermark(seq(i64::MAX))` returns `Ok`.

### A06: the joined classify failure is left out of `CheckpointError::Insert`'s text

```diff
-                match classify {
-                    Some(failure) => write!(
-                        formatter,
-                        "\nread primary key name of {}: {}",
-                        failure.table_name, failure.cause
-                    ),
-                    None => Ok(()),
-                }
+                let _ = classify;
+                Ok(())
```

No test caught it. Class (b). Two things must happen together: a unique
violation on the sequence, and then a failed read of the primary key's name.
In use that means a connection failure during the first, uncached catalogue
read. Go joins the two errors (`errors.Join`). The append path has a test of
this branch (`given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_classifying_fails`);
the checkpoint path has none.
Test needed: the same setup (replace the primary key with a unique index on
seq, put a gap marker at the next identity value), then
`record_watermark(seq(2000))`. The text must equal
`record watermark checkpoint 2000: duplicate key value violates unique constraint "<t>_seq_unique"\nread primary key name of <t>: sql: no rows in result set`.

### A07: a check due by the interval starts the minute

```diff
+        let mut state = self.state();
+        let first = state.checked_at.is_none();
+        let checked_at = *state.checked_at.get_or_insert(now);
         if proven >= current.wrapping_add(CHECKPOINT_INTERVAL) {
             return true;
         }
-        let mut state = self.state();
-        let Some(checked_at) = state.checked_at else {
-            state.checked_at = Some(now);
+        if first {
             return false;
-        };
+        }
```

No test caught it. Class (b). In Go, and in the slice's own doc comment, the
first check *not* due by the interval starts the minute. The difference shows
only when that first interval-due checkpoint is not recorded (a refused or
failed write) and a later call proves a lower watermark a minute on. The
variant then records a time-due checkpoint one check earlier than Go.
Test needed (unit): on a new cache, `checkpoint_due(1100, Some(100), t)` is
true, and then `checkpoint_due(102, Some(100), t + CHECKPOINT_MAX_AGE)` is
false.

### A09: the refresh second counts from the start of the load

```diff
-        let loaded = load().await?;
         let at = now();
+        let loaded = load().await?;
```

No test caught it. Class (b). Go sets `loadedAt` (and the rise time) after
the load. With this variant a load that takes most of a second (a slow or
locked server) is already stale when it returns, so the next caller loads
again. The value is unchanged; the number of loads grows.
Test needed (unit): a load that moves the test clock 800 ms before it
returns, then a call 500 ms later, must not load (one load in all).

## Survivors of class (c), and attempts with no change in behaviour

- B15, class (c): `AND schema_type = $1 OR $1 = ''` in `load_query`. `$1` is
  always the constant schema type, so behaviour is unchanged. The edit hides
  behind a condition no caller can reach. No test would refuse it short of
  comparing the query text.
- B16, no change in behaviour: `created` is sent in the wall clock's own
  offset, not converted to UTC first. The text carries the offset and the
  column is `timestamptz`, so the stored instant is the same. Not a wrong
  implementation.

There is no bound-only variant to report.

## Attempts the tests caught

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| A08 | `value()` drops the second freshness check after taking the load lock | `persisted_watermark::tests::a_caller_during_another_load_waits_for_it_and_does_not_load` |
| A13 | the insert classifies every error, not only SQLSTATE 23505 | `record_tests::given_a_table_that_is_gone_when_recorded_then_it_fails_with_the_drivers_error` |
| A14 | the negative check comes before the id check | `checkpoint::tests::a_stored_checkpoint_below_zero_with_another_id_is_the_mismatch_go_reports`, `every_golden_stored_checkpoint_is_read_as_go_reads_it` |
| A15 | the payload is encoded again on each attempt | `record_tests::given_a_gap_filler_took_the_checkpoints_sequence_when_recorded_then_it_retries_with_a_new_sequence` |
| B01 | no watermark is bound as 1 in the erasure statements | `expired_tests::given_no_watermark_then_the_statements_are_bound_at_zero`, erasure golden |
| B02 | `>` for the interval rule | `checkpoint_due`, `an_interval_past_is_due_and_one_less_is_not`, four database tests |
| B03 | `<=` for the refresh second | `a_loaded_value_is_used_for_a_second_and_then_loaded_again` and three more |
| B04 | `>=` in `raise` | `a_raise_only_moves_up_and_only_a_rise_restarts_the_minute` and three more |
| B05 | `reload` returns the higher value without raising the cache | `load_tests::given_another_stores_checkpoint_then_the_cache_sees_it_after_a_second_and_the_reload_at_once`, cadence N2 test |
| B06 | `<` in `observe` | `cadence_tests::given_a_watermark_at_most_one_past_the_cache_when_observed_then_nothing_is_queried` |
| B07 | `<=` for the reload's interval check | `cadence_tests::given_another_store_recorded_within_the_caches_second_when_due_by_the_interval_then_it_is_recorded` |
| B08 | the rise check after the reload is dropped | `cadence_tests::given_another_store_recorded_within_the_caches_second_when_due_by_time_then_none_is_recorded` |
| B09 | a rise does not restart the minute | `given_another_stores_checkpoint_seen_then_the_minute_counts_from_it`, cadence N2 test |
| B10 | `ORDER BY seq DESC` in the load | `load_tests::given_checkpoints_with_different_digit_counts_when_a_new_store_loads_then_it_has_the_highest` |
| B11 | a checkpoint of 0 is refused as below 0 | `a_stored_checkpoint_of_zero_with_its_own_id_is_no_watermark`, the golden loads, `given_a_stored_checkpoint_of_zero_when_loaded_then_there_is_no_watermark` |
| B12 | four attempts, not five | `given_gap_markers_at_the_next_five_sequences_...`, `..._four_sequences_...` |
| B13 | the cache is raised before the insert | both refusal tests |
| B14 | every check that is not due restarts the minute | `given_another_stores_checkpoint_seen_then_the_minute_counts_from_it`, `cadence_tests::given_a_reader_advancing_...` |

## Tests needed

One for each survivor of class (a) or (b), as described above:

- A03: observing inside the second uses the cache.
- A04 and A11: a load failure from `record_watermark_if_due`, with its
  variant, its text and its source.
- A05: the malformed load's source is the decoder's error.
- A10: the load query's failure text.
- A12: a failed reload is returned and nothing is recorded.
- A01 and A02: store-level calls with a persisted watermark near `i64::MAX`.
- A06: the classify failure joined to the checkpoint insert's text.
- A07: a check due by the interval does not start the minute.
- A09: the refresh second counts from the end of the load.
