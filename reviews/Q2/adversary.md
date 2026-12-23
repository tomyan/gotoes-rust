Commit: 5114f1a749e46ad39cf565590df261f68c2fd1c0
Verdict: capped

Note by the slice's builder, not the reviewer. The push's commit rules refused two unpushed commit kinds, so the commits after 9fda39e were rebuilt with the same trees. 65a0547 (`refactor:`) became 4414301 (`slice(Q2):`), because a refactor commit may not change test files' impl lines. f5d40c1 (`tidy:`) became a9579b2 (`test:`, the three test-file comments) and 5114f1a (`tidy:`, the module header), because a tidy commit may change no test file. abdd175, 511ad3a and 1fef638 became 791d3f4, fc45dc7 and 0c7d7c4. Each new commit's tree equals the old one's (`git diff` is empty), and 5114f1a's tree is f5d40c1's, the tree reviewed here. Line 1 names 5114f1a, and the text below keeps the old hashes.

## Confirmation at f5d40c1

This is a confirm pass after the two-round cap. Since 511ad3a
(`git diff 511ad3a f5d40c1`):

- 1fef638 turns the `top_up_to_n` "cut off before any event" test in
  `crates/gotoes-client/tests/client/resume_latest.rs` into a table of
  three cases:
  - window 5 to 6, `latest_n` 2, `limit` 4, resumed with
    `{"since_sequence": 4, "limit": 2}`;
  - window 1 to 2, `latest_n` 5, resumed with `{"limit": 5}`;
  - window 3 to 5, `latest_n` 5, `limit` 3, resumed with
    `{"since_sequence": 2, "limit": 3}`.
- f5d40c1 changes comments only (in gotoes-testkit, and the test's
  comment).

`crates/gotoes-client/src/stream/resend.rs` is the same as at 511ad3a.

I worked in the scratch worktree at f5d40c1 with its own `CARGO_TARGET_DIR`
and `CARGO_BUILD_JOBS=2`. Baseline: `cargo nextest run -p gotoes-client`
ran 270 tests, all of which passed. I applied each variant on its own, ran
the gotoes-client suite against it under `timeout` with `--no-fail-fast`,
and then restored the code with `git checkout -- crates`.

The new table refuses A7, A8 and A12. T2 and T4 still stand. One new
variant passes: B6, class (a). B3 also passes, but it is equivalent to the
code for every response the client accepts, so it is not a survivor.

### A7, A8 and A12, run again

| # | Wrong implementation (diffs in the 511ad3a section below) | Refused by |
|---|---|---|
| A7 | a window from 1 is resent as it was | `resume_latest::given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window` (case: window 1 to 2) |
| A8 | a window from 1 is resumed with `since_sequence: 1` | the same test |
| A12 | `limit` is the window's count | the same test |

### New variants of the resume before the first event

| # | Wrong implementation | Result |
|---|---|---|
| B1 | before any event, `limit` is `latest_n` and the query's `limit` is ignored | refused by the same test (case: `limit` 3 below `latest_n` 5) |
| B2 | before any event, `limit` is the query's `limit` when it has one, and `latest_n` is ignored | refused by the same test (case: `latest_n` 2, `limit` 4) |
| B3 | before any event, `limit` is the larger of what remains and the window's count | passed; equivalent, see below |
| B6 | `Start::Beginning` when the window's first sequence is 2 or below | **passed**, class (a) |

#### B3: the larger of what remains and the window's count (equivalent)

```diff
-        if let Some(remaining) = self.historical_remaining() {
+        let remaining = match (self.last, self.window) {
+            (None, Some(window)) => self.historical_remaining().map(|r| r.max(window.count())),
+            _ => self.historical_remaining(),
+        };
+        if let Some(remaining) = remaining {
```

No test caught it, and none can. `crates/gotoes-client/src/stream/window.rs`
refuses a window whose count is above what the query asks for, which is
the smaller of `latest_n` and `limit`. Before any event, what remains is
that same smaller number. So the maximum is always what remains, and the
request sent is the same. This is not a wrong implementation, and I do not
count it as a survivor.

#### B6: the beginning when the window starts at 2 (class a)

```diff
             (None, Some(StartWindow::Events { first, .. })) => {
-                Seq::try_from(first.seq.get() - 1).map_or(Start::Beginning, Start::AfterSeq)
+                if first.seq.get() > 2 {
+                    Seq::try_from(first.seq.get() - 1).map_or(Start::Beginning, Start::AfterSeq)
+                } else {
+                    Start::Beginning
+                }
             }
```

No test caught it. The table's windows start at 5, 1 and 3, so the
boundary between starting from the beginning (a first sequence of 1) and
starting after a sequence (2 and above) is checked only on the side of 1.
With a window from 2, the variant resumes from the beginning, not after 1.
With `limit` n the server then sends event 1, which is outside the window,
and leaves out the window's last event. Results change. A window starts
at 2 when the store holds n + 1 events, or when the filters skip event 1,
both ordinary. Writing the bound as `> 2` where `> 1` is meant is the
off-by-one a careless author makes when they write out the
`Seq::try_from` fallback by hand, so I class it (a).

Test needed: one more row in the table in
`given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window`:
`(latest(2), (2, 3), vec![2, 3], json!({"since_sequence": 1, "limit": 2}))`.
I added this row temporarily. It passes at f5d40c1 and refuses B6. It has
since been removed.

### Class (c) variants that passed (f5d40c1)

A11 from the 511ad3a section (an event after an empty window stops the
resume) is unchanged. It is reachable only from a server that breaks the
protocol. No new class (c) variant passed.

## Earlier pass: confirmation at 511ad3a

This is a confirm pass after the two-round cap. It covers the changes since
c3af986 (`git diff c3af986 511ad3a`):

1. `Resend::historical()` in `crates/gotoes-client/src/stream/resend.rs`.
   With `top_up_to_n`, a `latest_n` query that is cut off after its start
   line and before its first event now resumes from one below the window's
   first sequence (`Start::Beginning` when that is 0), with `limit` set to
   what remains. An empty window gives `None`, so it is not resumed. This
   follows `PROTOCOL.md` section 6 at gotoes-meta 2181ce7. The new and
   changed tests are in `crates/gotoes-client/tests/client/resume_latest.rs`.
2. The rename of `LiveStart` to `QueryStart`. It does not change behaviour,
   so I tried no variants of it.

I worked in a scratch worktree at 511ad3a with its own `CARGO_TARGET_DIR`
and `CARGO_BUILD_JOBS=2`. Baseline: `cargo nextest run -p gotoes-client`
ran 270 tests, all of which passed, in 2.5 s. `cargo nextest run --workspace --all-targets`
ran 3008 tests, all of which passed, in 23.4 s.
I applied each variant on its own, ran the gotoes-client suite against it
under `timeout` with `--no-fail-fast`, and then restored the tree with
`git checkout -- .`.

T2 and T4 from the pass at 03274ba are still entries in `TIDY.md` ("2026-12-18,
slice Q2", item 8). No file they concern has changed since then, so they
stand. Of the variants of change 1, nine compiled and were refused, one did
not compile, and four passed:

- A7, class (a): a window whose first sequence is 1 is resent as it was.
- A8, class (a): a window whose first sequence is 1 is resumed after 1,
  which drops event 1.
- A12, class (a): `limit` is set to the window's count, not to what
  `latest_n` and `limit` leave.
- A11, class (c): an event yielded from an empty window stops the resume.
  This arm is unreachable for a server that follows the protocol.

All three class (a) survivors come from one gap. No test cuts off a
`top_up_to_n` query before its first event when the window starts at
sequence 1, or when the window holds fewer than `latest_n` events. The only
such test uses `window_of(5, 6)` with `latest_n` 2 and `limit` 4, so the
window's count and `min(latest_n, limit)` are both 2, and the first
sequence is never 1. I wrote a temporary test, since removed:
`window_of(1, 2)`, `latest(5)`, cut off before any event, then resumed with
`[1, 2, 3, 4, 5]`. It asserts that the second request's options are
`{"limit": 5}` and that the stream yields `[1, 2, 3, 4, 5]`. It passes at
511ad3a and refuses A7, A8 and A12.

### A7: the request is resent as it was when the window starts at 1 (class a)

```diff
             (None, Some(StartWindow::Events { first, .. })) => {
-                Seq::try_from(first.seq.get() - 1).map_or(Start::Beginning, Start::AfterSeq)
+                let Ok(after) = Seq::try_from(first.seq.get() - 1) else {
+                    return historical_body(&self.filters, &self.options).map(Some);
+                };
+                Start::AfterSeq(after)
             }
```

No test caught it. When the window's first sequence is 1, the variant
sends the original `latest_n` request again, which is how slice Q1 resumed.
It does not ask from the beginning with what remains. A window starts at 1
whenever the store holds no more than `latest_n` events, or the latest n
begin at the store's first event. That is usual for a new or small store.
If events are appended before the resume, the resent `latest_n` selects a
later set than the first response did. An author could easily write this
as a fallback for a case they thought could not happen, so I class it (a).

### A8: the start is after 1, not the beginning, when the window starts at 1 (class a)

```diff
-                Seq::try_from(first.seq.get() - 1).map_or(Start::Beginning, Start::AfterSeq)
+                Seq::try_from(first.seq.get() - 1).map_or(Start::AfterSeq(first.seq), Start::AfterSeq)
```

No test caught it. When the window's first sequence is 1, the resume sends
`since_sequence: 1`, so event 1 is never yielded. This is an off-by-one in
the fallback, for the inputs described under A7. Class (a).

### A12: `limit` is the window's count (class a)

```diff
-        if let Some(remaining) = self.historical_remaining() {
+        let remaining = match (self.last, self.window) {
+            (None, Some(window)) => Some(window.count()),
+            _ => self.historical_remaining(),
+        };
+        if let Some(remaining) = remaining {
```

No test caught it. Before any event, the resume's `limit` is the window's
count, not the smaller of `latest_n` and `limit`. When the store holds
fewer than `latest_n` events (window 1 to 2 with `latest_n` 5), the
resume asks for 2. The events appended since are not used to make up n,
which is what `top_up_to_n` is for. The variant takes the default
resume's bound (the window's count, as `historical_remaining` uses under
`resumed_within`) into the top-up branch. An author could make that
mistake without meaning to. Class (a).

### Test needed for A7, A8 and A12

In `crates/gotoes-client/tests/client/resume_latest.rs`, with
`top_up_to_n`: the first response is `within(&window_of(1, 2), &[], false)`
and the second is `resumed(&[1, 2, 3, 4, 5], true)`. Read with `latest(5)`.
Assert that the stream yields `[1, 2, 3, 4, 5]` and that `sent_options` is
`[{"latest_n": 5}, {"limit": 5}]`.

### Class (c) variants that passed (511ad3a)

### A11: an event yielded from an empty window stops the resume

```diff
-            (Some(last), _) => Start::AfterSeq(last),
+            (Some(last), None | Some(StartWindow::Events { .. })) => Start::AfterSeq(last),
+            (Some(_), Some(_)) => return Ok(None),
```

No test caught it. The new arm is reached only when the stream has yielded
an event after a start line whose window has a count of 0. A server that
follows `PROTOCOL.md` section 6 never sends such an event. Writing the arm
takes a deliberate edit that hides behind a case no test can reach, so I
class it (c). A test that would refuse it: a fake server sends an empty
window, then an event, then cuts off, and the test asserts that the query
is resumed after that event. That server breaks the protocol, so this test
may not be worth writing.

### Variants the tests refused (511ad3a)

| # | Wrong implementation | Refused by |
|---|---|---|
| A1 | the start is after `first.seq`, not one below it | `resume_latest::given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window` |
| A2 | the start is two below `first.seq` | the same test |
| A3 | an empty window sends the request again as it was | `resume_latest::given_an_empty_window_cut_off_with_top_up_to_n_then_it_is_not_resumed` |
| A4 | an empty window resumes from `Start::Beginning` | the same test |
| A5 | the original `limit` is kept when no event was yielded | `..._then_the_resume_starts_below_the_window` |
| A6 | no `limit` is sent when no event was yielded | the same test |
| A9 | with neither an event nor a window, the query is not resumed | `resume::given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed`, `resume_opening::given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait` |
| A13 | the window is used only when the query has a `limit`, otherwise the request is resent as it was | `resume_latest::given_an_empty_window_cut_off_with_top_up_to_n_then_it_is_not_resumed` |
| A10 | the window's first sequence takes priority over the last event yielded | did not compile (non-exhaustive match); not counted |

The event-received branch is otherwise unchanged. The existing
`given_fewer_than_n_stored_when_cut_off_with_top_up_to_n_...` and
`given_n_stored_when_cut_off_...` tests fix it to
`since_sequence: last` with `limit` set to what remains. I did not try
the no-window branch with the start kept and `limit` set to
`historical_remaining()`. For every query that reaches that branch, that
form sends the same request as the code, so it is not a wrong
implementation.

## Earlier pass: confirmation at c3af986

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

## Earlier pass: pass at 03274ba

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

Carried over from the pass at 03274ba. These are already `TIDY.md`
"2026-12-18, slice Q2", item 8:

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

New at f5d40c1 (the 511ad3a survivors A7, A8 and A12 are refused by
1fef638 and are no longer listed):

- `reviews/Q2/adversary.md` B6, class (a): in
  `crates/gotoes-client/src/stream/resend.rs` `historical()`, a
  `top_up_to_n` `latest_n` query cut off before its first event can resume
  from `Start::Beginning` when the window's first sequence is 2, not with
  `since_sequence: 1`, without a test failing. Event 1, outside the window,
  is then yielded. Test needed: a row in the table of
  `resume_latest::given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window`:
  `latest(2)`, window 2 to 3, events `[2, 3]`, resume
  `{"since_sequence": 1, "limit": 2}`.
