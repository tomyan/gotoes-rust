Commit: a7bc1700b6054d0796b8aac27e0c2be6fe1fbab0
Verdict: capped

# Slice E4, test adversary, round 2 (the last)

Re-stamped on a7bc1700b6054d0796b8aac27e0c2be6fe1fbab0, the merge of
origin/main e162f16 (slice A8). This is not a third round.
`git diff 38e23a1 a7bc170 -- crates/gotoes-postgres` is empty, and no file
that defines `Seq` changed. On a7bc170, `cargo nextest run -p
gotoes-postgres` passes all 513 tests. C01, C03, C06 and C09 were applied
again to a7bc170 and each still passes all 513 tests. The findings below,
made on 38e23a1, therefore hold for a7bc170 unchanged.

Base origin/main 9dfc22e. Go reference d9c89c7. Round 1 reviewed b8c26fa
and failed with eleven survivors. The library code under review is the same
as in b8c26fa; between that commit and 38e23a1 only tests, doc comments and
a docs link changed. Each attempt was applied to a detached worktree of
38e23a1 and run with `timeout 400 cargo nextest run -p gotoes-postgres
--no-fail-fast` (CARGO_BUILD_JOBS=4). Unchanged tree: 513 tests, all pass.
For each survivor I wrote the test that would refuse it and checked that it
passes on the unchanged tree and fails on the survivor. None of these tests
is committed.

## Round-1 survivors: closed

| Attempt | Now caught by |
|---|---|
| A01 plain `+` in `record_watermark_if_due` | `cadence_tests::given_a_checkpoint_near_the_largest_sequence_when_due_then_the_sums_wrap_as_gos_do` |
| A02 plain `+` in `observe_persisted_watermark` | `cadence_tests::given_a_checkpoint_at_the_largest_sequence_when_observed_then_the_sum_wraps_as_gos_does` |
| A03 `observe` reloads instead of reading through the cache | `cadence_tests::given_a_fresh_cache_when_observed_then_it_reads_through_the_cache` |
| A04 `CheckpointError::Load` is its own source | `cadence_tests::given_a_source_that_gives_no_connection_when_due_then_the_loads_error_is_returned` |
| A05 `WatermarkLoadError::Malformed` is its own source | `load_tests::given_an_undecodable_checkpoint_when_loaded_then_the_source_is_the_decoders_error` |
| A06 the classify failure is left out of the insert's text | `record_tests::given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_both_errors_are_written` |
| A07 a check due by the interval starts the minute | `persisted_watermark::tests::a_check_due_by_the_interval_does_not_start_the_minute` |
| A09 the refresh second counts from the start of the load | `persisted_watermark::tests::the_second_counts_from_the_end_of_the_load` |
| A10 the query failure is written with the driver's `Display` | `load_tests::given_a_table_that_is_gone_when_loaded_then_the_text_is_gos` |
| A11 a failed load in `record_watermark_if_due` is ignored | `cadence_tests::given_a_source_that_gives_no_connection_when_due_then_the_loads_error_is_returned` |
| A12 a failed reload is read as "no rise" | `cadence_tests::given_a_reload_that_fails_when_due_by_time_then_its_error_is_returned_and_nothing_recorded` |

All of round 1's caught attempts (A08, A13, A14, A15) are still caught.

## New survivors of class (a)

### C01: a rise seen through the cached load does not restart the minute

```diff
         let mut state = self.state();
-        state.raise(loaded, at);
+        state.value = state.value.max(loaded);
         state.loaded_at = Some(at);
```

(`PersistedWatermark::value`, `src/persisted_watermark.rs`.)

No test caught it. Class (a). Go's `loadAndCache` calls `raiseLocked`, so
when a store sees another store's checkpoint through its cached load, its
minute starts again. Go's comment gives the reason: "stores that see each
other's checkpoints do not each record one a minute". With this variant,
each store on a table counts its minute from its own last rise. A store
then records a time-due checkpoint even when another store recorded one
less than a minute ago; the reload does not prevent this, because the cache
already holds that checkpoint, so the reload finds no rise. Every
application that runs more than one store on a table is affected. The
existing tests reach the rise only through `raise` and through
`reload_persisted_watermark`, never through `value`.

Test that refuses it (checked):

1. At t0, store A's first check, `record_watermark_if_due(seq(3))`.
2. Another store records 5.
3. At t0+30 s, A's `persisted_watermark_value` loads 5.
4. At t0+60 s, A's `record_watermark_if_due(seq(7))`.
5. The stored checkpoints are still `[5]`.

### C03: the load's query failure has no source

```diff
-            Self::Query(source) => Some(source),
+            Self::Query(_) => None,
```

(`WatermarkLoadError::source`, `src/persisted_watermark/error.rs`.)

No test caught it. Class (a). Go wraps the driver's error with `%w`, so a
caller can find the `pq.Error` and its SQLSTATE in the chain. With this
variant, a realistic load failure (missing table, a role without SELECT, a
dropped connection) loses it. `given_a_table_that_is_gone_when_loaded_then_the_text_is_gos`
checks the text and the variant, but not the source.

Test that refuses it (checked): in that test, `error.source()` downcasts to
`tokio_postgres::Error` with SQLSTATE 42P01 (`UNDEFINED_TABLE`).

## New survivors of class (b)

Both survivors below are on the path where the checkpoint's payload cannot
be encoded. That happens only when the wall clock is outside years 0 to
9999, so the inputs are outside any realistic use. No test reaches
`CheckpointError::Encode`.

### C06: `CheckpointError::Encode` is its own source

```diff
-            Self::Encode(encode) => encode.source(),
+            Self::Encode(encode) => Some(encode),
```

No test caught it. Class (b). `Display` already writes the encode error's
text, so a reporter that walks the chain writes it twice.

### C09: an encoding failure is ignored and an empty payload is sent

```diff
-        let data = checkpoint_data(watermark, now().wall).map_err(CheckpointError::Encode)?;
+        let data = checkpoint_data(watermark, now().wall).unwrap_or_default();
```

No test caught it. Class (b). Go returns
`encode watermark checkpoint %d: ...` before the insert. With this variant
the insert is sent, and the server refuses it with an `Insert` error about
invalid JSON.

Test that refuses both (checked):

1. Call `record_watermark(seq(2000), at)`, where `at` reads the wall clock
   as `datetime!(-0001-12-31 23:59:59 UTC)`.
2. It returns `CheckpointError::Encode(_)`.
3. Its text starts `encode watermark checkpoint 2000: `.
4. Its `source()` is `None`.
5. Nothing is stored.

## Class (c), and attempts with no change in behaviour

- B15, class (c), still passes: `AND schema_type = $1 OR $1 = ''` in
  `load_query`. `$1` is always the constant schema type, so behaviour is
  unchanged. The edit hides behind a condition no caller can reach. Only a
  test of the query text would refuse it.
- B16, no change in behaviour, still passes: `created` is sent in the wall
  clock's own offset, not converted to UTC first. The column is
  `timestamptz`, so the stored instant is the same.
- C04, no change in behaviour: `reload_persisted_watermark` returns
  `loaded.max(cached)`. After the raise, the cached value is already at
  least `loaded`.

There is no bound-only variant to report.

## New attempts the tests caught

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| C02 | `reload_persisted_watermark` raises the value without restarting the minute | `cadence_tests::given_another_store_recorded_within_the_caches_second_when_due_by_time_then_none_is_recorded` |
| C12 | every unique violation of the insert is read as a taken sequence, without comparing the constraint with the primary key | `record_tests::given_gap_markers_at_the_next_five_sequences_when_recorded_then_it_fails_naming_each`, `record_tests::given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_both_errors_are_written` |

## Entries for TIDY.md

- `reviews/E4/adversary.md`, C01, class (a): `PersistedWatermark::value`
  sets the value without `raise`, so a rise seen through the cached load
  does not restart the minute. Test that would refuse it: store A first
  checks at t0; another store records 5; A loads 5 through the cache at
  t0+30 s; at t0+60 s A's `record_watermark_if_due(seq(7))` records
  nothing, and the stored checkpoints stay `[5]`.
- `reviews/E4/adversary.md`, C03, class (a): `WatermarkLoadError::Query`
  gives no source. Test that would refuse it: a load on a dropped table has
  as its `source()` a `tokio_postgres::Error` with SQLSTATE 42P01.
- `reviews/E4/adversary.md`, C06, class (b): `CheckpointError::Encode`
  gives itself as its source. Test that would refuse it: `record_watermark`
  with the wall clock at year -1 returns `CheckpointError::Encode`, with
  text starting `encode watermark checkpoint 2000: `, `source()` `None`,
  and nothing stored.
- `reviews/E4/adversary.md`, C09, class (b): `record_watermark` ignores an
  encoding failure and inserts an empty payload. Test that would refuse it:
  the same test as C06.
