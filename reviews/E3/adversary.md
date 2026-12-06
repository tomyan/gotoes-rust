Commit: e9d423143bcfd17db14a3655c173762c01e32d1a
Verdict: pass

Confirm at 6fa5de6 (2026-12-05, merge of main at 9eca694): dropping `.with_origin(origin)` in event_row.rs fails `given_an_event_with_every_field_then_the_read_gives_each_as_appended`; c03 (`Arc::default()` in `StoreParts::handle`) still fails `given_two_reads_on_one_store_within_a_second_then_the_second_does_not_load_the_watermark_again`; the verdict stands.

Confirm at e9d4231 (2026-12-05, merge of main at ee439ff, slice B4): `git diff 6fa5de6 e9d4231 -- crates/gotoes-postgres` is empty, so no E3 test or code changed and every wrong implementation refused at 6fa5de6 is still refused; the verdict stands.

Confirm at 25a54d4 (2026-12-05): the `test:` commit swaps wall-time checks for a held monotonic clock in two fill tests and the c03 seam test; c03 (`Arc::default()` in `StoreParts::handle`) still fails the seam test (first 4, second 4), `missing < bound` in pass_or_fill fails `given_a_cached_watermark_below_a_sequence_erased_at_the_persisted_watermark_then_it_is_passed`, and `persisted_watermark_value` in place of the reload fails both cached-watermark fill tests; the verdict stands.

Confirm at 9798fe0 (2026-12-05): `git diff --stat f8e375e 9798fe0` touches only TIDY.md and reviews/E3/; TIDY.md slice E3 item 11 records c03 as refused, as below; the verdict at f8e375e stands.

# Slice E3: test adversary, confirm of round 2 on the final commit (f8e375e)

This is a confirm, not a third round. At f8e375e, I applied the one
survivor left at ba269e4, c03, in a detached worktree. I ran it with
`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres
--no-fail-fast`.

- **The baseline passes:** 646 tests, all passing.
- **c03 is refused.** With c03 applied, 1 test fails:
  `seam_tests::given_two_reads_on_one_store_within_a_second_then_the_second_does_not_load_the_watermark_again`.
- **What changed since ba269e4:** in gotoes-postgres, only that test, in
  f8e375e. The merge 5b88610 changes nothing in the crate.

No class (a) or (b) survivor of any round remains. The change was
reverted, and the worktree has been removed.

## At ba269e4 (round 2 confirm): capped, 1 survivor, now refused

The verdict at ba269e406ce23226fb575362bc10c5432f063a2c was `capped`, with
c03 below as its one survivor. The `TIDY.md` entry it asked for is no
longer needed.

## Round 2 survivors, rerun at ba269e4

| Variant | Class | Caught by |
|---|---|---|
| b01: a failing first row's error is not kept | b | `stream_error_tests::given_a_first_row_that_does_not_read_when_it_is_mended_then_the_stream_still_gives_its_error` |
| b02: the at-least target is cleared before its check | a | `stream_error_tests::given_at_least_a_sequence_never_assigned_then_every_poll_is_refused` |
| b06: a connection failure is not named by the call that needed it | a | `seam_tests::given_a_source_that_refuses_then_each_read_names_the_call_that_needed_the_connection`, `basic_tests::given_a_source_that_cannot_connect_then_the_read_names_the_call_and_the_cause_once` |

## New wrong implementations at ba269e4

### Caught

| Variant | Wrong implementation | Caught by |
|---|---|---|
| c01 | a connection failure written with `chain_text` (the cause twice) | `basic_tests::given_a_source_that_cannot_connect_then_the_read_names_the_call_and_the_cause_once` |
| c02 | a fill's connection failure written `fill gap` without its sequence | `seam_tests::given_a_source_that_refuses_then_each_read_names_the_call_that_needed_the_connection` |

### Survivor

#### c03: a stream's handle gets its own persisted watermark (class a)

```diff
--- a/crates/gotoes-postgres/src/store.rs
@@ impl<S: Clone, C: Clone> StoreParts<S, C> { fn handle
             shared: Arc::clone(&self.shared),
-            watermark: Arc::clone(&self.watermark),
+            watermark: Arc::default(),
```

No test caught it.

**How the slip arises.** d2dd1f0 moved the persisted watermark out of
`Shared` into its own `Arc` field. `handle()` now has to clone that field
by hand, and writing it as `PostgresStore::new` does (`Arc::default()`)
is an easy slip.

**What breaks.** Every stream then has an empty watermark cache of its
own. That changes two things:

- **One extra query per read.** Every read loads the persisted watermark
  from the table. Go reads it through the endpoint's cache, at most once
  a second for the endpoint (`persistedBound.load`, and
  STORE_HEALTH_PLAN.md section 2.1).
  - I checked this with a probe test through the seam tests' counting
    source: two reads of one event on one store.
  - At ba269e4 the second read takes 3 connections; with c03 it takes 4.
- **Checkpoints by time are lost.** `checkpoint_due`'s one-minute timer
  starts again in every stream's cache. A store whose reads are short and
  advance fewer than `CHECKPOINT_INTERVAL` (1,000) sequences each never
  records a checkpoint by time. Its persisted watermark then lags by up to
  1,000 sequences. The store's own cache (`cached_persisted_watermark`,
  which slices E5 and E6 read) never sees what its streams loaded or
  recorded.

**Class.** The events read are the same. The class is (a) on the same
ground as round 1's a05: a behaviour Go fixes, its load and checkpoint
cadence, changes for every application that reads more than once.

**Test that would refuse it.** In `seam_tests`, two reads on one
`counted` store within a second. The second read takes one connection
fewer than the first: no load of the persisted watermark. A second test,
on the step clock, could check that a short read more than a minute after
the store's first records a checkpoint by time.

## Round 2 (f27d751): capped, 3 survivors, all caught at ba269e4

At f27d751, the 20 survivors of round 1 were all caught. Of 6 new wrong
implementations, 3 passed:

- b01 (b): a failing first row's error is not kept.
- b02 (a): `at_least.take()` before the check.
- b06 (a): connection failures written `take a connection`.

The connection texts written without conversion or without the cause
chain (b03, b04, b05) were caught.

## Round 1 (0353d0b): fail, 20 survivors, all caught at f27d751

The 20 survivors were:

- **Selection:** a01 (`LatestN` ignores the filters), a02 (`MAX(seq)` for
  at-least), a03 (boundaries ignore `to_seq`), a24 (boundaries not
  deferred with `at_least`), a29 (a failed boundary read gives an empty
  stream).
- **Watermark and fills:** a05 (no fill waits), a07 (`missing < bound`),
  a09 (the persisted watermark ignored, behind a relay test that counted
  0 bytes), a27 (every failed fill statement is treated as a refusal),
  a32 (the fill warning once per store).
- **The stream:** a14 (an error ends the stream), a15 (rows that do not
  scan are skipped), a16 (a scan failure drops the events before it), a17
  (a historical end is not terminal), a18 (the time start is not rounded).
- **The read event and the snapshot:** a19 to a22 (expiry, agent or key
  fields wrong in a read event), a23 (the snapshot ignores its filters).

Ten further variants were caught in round 1.

## Class (c) variants that passed

None.

## Entries for TIDY.md

None. c03, the entry at ba269e4, is refused at f8e375e.
