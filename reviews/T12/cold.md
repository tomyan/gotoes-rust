Commit: fcc11be9ac6c69becf3459e3a10b07db41cabb4e
Verdict: pass

Second confirm pass of the cold review of slice T12, at fcc11be. It covers `git diff 709fa09 fcc11be`. The round at 709fa09 is kept below, as is its summary of the first round.

## Third round (fcc11be)

- **Scope.** `git diff --stat 709fa09 fcc11be` lists `PLAN.md`, `TIDY.md`, `reviews/T12/adversary.md`, `reviews/T12/cold.md` and `reviews/T12/fidelity.md`, and nothing else. No file under `crates/` or `scripts/` changed, nor `MAPPING.md` or `Cargo.lock`. Main's 63c571c changes only `PLAN.md` (2 lines added).
- **Decision 66 agrees with the build.** It approves `wait_timeout` in `gotoes::StoreErrorKind`, paired with the protocol's `wait_timeout` in `ErrorKind::store_error_kind`, so that the store's own wait deadline is answered 408 (decision 55). The code at fcc11be does this:
  - `StoreErrorKind::WaitTimeout` is at `crates/gotoes/src/error/store_error.rs:61`, and its `as_str` is `"wait_timeout"` (line 85).
  - The pairing is at `crates/gotoes-protocol/src/error_body/kind.rs:166`, and its status is `StatusCode::REQUEST_TIMEOUT` (line 183).
  - The server maps the kind to `ErrorKind::WaitTimeout` at `crates/gotoes-server/src/routes/error_body.rs:64`, and at `routes/read.rs:99`.
  - The `MAPPING.md` rows at lines 80, 407, 433, 926 and 941 say the same.
- **The new `TIDY.md` item 7** ("2026-12-06, slice T12") is accurate:
  - `DEADLINE` is 5 s (`gotoes-testkit/src/contract/support.rs:24`) and `CLOSE_WAKE_BOUND` is 1 s (line 34).
  - `lifecycle_close.rs:46` is the timeout on the blocked read.
  - It matches `reviews/T12/adversary.md` K1, whose verdict is `capped` at fcc11be.
- **The `PLAN.md` merge** adds decisions 65 and 66 after 64, with no conflict text left.
- **Gate.** I ran `scripts/check full` at fcc11be. Exit 0, and the log ends `full gate passed` (`/tmp/claude-0/s/315819705380/scratchpad/my-full4.log`).

No findings. The `MAPPING.md` rows still read `proposed` after decision 66. That is the state of every row in the file (607 of them), so this slice should not change it.

## Second round (709fa09)


Confirm pass of the cold review of slice T12. It covers `git diff 5f16a45 709fa09` in full, and `git diff origin/main...709fa09` where the new changes touch it. Go is at d9c89c7.

## First round (5f16a45)

Verdict: pass, with no findings. It left four notes that do not affect the verdict:

1. `StreamRequestError` keeps parts that only its tests read.
2. TK1 items marked settled with no record of a lead decision.
3. The wait row of `MAPPING.md` says "reported to Go".
4. A wrong line citation for `HeldInstant`.

Their state at 709fa09:

- **Note 1.** Recorded for the lead as `TIDY.md` "2026-12-06, slice T12" item 4. The type is unchanged. That is acceptable: decision 52 allows the type to be crate-private.
- **Note 2.** Items 5, 6, 9, 10 and 11 now read "Proposed as settled ... for the lead to record under decision 56". `TIDY.md` "2026-12-06, slice T12" item 5 lists them, and names item 9 as a choice. The merge keeps main's decisions 59 and 62 on items 1 to 4.
- **Note 3.** The row now cites `GO-FINDINGS.md` section 11 (`MAPPING.md:433`). I checked that section: it covers the wait for a sequence below 1, with the same Go citations.
- **Note 4.** The citation is now `fill_tests.rs:27-44`.

## Gate

I ran `scripts/check full` at 709fa09 in this checkout. Exit 0: 2179 tests passed in 25.4 s, and the log ends `full gate passed` (`/tmp/claude-0/s/315819705380/scratchpad/my-full3.log`).

## Commits since 5f16a45

- **d9edf83 `test:` (finding 111(a)).**
  - It changes only `gotoes-testkit/src/contract/faulty_store_tests.rs`, `faulty_stream_tests.rs` and `faulty_tests.rs`. These are `#[cfg(test)]` test files, so the commit touches only tests.
  - `Fault::LiveFromNow` now ends a live stream from the beginning when seq 1 exists. The check `self.fault == Fault::LiveFromNow && ...` comes first, so no other fault makes the extra `event_by_seq` call.
  - `LiveFromNow` has one user: `fault_tests.rs:106`, `refused!` on `lifecycle::delivered_while_started`. That case appends `first` before it opens the stream (`lifecycle.rs:119-121`), so the fault still applies, and `next_is` now fails at once on the ended stream. The test still asserts that the case fails, and it passes in the gate run.
  - The doc comment on `Fault::LiveFromNow` (`faulty_tests.rs:82-86`) says what the code does.
- **3fd0c04 `refactor:` (finding 119).**
  - `STREAM_END_FRAME`, `start_frame` and `error_frame` move from `routes/stream/frames.rs` to `frame.rs` with the same bodies, now `pub(crate)`.
  - `one_line` moves from `routes/one_line.rs` to the crate root, unchanged apart from `pub(super)` becoming `pub(crate)`.
  - `check_filter_limits` moves from `routes/query.rs` to `routes/filter_limits.rs` with the same body.
  - Nothing is added to the public surface: `frame` is a private module.
  - No behaviour changes.
- **719c2fc `test:` (finding 120(a)).** Only files under `gotoes-server/tests/` change. `serve_router` (`tests/support/serve.rs`) is the three removed bodies, line for line.
- **92316bc `refactor:` (finding 122).**
  - `go_types.rs` is renamed `write_types.rs`, and `go_types_tests.rs` is renamed with it, its content unchanged.
  - `go_seq` moves to `error.rs` with the same body.
  - `public-surface.txt` changes only the file name in each line. I checked this by replacing both names with one token: every line then cancels against another.
  - The re-exports from `error.rs` are the same three items.
  - `lifecycle::WAKE` is removed and `CLOSE_WAKE_BOUND` is used in its place, which is the same value.
  - No `go_types` or `lifecycle::WAKE` is left in `crates/`. The one in `TIDY.md` is the finding's own text.
  - No behaviour or public API changes.
- **92c0794 `test:` (finding 121).** It changes only `write_types_tests.rs`, which now takes `crate::fixture_tests::seq`. `TIDY.md`'s claim that `routes/support_tests.rs` re-exports the kit's `seq` holds (`support_tests.rs:25`). No `fn seq(` copy is left outside `gotoes-postgres`, `gotoes-projection`'s one shared support file, `gotoes/tests/support/seq.rs` and the kit's.
- **61f55a4 `docs:` and the merges 324f80f and 709fa09.**
  - The conflicts are resolved in `MAPPING.md` (the wait row: the slice's text with the `GO-FINDINGS.md` citation) and `TIDY.md` (main's decisions on TK1 items 1 to 4, the slice's text on items 5 and 6).
  - The merges change no code.
  - The other `MAPPING.md` rows the slice touches are as approved at e94e802.

## Requirements

Decisions 52, 54 and 55 and TK1 items 5 to 13 are as at 5f16a45 (see the first round). None of the new commits touches the code that meets them.

## Findings

None that changes behaviour, public API or the truth of a statement.

## Notes (do not affect the verdict)

1. **A commit subject says more than the commit does.** 719c2fc's subject says the integration tests "share one server on a loopback port". They share one helper: each test still starts its own server. The body describes it correctly. This is commit history only, so nothing in the tree is wrong.
2. **A blank line splits an import group** (`gotoes-server/tests/{errors,reads,stream}/support.rs`). In each file, 719c2fc put a blank line between `use gotoes_client::Client;` and `use gotoes_memorystore::...`, which divides one group of external imports into two. The gate accepts it.
