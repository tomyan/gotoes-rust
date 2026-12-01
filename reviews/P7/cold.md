Commit: 1c5c8a603d6d2c4c41691e7a04d2ce388714ea31
Verdict: fail

# Cold review of slice P7 (second round): the store's buffer of recent events

Base ef601ae5b80f4ffe193d01887e2636ffbbd5acc1 (slice P5's reviewed head). Go reference 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514; the seven Go files the slice ports (`buffer.go`, `buffer_stats.go`, `shared_reader_buffer.go`, `buffer_erase.go`, `config.go`, `shared_reader.go`) are byte for byte the same at the Go checkout's head and at 9bdd029.

The code does what Go does, and every finding of the first round is fixed. The verdict is `fail` on two statements that are untrue: a count in `MAPPING.md` and a figure in a test comment, both added by the fix commit. Neither changes behaviour; each is a one-line edit.

## What I ran

- `scripts/check full` with `CARGO_TARGET_DIR` unset: exit 0, "full gate passed", 577 tests passed.
- Regenerated `golden/postgres_buffer.json` with the commands in the header of `golden/gen/postgres_buffer_gen_test.go.txt`. I used a scratch Go worktree at 9bdd029, with `DATABASE_URL` unset, and removed the worktree afterwards. The output matches the committed file byte for byte (`cmp`). It holds 45 scripts and 1,407 steps, the numbers `MAPPING.md`, the commit message and `buffer/tests/golden.rs` give.
- Applied four wrong implementations in a scratch Rust worktree, one at a time, and ran the buffer tests:
  - the adversary's class (a) `prefill` that sets the floor whether or not the read stopped early;
  - `take` that never lowers the watermark (its finding 2);
  - `begin_read` that clears the erasures (finding 8);
  - an erased sequence that keeps out only one row (finding 9).
  
  A new unit test and the golden test refuse each of them.

## Earlier findings, checked against this commit

1. The generator's header named `buffer/golden_tests.rs`. Fixed: it now names `crates/gotoes-postgres/src/buffer/tests/golden.rs`, which exists. The comment produces no generated output, so the golden file is unaffected.
2. `prefill` computed `seq - 1`, which panics with overflow checks on, where Go wraps. Fixed: `reader_buffer.rs:101` uses `wrapping_sub(1)`, as Go's `int64` subtraction wraps (`shared_reader_buffer.go:120`). The `MAPPING.md` row and the doc comment say so. `prefill::given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest` and the golden script "prefill that stopped early at the lowest sequence" (Go output) check it.
3. `FACTORY.md` named one hand-written table. Fixed: main's general sentence (`FACTORY.md:121`) now covers every table written by a `golden/gen/*_gen_test.go.txt`, and `LEDGER.md` names 9bdd029 for this one, as that sentence requires.
4. The earlier observation that `buffer.rs` described the shared reader as if it existed is fixed (`buffer.rs:3-4`, future tense). The copy that `read` makes under the lock, and the `stopped_early` pair with no rows, are now stated in their `MAPPING.md` rows and left to the founder.

## What I read against Go

I read every statement of `event_buffer.rs`, `reader_buffer.rs` and `stats.rs` against `buffer.go:38-87`, `buffer_stats.go`, `buffer_erase.go:51-90` and `shared_reader_buffer.go:110-126, 156-170, 210-235`. Eviction, `first_above`, `drop_erased`, the stats, `begin_read`/`end_read`, `take`, `cover`, `prefill`, `read` (floor test, search from `first_above`, `queued` in each case) and `stats` all match. I found no behaviour that differs and no failure that is swallowed. There is no wait, and no `#[allow]`. The one `#[expect(dead_code)]` (`lib.rs`, on `mod buffer`) has a reason that holds: outside the tests, nothing uses the module except `BufferStats`.

The public surface is `BufferStats` alone (`public-items.txt`, `lib.rs` `pub use buffer::stats::BufferStats`). Its fields, types and derives are those of its `MAPPING.md` row. Every other item is `pub(crate)` or narrower and matches its row.

Other slices: the diff from the base touches only P7's files. These are the buffer module and its tests, `tests/buffer_stats_api.rs`, the generator and table, `public-items.txt`, `public-surface.txt` and `lib.rs`. The shared files changed are one `LEDGER.md` row, the P7 section of `MAPPING.md`, the P7 line of `PLAN.md`, and the first round's reports. `FACTORY.md`, `Cargo.toml` and `Cargo.lock` are unchanged.

## Findings

### 1. `MAPPING.md:275` gives the wrong number of Go tests and of tests named (truth of a statement)

    Fourteen of the seventeen assert something about what the buffer holds; for each of those a test under `buffer/tests/` checks that part on the buffer alone and names the Go test in a comment. The three `TestBufferCost_*` tests ...

At 9bdd029 the seven files hold 19 test functions. I listed them with `git show 9bdd029:postgresstore/<file>.go | grep '^func Test'`:

| File | Test functions |
|---|---|
| `buffer_bound_test.go` | 4 |
| `buffer_bound_sweep_test.go` | 1 |
| `buffer_cost_test.go` | 3 |
| `buffer_erase_test.go` | 2 |
| `buffer_prefill_test.go` | 4 |
| `buffer_queued_count_test.go` | 3 |
| `buffer_stats_test.go` | 2 |

Leaving out the three `TestBufferCost_*` tests leaves 16, and a comment under `buffer/tests/` or in `tests/buffer_stats_api.rs` names each of those 16 (I grepped for every name). The figures should be "Sixteen of the nineteen". The first round's fidelity report (`reviews/P7/fidelity.md:15`) and the handover also say seventeen.

### 2. `crates/gotoes-postgres/src/buffer/tests/event_buffer.rs:214` misstates the Go test it names (truth of a statement)

    // The buffer's part, with the test's 200 rows of 1 MiB.

Go's `TestBufferBound_GivenTwoHundredMegabytesAppended_ThenBytesNeverExceedTheDefaultBound` (`buffer_bound_sweep_test.go:20-21, 45`) appends `sweepRunBytes / sweepPayloadBytes` rows: `200 << 20` bytes in rows of `64 << 10`, which is 3,200 rows of 64 KiB. The Rust test adds 200 rows of 1 MiB. That is the same total, and the test still checks the bound after each add. Only the comment's claim that this is "the test's" row size is untrue. Either the comment says the rows differ from Go's, or the test uses 3,200 rows of 64 KiB.

### 3. `MAPPING.md:250` says everything is internal in Go except `BufferStats` (truth of a statement)

    Everything is internal in both languages (`pub(crate)` here, under the module `buffer`) except `BufferStats`.

Go exports `DefaultBufferBytes` (`config.go`, used as `postgresstore.DefaultBufferBytes` in `buffer_bound_sweep_test.go:28`). The row three lines below says "`postgresstore.DefaultBufferBytes` (exported)". The sentence was already there in the first round; I report it now because it contradicts its own table.

## Observations that do not change the verdict

- The commit message says "FACTORY.md lists golden/postgres_buffer.json among the files scripts/gen-golden does not write". On this commit `FACTORY.md` is unchanged and names no table. Main's general sentence covers the file, as the context of the copy onto main explains. The message describes the shared branch's commit, not this one.
- The public-surface test is `tests/buffer_stats_api.rs`, not the `tests/public_api.rs` that the first round's report names. The handover gives the reason: P9 added `tests/public_api.rs`.
- Still open for the founder, and stated in `MAPPING.md`:
  - `prefill` with `stopped_early` and no rows leaves the floor as it is;
  - the copy in `read` will be made under the shared reader's lock;
  - `bytes` is `usize`.
