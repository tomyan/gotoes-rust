Commit: ba269e406ce23226fb575362bc10c5432f063a2c
Verdict: capped

# Slice E3: test adversary, confirmation at ba269e4 (after round 2)

I reviewed ba269e4 on slice-E3, against Go `/home/user/gotoes` at d9c89c7,
in a detached worktree. Each wrong implementation was run with
`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres
--no-fail-fast`. The baseline is 645 tests, all of which pass. Every change
was reverted, and the worktree has been removed.

- **The three survivors of round 2 are caught now.**
- **I tried 3 new wrong implementations on the code changed since f27d751
  and 1 passed, of class (a).** That code is 7411b0a's connection text and
  d2dd1f0's watermark field.

The rounds are capped at two, so the verdict is `capped`.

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

1. `reviews/E3/adversary.md`, c03, class (a): `StoreParts::handle` could
   give a stream its own persisted watermark (`Arc::default()`). Each read
   then loads the watermark again, and checkpoints by time are lost for
   short reads. **Test needed:** two reads on one `counted` store within a
   second; the second takes one connection fewer than the first.
