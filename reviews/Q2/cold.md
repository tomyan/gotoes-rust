Commit: 5114f1a749e46ad39cf565590df261f68c2fd1c0
Verdict: pass

Note by the slice's builder, not the reviewer. The push's commit rules refused two unpushed commit kinds, so the commits after 9fda39e were rebuilt with the same trees. 65a0547 (`refactor:`) became 4414301 (`slice(Q2):`), because a refactor commit may not change test files' impl lines. f5d40c1 (`tidy:`) became a9579b2 (`test:`, the three test-file comments) and 5114f1a (`tidy:`, the module header), because a tidy commit may change no test file. abdd175, 511ad3a and 1fef638 became 791d3f4, fc45dc7 and 0c7d7c4. Each new commit's tree equals the old one's (`git diff` is empty), and 5114f1a's tree is f5d40c1's, the tree reviewed here. Line 1 names 5114f1a, and the text below keeps the old hashes.

Fifth confirm pass of the cold review of slice Q2, at f5d40c1. The fourth confirm pass, at 511ad3ab430cfa822273a3f46a87707a7556e68f, failed with findings 7 and 8. Its text follows under "Fourth confirm pass, at 511ad3a". This pass reads `git diff 511ad3a f5d40c1`, which is two commits:
- 1fef638 (test);
- f5d40c1 (tidy).

Neither commit changes library code, a public item or a MAPPING.md row.

Gate: as the coordinator asked, I did not run `scripts/check` this time. The gate runs at push, and other reviewers' test runs were using the machine. I ran `cargo nextest run -p gotoes-client --test client resume_latest` under `timeout`, with CARGO_BUILD_JOBS=2 and my own CARGO_TARGET_DIR. At f5d40c1, 12 tests ran and 12 passed.

## Earlier findings

7. **Fixed.** The three comments now say "query start suite":
   - `crates/gotoes-testkit/src/contract/fault_tests.rs:327`;
   - `crates/gotoes-testkit/src/contract/fault_tests/query_start_tests.rs:1`;
   - `crates/gotoes-testkit/tests/memory_store.rs:48`.

   `git grep "live start suite" -- crates` finds nothing. The module header of `crates/gotoes-testkit/src/contract/query_start.rs` is only rewrapped; the words are the same. MAPPING.md line 1292's heading is slice T21's section title, a history record, left to the lead as before.
8. **Fixed.** `given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window` (`crates/gotoes-client/tests/client/resume_latest.rs:177`) is now a table of three cases:
   - `latest_n` 2, `limit` 4, window 5 to 6: the resume is `{"since_sequence": 4, "limit": 2}`;
   - `latest_n` 5, window 1 to 2: the resume is `{"limit": 5}`, with no `since_sequence`. Five events are read, so the resume tops the window up to n;
   - `latest_n` 5, `limit` 3, window 3 to 5: the resume is `{"since_sequence": 2, "limit": 3}`.

   Each case also checks the first request. These are the values section 6 and the resume row give.

   Mutations, applied one at a time to `crates/gotoes-client/src/stream/resend.rs` in the worktree and reverted:
   - M3, keeping the original `LatestN` start when `first.seq` − 1 is 0: survived at 511ad3a. It is now refused by this test.
   - M4, the larger of `latest_n` and `limit` in place of the smaller: refused by this test, and by the two after-an-event tests at lines 268 and 286.

   Findings 1 to 6 stay fixed: these commits change no file they concern.

## New findings

None. The test's new comment (lines 169-175, above the test) says what the cases check. `count_of` panics only on an option that is not `latest_n`, and every case in the table is one.

## Fourth confirm pass, at 511ad3a

Fourth confirm pass of the cold review of slice Q2, at 511ad3a. The third confirm pass, at c3af98612fe41ad90a0644e6971e601c43e76e07, passed. Its text follows under "Third confirm pass, at c3af986". This pass reads `git diff c3af986 511ad3a`, which is four commits:
- 9fda39e: the `top_up_to_n` resume before the first event;
- 65a0547: the rename of `gotoes::LiveStart` to `gotoes::QueryStart`;
- abdd175 and 511ad3a: records only.

The reference for the resume is `PROTOCOL.md` section 6 at gotoes-meta 2181ce7 (the paragraph that begins "When the window held n events"), `PLAN.md` decisions 90 and 91, and the resume row of MAPPING.md's slice Q2 section.

Gate: I ran `scripts/check full` in the scratch worktree at 511ad3a, with its own CARGO_TARGET_DIR and CARGO_BUILD_JOBS=2.
- The first run exited 1. The test stage was cancelled at its 30 s limit with 2 of 3008 tests still running (the summary line read 29.3 s). At the time, another reviewer's test run was using the same four cores; the load average was about 5.9.
- I ran it again once that run had finished. It exited 0 ("full gate passed"): 3008 tests run, 3008 passed, 0 skipped, test stage 23.0 s.

## The resume (9fda39e)

`crates/gotoes-client/src/stream/resend.rs:148-157`, `Resend::historical`, with `top_up_to_n`, or with no window:
- after an event, the resume is as before;
- before any event, with a window that holds events: `since_sequence` is `first.seq` − 1, or `Start::Beginning` when that is 0, so no `since_sequence` is sent. `latest_n` is replaced by the start. `to_sequence` is as the query had it. `limit` is `historical_remaining()`, which is the smaller of n and the query's `limit` (nothing has been received yet);
- before any event, with an empty window: `Ok(None)`, so it is not resumed;
- with no window (a query without `latest_n`, whose window is not kept, see `historical.rs:88` and the §6 start-line row; or a response cut off before its first start line, so `set_window` was never reached): the request as it was.

This matches the section 6 text and the resume row: "resumes in the same way, with `since_sequence` set to one below the window's `first.seq`; when the window's `count` is 0 it ... is not resumed. A response cut off before its start line, and a query without `latest_n` cut off before its first event line, is resumed by sending the original request again." It also matches decision 91. The default resume (`resumed_within`) is unchanged. The doc comment of `historical` (lines 120-131) is true of the code.

Mutations, applied one at a time in the worktree and reverted, running `resume_latest`:
- M1, starting at `first.seq` in place of `first.seq` − 1: refused by `given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window`.
- M2, resending as it was for an empty window: refused by `given_an_empty_window_cut_off_with_top_up_to_n_then_it_is_not_resumed`.
- M3, keeping the original start (`LatestN`) when `first.seq` − 1 is 0: not refused. All 12 tests pass. This is finding 8.

## The rename (65a0547)

- With moves detected (`-M`), the diff renames files and identifiers, re-sorts import lists and `mod`/`pub use` lines for the new name, and changes doc text that called the trait live-only. Once `LiveStart`/`QueryStart` and `live_start`/`query_start` are replaced by the same placeholder, every other changed line is one of these: a re-sorted import, a line rewrapped, or doc text. No expression, control flow or test assertion changes.
- No public item changes except the names: the trait, its module and the kit's `assert_query_start`. All public surfaces (`public-surface.txt`, `public-items.txt`) agree with the code. The gate's public-surface check passes.
- `git grep -w` finds no `LiveStart`, `live_start` or `assert_live_start` in any `.rs`, `.txt` or `.toml` file, other than these:
  - Go names (`live_start.go`, `live_start_rule_test.go`, `TestLiveStart_*`);
  - the history note at `crates/gotoes/src/query_start.rs:18`.
- In the Markdown files, `LiveStart` is left only in:
  - history records (TIDY.md's earlier sections and its "Finished at" line, PLAN.md decisions 85 and 91);
  - MAPPING.md line 237's "named `LiveStart` until this slice renamed it";
  - `docs/measurements/2026-12-18-latency.md`, a dated record.

  That is as the brief allows. Finding 7 covers the prose name of the suite that the rename leaves behind.

## Records (abdd175, 511ad3a)

PLAN decision 91, GO-FINDINGS 31's Rust bullet, TIDY's slice Q2 items 1 to 5 and the MAPPING rows agree with the code at 511ad3a. MAPPING line 1309 names `assert_query_start`, and line 1288 names it as the suite `assert_all_stores` runs.

## Earlier findings

Findings 1 to 6 stay fixed. The four commits change no code they concern, other than renaming the trait in the PostgreSQL files, which changes no line of logic.

## New findings

7. **The test kit's suite is still called "the live start suite" in three comments.** This is a stale statement left by the rename.
   - The comments:
     - `crates/gotoes-testkit/src/contract/fault_tests.rs:327` ("the live start suite (slice T21)");
     - `crates/gotoes-testkit/src/contract/fault_tests/query_start_tests.rs:1` ("The live start suite's own tests");
     - `crates/gotoes-testkit/tests/memory_store.rs:48` ("the live start suite").
   - The suite is now `assert_query_start`. It has a historical case (`contract/query_start.rs`, `historical`), so "live start" no longer says what it tests.
   - 65a0547's message says "Text that called the trait live-only says it answers for both". These three lines were not changed: each is identical at c3af986 (`git grep "live start suite" c3af986`).
   - Fix: call it the query start suite.
   - The section heading at MAPPING.md line 1292 ("the live start suite (slice T21)") names slice T21's section and is a history record. I leave it to the lead.
8. **No test refuses a wrong `top_up_to_n` resume when `first.seq` is 1.**
   - The arm at `crates/gotoes-client/src/stream/resend.rs:150-152` maps `first.seq` − 1 = 0 to `Start::Beginning` (no `since_sequence`). That is correct by reading.
   - The only test of this arm, `given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window` (`crates/gotoes-client/tests/client/resume_latest.rs:174`), uses `first.seq` 5 only.
   - Mutation M3 replaced the arm with `map_or(self.options.start.clone(), Start::AfterSeq)`. For a window starting at 1, that resends `latest_n` and selects the latest n again. All 12 tests of `resume_latest` still pass.
   - The default-resume test beside it (line 149) runs both `(5, Some(4))` and `(1, None)`. The top-up test should do the same.
   - Its `limit` (4) is above `latest_n` (2), so the smaller-of rule is exercised from one side only on this path. The shared `historical_remaining` is tested from both sides after an event (lines 243 and 261).

## Checked without a finding

- An empty window with `top_up_to_n` reaches the new `Ok(None)` arm, because `historical_remaining` (n − 0) is not 0 there. So the arm is live code, and M2 shows it is tested.
- A window kept from the first response still applies when a resumed response is itself cut off before its first event. Section 6 names the window of the start line the query first received, which is the same window.
- 9fda39e changes the MAPPING resume row only by adding the `top_up_to_n` sentence. It cites decision 91 and gotoes-meta 2181ce7, and drops the "attempt before any event repeats the request" clause, which is no longer true.

## Third confirm pass, at c3af986

Third confirm pass of the cold review of slice Q2, on the merge commit c3af986, which merges origin/main at c6b0e14 (slice S2) into slice-Q2 at 6df7c02. The second confirm pass, at 03274ba072be270ef20f2c107230bd00e8061b80, passed; its text follows under "Second confirm pass, at 03274ba".

## The merge

- `git diff 03274ba c3af986 -- . ':!reviews'` changes `FACTORY.md` (one line), `TIDY.md` and `spec/` only. No file under `crates/`, no `MAPPING.md` row and no file of the gate changes.
- `git diff 6df7c02 c3af986` (the merge against its Q2 parent) has the same file list and line counts as `git diff b68b223 c6b0e14` (main's change since the merge base), and only adds lines. So the merge brings main's change and nothing else.
- `git diff c6b0e14 c3af986 -- TIDY.md` only adds lines: the section "2026-12-17, slice S2" is kept as main has it. The section "2026-12-18, slice Q2" is kept whole, with item 8 and the "Finished at `03274ba`" line from 6df7c02. Both sections are kept, S2's first, in date order.
- The rest of `git diff 03274ba c3af986 -- TIDY.md` is 6df7c02's own change (item 8, the adversary's survivors T2 and T4, and the "Finished at" line), a `docs:` change to TIDY.md only.
- Nothing from Q2 is lost or changed by the merge.

Gate: I ran `scripts/check full` in a scratch worktree at c3af986, with its own CARGO_TARGET_DIR and CARGO_BUILD_JOBS=2. It exited 0 ("full gate passed"): 3007 tests run, 3007 passed, 0 skipped, test stage 23.3 s. I then removed the worktree and its target directory.

## Findings at c3af986

Findings 1 to 6 below stay fixed: the merge changes no file they concern. No new finding.

## Second confirm pass, at 03274ba
Second confirm pass of the cold review of slice Q2. The first confirm pass, at 440909b35c1b6f64765cf9762d804c74091125b5, failed with two new findings (5 and 6). Findings 1 to 4 were confirmed fixed at that commit. This pass reads `git diff 440909b 03274ba -- . ':!reviews'` against findings 5 and 6, and checks that the change adds no new fault. There is no Go reference for the window itself (`GO-FINDINGS.md` 31). The reference is founder decision 90, the approved rows in MAPPING.md for slice Q2, and Go `gotoesdev/gotoes` d9c89c7 (`nextBatch`) for the historical read's batches.

Gate: I ran `scripts/check full` in a scratch worktree at 03274ba, with its own CARGO_TARGET_DIR. It exited 0: 3007 tests run, 3007 passed, 0 skipped, test stage 23.7 s. I then removed the worktree and its target directory.

## Earlier findings

1. **Fixed** (confirmed at 440909b). The change below still selects the latest N at or below the advanced watermark, so the window holds every event the read delivers.
2. **Fixed** (confirmed at 440909b; untouched since).
3. **Fixed** (confirmed at 440909b; untouched since).
4. **Fixed** (confirmed at 440909b). The new fault test `each_delivery_refuses_a_wrong_start` (`crates/gotoes-testkit/src/contract/fault_tests/window_tests.rs`) checks that `StartAboveByOne` fails `MoreThanN` and `NoneStored` on both deliveries. It passes in the gate.
5. **Fixed.** `crates/gotoes-postgres/src/ordered_reader/start.rs:57-60` (`latest_n_start`) now advances only while the watermark is below `to_seq`, when the read has one. That is the same bound as the batch loop (`ordered_reader.rs`, `next_batch`: `if limit > 0 && self.watermark >= limit`) and Go's `nextBatch`.
   - No wait above `to_seq` is left. Within one `advance_watermark`, only the missing sequence directly above the advance's starting point waits (`store/contiguity.rs`, `pass_gaps_below`: `wait = self.watermark == self.from`). The later sequences are filled without waiting, and the advance stops at the first one it cannot fill. So the advance that crosses `to_seq` does not wait on anything above it, and no further advance is made.
   - An advance can move the watermark past `to_seq`. The read still selects nothing above `to_seq`, because `start_below` lowers the query's `to_seq` to the smaller of `to_seq` and the bound (`ordered_reader/live.rs`, `lowered`). Then `end_at_window` bounds the read at the smaller of `to_seq` and the window's last sequence.
   - When the persisted watermark is already at or above `to_seq`, no advance is made. The selection is again bounded by `lowered`.
   - When nothing is visible before `to_seq` is reached, the loop ends at `Ended` as before.
   - The new test `given_an_append_held_above_the_to_seq_then_the_window_does_not_wait_for_it` (`database_tests/read_tests/historical_start_tests.rs`) is the case I probed in the first confirm pass. I ran it under nextest against both versions of `start.rs`:
     - with 440909b's `start.rs`, it fails with `in time: Elapsed(())`;
     - with 03274ba's `start.rs`, it passes.
6. **Fixed.** The PostgreSQL row (MAPPING.md line 239, `impl gotoes::LiveStart for gotoes_postgres::QueryStream<C>`) no longer says "so that no other read is made". It now says what the code does on a historical read: the watermark advances from the persisted one, as the batches do, until nothing more is visible or it reaches `to_seq`, and the latest `n` are selected at or below it. It also says that this departs from Go. The row is still marked `proposed`. TIDY.md "2026-12-18, slice Q2" item 3 says the same and marks the row change for the founder.

## New findings

None.

## Checked without a finding

- `given_a_table_without_a_checkpoint_when_a_latest_n_read_starts_then_it_records_one` (`watermark_read_tests.rs`): this test checks what its comment says. The `LatestN` start sets `anchored` before it advances, so each advance that moves the watermark calls `record_if_anchored` (`ordered_reader.rs`, `advance`).
- The doc comment of `latest_n_start` is true of the code. The comment on `start` ("as its batches would") is also still true, because the batches stop at `to_seq` too.
- The diff adds or changes no public item.
