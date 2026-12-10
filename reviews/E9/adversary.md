Commit: 240a1dd29f0493119cc481618c6d3639241096da
Verdict: capped

# Test adversary review, slice E9, round 2 (the last)

Base c3e09e3. Round 1 reviewed 19c4c6b; this round reviews 240a1dd. Since
19c4c6b: 9933ec1 commits the round-1 report, 4631d03 adds
`reader_step_tests::given_rows_below_a_held_sequence_when_the_reader_advances_then_it_takes_them_before_it_waits`,
and 240a1dd records TIDY "2026-12-10, slice E9" items 7 and 8.

Method as in round 1: a new worktree at 240a1dd under the scratch directory,
with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. Each variant ran
against the whole `gotoes-postgres` test set (`cargo nextest run -p
gotoes-postgres --no-fail-fast`, under `timeout`). At 240a1dd, unchanged,
all 945 tests pass.

## Round 1's survivors: now refused

| ID | Wrong implementation | Refused by |
|----|----------------------|------------|
| P1b | `advance_to_tip` returns without taking rows when the advance stopped below a held sequence | `reader_step_tests::given_rows_below_a_held_sequence_when_the_reader_advances_then_it_takes_them_before_it_waits` (944 passed, that one failed) |
| P1 | `advance_to_tip` skips `take_rows` while `unfilled` is set, and loops on the same advance | the same test (944 passed, that one failed) |

## Variants that passed: class (a)

The new test checks the buffer and the watermark after a partial advance.
It does not check that the streams already waiting are woken when the rows
are taken. The ported live case never reaches a partial advance (round 1,
P1b). So the store can take the rows and leave every waiting stream asleep
until the held sequence ends.

### P1c: no wake after an advance that stopped below a held sequence

```diff
--- a/crates/gotoes-postgres/src/store/reader.rs
+++ b/crates/gotoes-postgres/src/store/reader.rs
@@ advance_to_tip
             if reached > from {
-                self.take_rows(reader, from, reached).await?;
+                self.take_rows(reader, from, reached, advanced.advance.unfilled.is_none()).await?;
             }
@@ take_rows
-    async fn take_rows(&self, reader: &SharedReader, from: i64, to: i64) -> Result<(), ReadError> {
+    async fn take_rows(&self, reader: &SharedReader, from: i64, to: i64, wake: bool) -> Result<(), ReadError> {
         reader.begin_read();
         let taken = self.take_rows_read(reader, from, to).await;
         reader.end_read();
-        reader.wake_streams();
+        if wake {
+            reader.wake_streams();
+        }
         taken
```

Result: all 945 tests pass.

### P1e: wake the streams once, when `advance_to_tip` returns

```diff
--- a/crates/gotoes-postgres/src/store/reader.rs
+++ b/crates/gotoes-postgres/src/store/reader.rs
@@ take_rows
         reader.end_read();
-        reader.wake_streams();
         taken
@@ advance_to_tip
     pub(crate) async fn advance_to_tip(&self, reader: &SharedReader) -> Result<(), AdvanceFailure> {
+        let mut took = false;
+        let outcome = self.advance_to_tip_inner(reader, &mut took).await;
+        if took {
+            reader.wake_streams();
+        }
+        outcome
+    }
+
+    async fn advance_to_tip_inner(&self, reader: &SharedReader, took: &mut bool) -> Result<(), AdvanceFailure> {
         loop {
             ...
             if reached > from {
+                *took = true;
                 self.take_rows(reader, from, reached).await?;
             }
```

Result: all 945 tests pass. `given_appends_and_a_hole_when_advanced_...`
looks at the wake only after `advance_to_tip` has returned, so it accepts a
wake that comes at the end.

Class (a) for both. Waking once per catch-up and not once per page reads as
a reasonable tidy-up (P1e), and so does waking only after a complete
advance (P1c). Neither singles out an input. In both, a live stream that is
already waiting gets no event below a held sequence until that transaction
ends, in the same application state as round 1's P1b: a burst of appends, a
missed notification, or a reconnecting listener, with a slow transaction
among the commits. A stream opened after the take reads the buffer
directly, so only streams that are already waiting are hit.

Test that refuses both (written and run in the scratch worktree only): a live case
in `live_tests/ordering_tests.rs`. It is round 1's test 1 with the stream
opened, and confirmed quiet, before the rows are written:

```rust
let table = LiveTable::started().await;
let mut stream = table.stream(Vec::new(), Start::Beginning).await;
assert!(quiet(&mut stream).await, "nothing yet");
// one open transaction inserts "first" and "second" (as read_tests::hold does)
let held = hold(&table.table, "held", "delivery-1").await;
let later = table.append("later").await;
// commit the first transaction: one advance meets 1, 2 committed, 3 held, 4 committed
// then: first (1) and second (2) each within WINDOW; quiet; held.commit();
// held; later
```

On 240a1dd unchanged it passed five runs out of five. On P1c it failed three
runs out of three, and on P1e it failed. It also refuses P1 and P1b. A
reader-step alternative: in the new step test, take
`reader.subscribe()` (with `borrow_and_update`) before the advance, and
require `has_changed()` inside the 1 s check, while the hold is still open.

## Other variants tried this round

| ID | Wrong implementation | Refused by |
|----|----------------------|------------|
| P1d | `take_rows` does not wake; `advance_to_tip` wakes before each of its returns | `reader_step_tests::given_an_empty_table_when_proven_and_advanced_then_nothing_moves_and_no_stream_is_woken`, `reader_step_tests::given_a_proven_table_when_more_rows_come_then_the_next_proof_goes_on_from_the_watermark` |

The round-1 table of refused variants (W1, W2, T1+T2, R1, G1, LA1, SN1,
PG1, CU1, SF1, SF2) was not run again. No library code and no test they
depend on changed since 19c4c6b.

## Class (c) and fixture variants that passed

These are unchanged from round 1 and recorded in TIDY "2026-12-10, slice E9"
item 8. None of them fails the slice.

- RC1: `RunningClock::now` without the real time. It hides nothing: the
  store's wall time is then exactly the suite's clock.
- RC2 and RC3: `RunningClock::instant` and `sleep_until` do not follow moves
  of the suite's clock. No case run on the store moves the suite's clock to
  end a store wait, so no result depends on them. A unit test of
  `RunningClock` would refuse them.
- SF3: the served lookup returns the newest store, whatever the client's
  base URL. It behaves the same while each case makes one store.
- SF4: earlier servers keep accepting connections. This is a resource
  property of the fixture, not a check of the store.
- SF5: `Served::caught_up` and `Served::buffer` are never called.

## Entries for TIDY.md

- `reviews/E9/adversary.md`, P1c, class (a): the reader does not wake the
  waiting streams after an advance that stopped below a held sequence. Test
  needed: a live case in `live_tests/ordering_tests.rs` whose stream is
  open and waiting before one advance meets two committed rows, a held
  sequence and a committed row above it (the rows below inserted in one
  transaction committed after `later`). The stream must deliver both rows
  within `WINDOW` while the hold is open. Or: the new reader-step test also
  requires `has_changed()` on a subscription taken before the advance,
  while the hold is open.
- `reviews/E9/adversary.md`, P1e, class (a): the reader wakes the streams
  once, when `advance_to_tip` returns, not after each range it takes. The
  same test refuses it.
