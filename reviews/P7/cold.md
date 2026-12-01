Commit: 549e393550c83a73246614098a7ae231b85c873f
Verdict: pass

# Cold review of slice P7 (second confirm pass): the store's buffer of recent events

Earlier rounds: 9c801b6, 1c5c8a603d6d2c4c41691e7a04d2ce388714ea31 and 47641e336136608cc7ae2674f048657ba5e2e1b2. Go reference: 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

## What I ran

- `scripts/check full` in a scratch worktree at 549e393, with `CARGO_TARGET_DIR` unset and a timeout. It exited 0 ("full gate passed", 582 tests passed). I have removed the scratch worktree.
- `git diff 47641e3 549e393` changes nothing outside `reviews/` except two files: the one sentence at `MAPPING.md:250`, and one new test in `crates/gotoes-postgres/src/buffer/tests/reader_buffer.rs`.
  - No library code, public item, golden file or generator changed.
  - `LEDGER.md`, `PLAN.md`, `FACTORY.md`, `Cargo.toml` and `Cargo.lock` are unchanged.
- `golden/postgres_buffer.json` is the file I regenerated from Go 9bdd029 in the previous round. That regeneration matched it byte for byte, and it holds 101 scripts and 5,043 steps.

## Earlier findings, checked against 549e393

- **Round at 47641e3, finding 1 (`MAPPING.md:250` gave 45 scripts and 1,407 steps): fixed.** The sentence now says 101 scripts and 5,043 steps. That matches the table and the assertions at `buffer/tests/golden.rs:204-206, 220`.
- **Round at 1c5c8a6, findings 1 to 3: still fixed.** These are the "Sixteen of the nineteen" Go tests at `MAPPING.md:275`, the sweep test comment at `event_buffer.rs:214-215`, and the public items in the section introduction. None of those lines changed.
- **Round at 9c801b6: still fixed.** These are the generator header path, `wrapping_sub` in `prefill` and the `FACTORY.md` sentence. None of those lines changed.

## The new test

`reader_buffer::given_an_entry_at_the_highest_sequence_then_a_read_at_it_finds_nothing_and_one_below_finds_it`

The comment cites `eventBuffer.firstAbove`, which is `sort.Search` for the first entry whose `Seq` is above `seq` (`buffer.go:59-61`). It says `sharedReader.read` starts from it, which is true (`shared_reader_buffer.go:219`).

I checked both reads against the Go code. The floor is 0, so neither position is below it.
- **Read at `i64::MAX`:** `first_above(i64::MAX)` is the number of entries, so the read finds nothing.
- **Read at `i64::MAX - 1`:** `first_above` is 1, so the read finds the entry at `i64::MAX`.

The comment states what the code and Go do.

## Findings

None.

## Observations that do not change the verdict

These remain open for the founder, and `MAPPING.md` states each of them:
- `prefill` with `stopped_early` and no rows.
- The copy in `read`, made under the shared reader's lock.
- `bytes` as `usize`.
