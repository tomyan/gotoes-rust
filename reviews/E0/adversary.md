Commit: 1e0d8efe10f69c6d4586d82ec72f73982942c6b7
Verdict: pass

# Slice E0: test adversary, round 2

## Round 2: the amended docs commit

The `docs:` commit `ae04794` was amended to `1e0d8ef`, on the same parent `d2d5384`. `git diff ae04794 1e0d8ef` touches only `LEDGER.md` (the three `d9c89c7` rows reworded: the E5 entry's live-start detail, the slices named, `AwaitReaderCaughtUp`'s callers) and `PLAN.md` (the status line, the simple-query note naming `batch_execute`, and the PostgreSQL-test note marked as proposed and not settled). It changes no file under `crates/`, no reference table under `golden/`, no script and no `.config` file. `git diff --stat d2d5384 1e0d8ef` shows the same two files. The round-1 findings below therefore hold unchanged at `1e0d8ef`.

## Round 1 findings (carried forward)


Base `origin/main` (97b2588). Slice commits `d2d5384` (`golden/SOURCE`, `LEDGER.md`, `PLAN.md`) and `ae04794` (`PLAN.md` only). Go reference moves from `9bdd029` to `d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9`.

## No library code to attack

The slice changes no file under `crates/` and no reference table. No wrong implementation can be written against behaviour it adds, because it adds none. No attempts were made, and none passed.

## Does anything read `golden/SOURCE` in a way the move weakens?

No. The only reader is `scripts/gen-golden`, which writes the file and does not read it. The other mentions are comments: `crates/gotoes-postgres/src/schema_check/golden_tests.rs` line 3 and the headers of the `golden/gen/*_gen_test.go.txt` generators. No Rust test, `scripts/check` step, hook or `.config` file opens `golden/SOURCE`. `scripts/lib.sh` counts `golden/*` as test files. That only decides which commit types may touch the file, and the change is in the `slice(E0)` commit, where that is allowed. The `docs:` commit (`ae04794`, amended to `1e0d8ef`) touches only `PLAN.md` and `LEDGER.md`.

## Was any reference table left stale?

No. I worked in a copy of the clean d9c89c7 checkout (with `origin/main` set to d9c89c7) and a detached worktree of `ae04794`, both under the scratchpad:

- `scripts/gen-golden` wrote all 11 tables from `golden/gen/main.go`. They match the committed tables byte for byte, and `golden/SOURCE` is unchanged.
- I ran all 10 hand-run generators (`golden/gen/*_gen_test.go.txt`) with the commands in their headers and `DATABASE_URL` unset. Each one passed. Nine tables match byte for byte: `postgres_append`, `postgres_buffer`, `postgres_erasure`, `postgres_names`, `postgres_query`, `postgres_reader_error`, `postgres_schema_check`, `read_filters` and `sse_internal`.
- `postgres_records.json` differs, but only in the 38 `gap_markers` cases of kind "direct row" or "direct message". Their header says these hold the clock and a fresh ULID, so they differ on every run. In those cases the fields `now` and `ulid` differ, and so do `id`, `created`, `data` and `message`. With the ULID and the timestamps normalised, those four fields match. No other path in the file differs. With the regenerated file in place, `cargo nextest run` (with a timeout) passed all 660 tests. I then restored the committed file.

I also read the Go diff between the two commits (`git diff 9bdd029 d9c89c7`, 30 files) for changes a generator might miss:

- The generators call only Go functions that are unchanged. `loadPersistedWatermark`, whose last lines `postgres_records` copies, is unchanged; the commit only adds `cachedPersistedWatermark` after it. The changes in `shared_reader_buffer.go` and `watermark_checkpoint.go` replace a locked read with a call to `cachedPersistedWatermark`. `postgres_buffer` covers parts of `shared_reader_buffer.go`, but this change does not alter what they do.
- The behaviour that did change is new: the live-start bound (`live_start.go`), `from_now.go` and the reconnect's `withTip` were removed, and there are new contract cases. The Rust tree has no port of any of it. Searching `crates/` for `from_now`, `with_tip`, `highest_visible`, `live_start` and `start_position` finds only the `QueryOptions` fields. `internal/store` and `internal/event` are unchanged in Go, so those fields' validation is unaffected. `LEDGER.md` lists the three changes for slices E5, E4 and A8.

## Class (c) variants that passed

None.

## Note (not a finding of this slice)

Only `golden/SOURCE`, `PLAN.md` and `LEDGER.md` record the Go commit, and nothing checks the hand-run tables against it (TIDY.md entry 13). So "every table regenerated unchanged" is a claim that a reviewer has to check by hand. I checked it above, and it holds at d9c89c7.
