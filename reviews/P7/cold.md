Commit: 47641e336136608cc7ae2674f048657ba5e2e1b2
Verdict: fail

# Cold review of slice P7 (confirm pass): the store's buffer of recent events

Earlier round: 1c5c8a603d6d2c4c41691e7a04d2ce388714ea31. Go reference: 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

My three findings are fixed. The adversary's fixes leave the library code unchanged and the table matches Go. The verdict is `fail` on one statement that this commit has made untrue: the counts in the introduction to the `MAPPING.md` section. It is a one-line edit.

## What I ran

- `scripts/check full` in a scratch worktree at 47641e3, with `CARGO_TARGET_DIR` unset and a timeout: exit 0, "full gate passed", 581 tests passed.
- Regenerated `golden/postgres_buffer.json` with the commands in the generator's header, in a scratch Go worktree at 9bdd029 with `DATABASE_URL` unset. Both scratch worktrees are removed.
  - `cmp` finds no difference from the committed file.
  - It holds 101 scripts and 5,043 steps, as `buffer/tests/golden.rs` asserts.
  - Compared with 1c5c8a6, the file only gains lines and loses none. This confirms the commit message's claim that the generator's new payload remainder changes no output for sequences of 0 and above. The Rust helper (`buffer/tests.rs:21`, `rem_euclid(26)`) computes the same remainder for negative sequences.
- `git diff 1c5c8a6 47641e3` over `buffer.rs`, `event_buffer.rs`, `reader_buffer.rs`, `stats.rs`, `lib.rs` and `public-items.txt` is empty, so no library code and no public item changed.

## Earlier findings, checked against 47641e3

1. **`MAPPING.md:275`, the count of Go tests.** Fixed. It now says "Sixteen of the nineteen", which is true: at 9bdd029 the seven files hold 19 test functions, and the 16 that are not `TestBufferCost_*` are each named in a Rust test comment.
2. **`event_buffer.rs:214-215`, the sweep test's comment.** Fixed. The comment now gives Go's 3,200 rows of 64 KiB (`buffer_bound_sweep_test.go:20-21`) and says the Rust test adds the same 200 MiB as 200 rows of 1 MiB.
3. **`MAPPING.md:250`, what is public.** Fixed. The section introduction now says `BufferStats` is public in both languages and that Go also exports `DefaultBufferBytes`, whose row says why it stays internal here. The rest of what the section maps is unexported in Go too, so the sentence is true.

## New statements and tests read

- `erasure::given_cover_during_a_read_then_the_erasures_before_and_after_it_keep_their_rows_out`: its comment says `cover` sets only the watermark and the erasures last until `endRead`. That is true of `shared_reader_buffer.go:166-170` and `buffer_erase.go:76-81`.
- `prefill::given_entries_held_and_a_floor_above_zero_then_a_prefill_of_every_row_keeps_both`: Go sets the floor only when `stoppedEarly` (`shared_reader_buffer.go:119-121`) and adds the rows to the entries held. True.
- `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`: `evictToBound` assigns the floor without comparing it (`buffer.go:51`). True. I worked through the expected values by hand.
- `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`: Go uses `int64` arithmetic with no clamp. True. I worked through the expected floor of -6, the entries -5 and -3, and the three reads by hand.
- The generator's `genWideRandomScript` comment describes what its code does: prefill at any point, `cover` inside a read, starts that wrap near `math.MinInt64`, and every row above those before it except a prefill on an empty buffer. `genWideRandomScripts` is appended after the existing scripts, and the unchanged earlier lines of the table confirm that.

## Finding

### 1. `MAPPING.md:250` still gives the old size of the golden table (truth of a statement)

    drives Go's `sharedReader` and `eventBuffer` through 45 scripts of operations and records the stats, the floor and every read after each of 1,407 steps

At 47641e3 the generator writes 101 scripts and 5,043 steps:

- `golden/postgres_buffer.json` holds 101 scripts and 5,043 steps, which I counted and also regenerated from Go.
- `buffer/tests/golden.rs:204-206, 220` asserts `101` and `5043`.
- The commit message gives the same numbers.

This commit added the 56 scripts and edited the same sentence, but did not change the counts. They should read 101 scripts and 5,043 steps.

## Observations that do not change the verdict

- The sweep test's comment says that 200 rows of 1 MiB reach the bound "the same way". Both row sizes divide the 64 MiB bound exactly, so the buffer fills to exactly the bound in either case. The comment makes no claim beyond that.
- Still open for the founder, and stated in `MAPPING.md`:
  - `prefill` with `stopped_early` and no rows;
  - the copy in `read` being made under the shared reader's lock;
  - `bytes` as `usize`.
