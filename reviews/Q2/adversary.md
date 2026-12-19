Commit: c3af98612fe41ad90a0644e6971e601c43e76e07
Verdict: capped

## Confirmation at c3af986

c3af986 merges origin/main at c6b0e14 (slice S2) into slice-Q2 at 03274ba.
No new round of variants was run: the two-round cap was reached at
03274ba. `git diff 03274ba c3af986 -- . ':!reviews'` changes `FACTORY.md`
(one line on `spec/`), `TIDY.md` (the slice S2 section, and item 8 of the
slice Q2 section) and files under `spec/`. It changes no file under
`crates/`, no test file and no gate file, so the verdict and survivors of
the pass at 03274ba, below, stand unchanged. `TIDY.md`, "2026-12-18, slice
Q2", item 8, names `reviews/Q2/adversary.md` and both survivors, T2 (class
(a)) and T4 (class (b)), with the test that would refuse each.

The suite was run once on the merged tree, in a scratch worktree at
c3af986 with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`, under
`timeout`: `cargo nextest run --workspace` ran 3007 tests, all of which
passed, in 35.3 s. The worktree has since been removed.

## Pass at 03274ba

Confirming pass of the test-adversary review of slice Q2, after round 2 of
2 (the last round). Round 2 reviewed 440909b and was capped with four
survivors (N4 class (a); K6, K2 and K1 class (b)). This pass checks that
03274ba refuses those four. It also tries wrong forms of the one code change
made since then: `latest_n_start` in
`crates/gotoes-postgres/src/ordered_reader/start.rs` now stops the
watermark's advance at the read's `to_seq`.

The work was done in a scratch worktree at 03274ba with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`. The worktree has since been
removed. Baseline: `cargo nextest run --workspace --all-targets` ran 3007
tests, all of which passed, in 23.8 s. Each variant was applied on its own,
the whole workspace suite was run against it under `timeout` with
`--no-fail-fast`, and the tree was then restored.

All four round-2 survivors are now refused. Two wrong forms of the
`to_seq` loop are refused. Two pass:

- T2, class (a): the advance stops one short of `to_seq`
  (`crates/gotoes-postgres/src/ordered_reader/start.rs:58`).
- T4, class (b): the loop advances once before it checks `to_seq`
  (`crates/gotoes-postgres/src/ordered_reader/start.rs:58-59`).

## Round-2 survivors

| # | Round-2 variant, applied again | Refused by |
|---|---|---|
| N4 | `ordered_reader/start.rs`: `self.anchored = true;` removed from `latest_n_start` | `gotoes-postgres database_tests::read_tests::watermark_read_tests::given_a_table_without_a_checkpoint_when_a_latest_n_read_starts_then_it_records_one` |
| K6 | `contract/window.rs`: `assert_eq!(start.is_some(), before_first.is_some(), ...)` | `gotoes-testkit contract::fault_tests::window_tests::each_delivery_refuses_a_wrong_start` |
| K2 | `contract/window.rs:84`: the live delivery takes `stream.window()` without `reported_window`, so its start is not checked | the same test |
| K1 | `contract/window.rs`: the start is compared only when the window has a first event | the same test |

## Variants that passed (class a or b)

### T2: the advance stops one short of `to_seq` (class a)

`crates/gotoes-postgres/src/ordered_reader/start.rs:58`

```diff
-        while to_seq.is_none_or(|to_seq| self.watermark < to_seq)
+        while to_seq.is_none_or(|to_seq| self.watermark + 1 < to_seq)
             && self.advance().await? == super::AfterAdvance::Again
```

No test caught it. When the watermark is at `to_seq - 1` before an
advance, the variant does not advance. The window is then selected at or
below `to_seq - 1`, and `end_at_window` ends the read there. So the event at
`to_seq` is left out of the window and is not delivered. This happens in
three ordinary cases:

- A table with no checkpoint and `to_seq` 1: the watermark is 0, so the
  loop never runs and the window is `Empty`. I confirmed this with a
  temporary test, removed with the worktree. On a table holding q1 and q2,
  `latest(2).with_to_seq(seq(1))` delivers `[1]` at 03274ba and nothing
  with the variant.
- The persisted watermark is `to_seq - 1`. The loop never runs, and the
  committed event at `to_seq` is left out.
- An append is held at `to_seq`. The first advance stops at `to_seq - 1`,
  and the variant does not wait for the held append. I confirmed this with
  a second temporary test. Table: q1, q2, q3 held, q4. With
  `latest(2).with_to_seq(seq(3))` and the held append committed after
  100 ms, the read delivers `[2, 3]` at 03274ba and `[1, 2]` with the
  variant.

An off-by-one in this comparison is a careless mistake. The inputs are
reads that applications send, and the events returned change, so it is
class (a). The existing test `given_an_append_held_above_the_to_seq_...`
does not catch it. There, the first advance takes the watermark to 2 =
`to_seq`, past `to_seq - 1`, so both conditions stop the loop at the same
place.

Test needed: in
`crates/gotoes-postgres/src/database_tests/read_tests/historical_start_tests.rs`,
append q1 and q2, read `latest(2).with_to_seq(seq(1))`, and assert that the
window ends at 1 and the read delivers `[1]`. The held-at-`to_seq` case
above (window last 3, events `[2, 3]`) also refuses T2 and is closer to the
loop's purpose. Either test passes at 03274ba.

### T4: the loop advances once before it checks `to_seq` (class b)

`crates/gotoes-postgres/src/ordered_reader/start.rs:58-59`

```diff
-        while to_seq.is_none_or(|to_seq| self.watermark < to_seq)
-            && self.advance().await? == super::AfterAdvance::Again
+        while self.advance().await? == super::AfterAdvance::Again
+            && to_seq.is_none_or(|to_seq| self.watermark < to_seq)
         {}
```

No test caught it. With the operands swapped, the loop always makes one
advance, even when the persisted watermark is already at or above
`to_seq`. That advance waits only when the sequence directly above the
persisted watermark is held by an append in flight. Only then does the read
stall, until that transaction ends: the defect the code change removes.
The window and the events are unchanged. I confirmed the stall with a
temporary test, removed with the worktree. Table: q1, q2, a checkpoint row
at seq 3 with `checkpoint_seq` 3, q4 held, q5. A new store reads
`latest(2).with_to_seq(seq(2))`. At 03274ba it reports its window at once.
With the variant it does not report one within the test's wait (5 s). The
unchanged `ignore to_seq` form (T1 below) fails the same test.

Swapping the two operands is a careless mistake. However, the variant only
delays the read, and only when a checkpoint sits exactly one below an
append in flight while `to_seq` is at or below it. I class it (b).

Test needed: the case above in `historical_start_tests.rs`. Write a
checkpoint row directly (as `insert_checkpoint` in
`watermark_tests/cadence_tests.rs` does) so that the persisted watermark is
directly below a held append. Read `latest(2).with_to_seq(seq(2))` from a
new store, and assert that the window `[1, 2]` comes within `in_time`.

## Class (c) variants that passed

None.

## Variants the tests refused

| # | Wrong implementation | Refused by |
|---|---|---|
| T1 | `ordered_reader/start.rs:58`: the `to_seq` condition removed, so the advance runs until nothing more is visible (the code before 7aac790) | `historical_start_tests::given_an_append_held_above_the_to_seq_then_the_window_does_not_wait_for_it` |
| T3 | `ordered_reader/start.rs:58`: `self.watermark <= to_seq`, one advance past `to_seq` | the same test |

## Notes

- Apart from `latest_n_start`, no library code changed between 440909b and
  03274ba. The refused variants of earlier rounds were not run again.

## Entries for TIDY.md

- `reviews/Q2/adversary.md` T2, class (a): in
  `crates/gotoes-postgres/src/ordered_reader/start.rs:58`, the `LatestN`
  start's advance can stop one short of `to_seq` (`self.watermark + 1 <
  to_seq`) without a test failing, which leaves the event at `to_seq` out
  of the window and the read. Test needed: in
  `database_tests/read_tests/historical_start_tests.rs`,
  `latest(2).with_to_seq(seq(1))` on q1 and q2 delivers `[1]`, or with q3
  held and committed during the read, `latest(2).with_to_seq(seq(3))`
  delivers `[2, 3]`.
- `reviews/Q2/adversary.md` T4, class (b): in
  `crates/gotoes-postgres/src/ordered_reader/start.rs:58-59`, the `LatestN`
  start's loop can advance once before it checks `to_seq` without a test
  failing. The read then waits for an append held directly above a
  persisted watermark that is already at or above `to_seq`. Test needed: in
  `historical_start_tests.rs`, a checkpoint row written directly at 3, an
  append held at 4, and `latest(2).with_to_seq(seq(2))` from a new store
  reports its window within `in_time`.
