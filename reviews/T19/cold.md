Commit: 65afcb45c8d09ca9bad2f83b76eda48da8060218
Verdict: fail

Cold review of slice T19, diff 2cc97bc..65afcb4 (commits d12bfb3, 7351eca
`test:`; 65afcb4 `docs:`). Go reference: /home/user/gotoes at d9c89c7.

## What was checked

- `scripts/check full` at 65afcb4: exit 0 ("full gate passed"). Other
  reviewers' runs were on the machine at the same time.
- No public item, no library code and no `MAPPING.md` row changed. The
  test commits touch only `*_tests.rs` / `tests.rs` files in
  `gotoes-postgres` and `gotoes-testkit`. The `docs:` commit touches only
  `TIDY.md` and `docs/measurements/`. `gotoes-bench` is unchanged.
- Each of the seven diffs in `reviews/T18/adversary.md`'s appendix (M2,
  M3b, K1, K6, K3, K4, N1) was applied to 65afcb4 in a scratch worktree.
  The new or changed test fails for each: M2 at `listener_tests.rs:213`
  ("no wake after a refused attempt"); M3b at `:207` ("no wake at the
  loss"); K1 and K6 at `fault_tests.rs:414`; K3 at `:476` (took 2.1 s);
  K4 at `:450` (took 8.1 s); N1 panics in `next_within.rs:89`. Unmutated,
  all pass.
- Flakiness: run alone, 15 runs of `listener_tests` all passed, and 15 runs
  of `next_within` + `fault_tests::streamed*` all passed. The new listener
  test is sound. `ManualClock` does not move by itself, so the loss asks for
  exactly 10 s, and the refused attempt's back-off asks for 10 s again.
  `notify_one` leaves a permit behind, so an early wake is seen by
  `not_woken`. The LISTEN reply comes before the wake, so `listening == 1`
  holds when the wake is seen. The N1 test's `DueAt` registers no waker.
  It depends on the deadline's own timer to be polled again, and that is
  what it means to test: the item is ready at that instant.
- lib/pq v1.10.9 `notify.go:803-833`: `Notify <- nil` is sent after
  `connect()`, which resyncs the LISTENs. This matches the new test's
  comment.
- The report's tables were checked against `bench/summarise` on both
  `.jsonl` files. Section 1 matches, and so do the section 4 table and its
  beyond-the-noise columns, section 5's figures and H3's figures for
  comparison. The order claim (Go runs 15 memory cases before PostgreSQL,
  Rust 12) holds in the raw lines. Go's 0.7 ms / 0.05 ms planning figure is
  in `postgresstore/append_statement_cache.go:20-22`.

## Findings

1. `docs/measurements/2026-12-10-batch-append.md:75`: "Every append through
   the store is four to five times faster than in the default run, for both
   harnesses." The raw lines contradict this. `bench/summarise` on the two
   files, embedded PostgreSQL medians, default then naptime 1 s:
   - append-1: Go 0.656 then 0.633 ms, Rust 0.515 then 0.506 ms. This is
     unchanged.
   - append-10: Go 2.60 then 0.885 ms, Rust 2.52 then 0.882 ms. This is
     about 2.9 times faster.
   - append-100: Go 13.95 then 3.72 ms (3.7 times), Rust 17.59 then
     3.62 ms (4.9 times).

   Only append-100 is about four to five times faster. The sentence is
   false for append-1 and append-10.

2. `docs/measurements/2026-12-10-batch-append.md:61`: "A batch of 1 or 10
   has a plan that uses the index, and does not show it." The data does not
   support this for 10, and the report gives no evidence for it.
   - In both harnesses the append-10 median falls by about two-thirds when
     the table is analysed promptly: Go 2.60 to 0.885 ms, Rust 2.52 to
     0.882 ms. The p90 also falls: Go 3.93 to 2.00 ms, Rust 3.80 to
     2.16 ms. So append-10 does show the autovacuum effect.
   - The only plans the report shows come from `auto_explain` with a 20 ms
     threshold. That threshold would log no append-10 statement, so no
     append-10 plan was seen.

   Either show the plan of the 10-event statement, or correct the
   sentence. It is part of the causal account the recommendation rests on.

3. `docs/measurements/2026-12-10-batch-append.md:50`: "The plan of the
   thousandth, about halfway through the Rust run, on a table of about
   100 000 rows". Only statements over 20 ms were logged, and the median was
   22.5 ms with times growing with the table. The logged statements are
   therefore roughly the later half of each run: 2076 logged across two runs
   of 2100. On that reading, the thousandth logged statement falls near the
   end of the Rust run, on about 200 000 rows, not halfway. The log was not
   kept, so this cannot be checked from the repository. State how the
   position was found, or correct it. (Low: the plan's shape does not
   depend on it.)

4. `TIDY.md:1321` (T19 item 3): "22.5 ms median over 2100 appends with
   autovacuum off". The harness's median is over its 2000 counted appends.
   The other 100 are warm-up calls and are not counted (report line 18
   says so). (Low.)

5. `crates/gotoes-postgres/src/database_tests/listener_tests.rs:190-191`:
   "each check that none has come polls `notified()` once". `not_woken`
   (lines 144-148) does not poll once. It waits up to 100 ms on
   `notified()`, as its own doc comment says. The two comments disagree;
   the one at 190-191 is wrong. (Low, wording.)

6. `crates/gotoes-testkit/src/contract/fault_tests.rs:453-455`:
   "Chosen: a join that waited half as long again (3 s) would pass it."
   A 3 s join gives at least 2 s + 3 s = 5 s, which `took < 5 s` refuses.
   In a test's comment, "pass" reads as "pass the test", which is the
   opposite of what happens. "Would go past it" or "would be refused" says
   what is meant. (Low, wording.)

## Not findings, noted

- The `test:` commit messages name no Go commit. They port no Go
  behaviour: the listener test's comment cites lib/pq, the others are "Not
  in Go". The commit check passed.
- `TIDY.md` T19 item 2 leaves L4, M5, L6, S4, T1, S6, K5 and S10, and says
  why for each. Each still stands under "2026-12-10, slice T18" item 7. The
  T18 and H3 entries marked Done match what the commits did.

Findings 1 and 2 are statements in the report that the raw lines
contradict, or that the report gives no evidence for. Under the review's
rule (a finding that changes the truth of a statement), the verdict is
fail.
