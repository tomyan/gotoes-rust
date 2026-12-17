Commit: d9f47b2f43440ae5064ec497c5948af757acf1fb
Verdict: pass

## The merge at d9f47b2

d9f47b2 merges origin/main (decision 87) into slice-T21. Compared with
46d11b6, the commit reviewed below, `git diff 46d11b6 d9f47b2 -- .
':!reviews'` changes only two files:
- `PLAN.md` gains decision 87;
- `TIDY.md` gains "2026-12-17, slice T21" items 3 and 4: the adversary's
  survivors, and this review's note on `serve.rs:3`.

`git diff --quiet 46d11b6 d9f47b2 -- crates Cargo.toml Cargo.lock scripts
MAPPING.md` reports no change, so the code and rows reviewed at 46d11b6 are
unchanged. I did not rebuild: the full gate run at 46d11b6, below, applies
to d9f47b2. Item 4 records the `serve.rs` line note, which is accurate:
`serve.rs:3` is 115 columns. Item 3 lists tests to add later and changes no
code.

The review at 46d11b6 follows.

Confirm pass of slice T21. The first pass, at 7f03090, failed on three
findings. This pass covers `git diff 7f03090 46d11b6`:
- 1f7985e, which changes `MAPPING.md` and `TIDY.md`;
- 46d11b6, which fixes `serve.rs` and adds the other reviewers' changes to
  the kit.

## Gate

`scripts/check full` passed (exit 0) in a scratch worktree with its own
target directory and `CARGO_BUILD_JOBS=2`. Its test stage ran 2840 tests,
all passed, in 27.1 s, with one marked slow: the new
`from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`,
which waits out the suite's 5 s deadline. The machine was shared with
other reviewers. See the note on the test budget below.

## Earlier findings

1. **`serve.rs` named the shutdown suite as a user (resolved).**
   `crates/gotoes-server/tests/support/serve.rs:1-4` now names the three
   `gotoes-server` integration crates, `gotoes-client`'s contract suites
   and `gotoes-postgres`'s served suites. Those are the files that include
   it.
2. **`TIDY.md` entry 8 overstated what was removed (resolved).**
   `TIDY.md:1471` now lists the memory store's and PostgreSQL's removed
   cases, and says which were kept: the memory store's historical read,
   and PostgreSQL's not-started case, which shares a test with the
   closed-store case. This matches the code and commit 9d23903.
3. **`ForwardingStore`'s bound was not in its row (resolved).** The row in
   `MAPPING.md` now gives `gotoes_testkit::ForwardingStore<S: EventStore>`
   and says that each impl carries the type's bound, and why: a field holds
   `S::Error`. This matches `crates/gotoes-testkit/src/forwarding.rs:64`,
   `:206` and `:213`.

## The new changes in 46d11b6

- **`with_two` waits for the reader** (`contract/live_start.rs`). It now
  awaits `caught_up(factory, &store)` after its two appends. This is the
  existing `StoreFactory::caught_up`, bounded at 5 s by
  `support::caught_up`. PostgreSQL's removed test waited for the reader in
  the same way. The `assert_live_start` row in `MAPPING.md` now says the
  store's reader has caught up, so the row and the code agree.
- **New faults** (`faulty_tests.rs`, `faulty_stream_tests.rs`,
  `faulty_store_tests.rs`): `StartAtMostTwo`, `StartByTimeAtOne`,
  `NotStartedRetold`, `NotSupportedRetold`, `StartAlwaysRefused`,
  `StartNeverReturns` and `RefusalEndsStream`.
  - Each changes only what its doc comment says.
  - `starting_at` records the query's start. Only `StartByTimeAtOne`
    reads it.
  - `retold` changes only the error's fault to `ErrorTextReplaced`.
  - The faults that apply when a store starts or refuses are guarded by
    the error's kind.
  - Each new `refused!` test names the case that checks the fault.
    `live_start_runs_each_case` checks that each of the suite's five
    cases is named in its failure.
- **The never-started deadline test.** It checks the failure text "no
  start reported within 5s" and an 8 s bound. The constant's comment
  explains the bound: above the 5 s deadline, below nextest's 10 s stop.
  It is true.
- **New forwarding tests:**
  - every method is recorded before its future is polled;
  - a held query reaches the store only after its hold, and then reports
    the start that includes the event appended while it was held;
  - `called_within` fails at its own deadline, within a 2 s bound.

  These test what the rows of `with_hold`, `calls` and `called_within`
  say.

No new public item and no change to library behaviour. All of 46d11b6's
changes to `crates/` are test code: the kit's `#[cfg(test)]` modules, plus
the one doc comment in `serve.rs`.

## Notes, not findings

- `crates/gotoes-server/tests/support/serve.rs:3` is now 115 characters
  wide. The rest of the paragraph wraps at about 75. This is the
  half-reflowed kind of comment that finding 145 tidied; it does not
  change what the comment says.
- The suite's run time is close to its budget. The test stage took 27.1 s
  of its 30 s, partly because of other reviewers' load on 4 CPUs. The new
  test that waits the full 5 s runs in parallel with the others, so it
  adds little to the total, but the margin is now small on a loaded
  machine. The first pass saw one run go past 30 s under load.
- Kept from the first pass: `crates/gotoes-dev-server/tests/serving.rs:12`
  has a `#[cfg(test)]` that does nothing.
