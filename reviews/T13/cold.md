Commit: b92c90468f503cdba0b785d8c4094580474d94fc
Verdict: pass

## Confirm pass at b92c904

The only change since 34e420c outside reviews/ is b92c904, which changes
5 lines of comments in crates/gotoes-testkit/src/contract/fault_tests.rs
and nothing else under crates/, golden/ or scripts/.

- `CARGO_BUILD_JOBS=4 scripts/check full` at b92c904, with nothing else
  building: exit 0 (2397 tests run, 2397 passed, 0 skipped; nextest
  summary 17.7 s).
- `scripts/commit-check`: exit 0. b92c904 is a `test:` commit that
  changes one test file, as the rule asks. Its message is true: it names
  the two notes it answers and says the change is to comments only, which
  the diff confirms.
- The rest of the slice (`git diff c5e285a b92c904`) is the first round's
  diff plus this commit and the review files; the first-round findings
  below still hold.

Outcome of the first-round notes:

- N1 (hook lines not captured under plain `cargo test`): answered. The
  comment on `quiet_case_panics` (fault_tests.rs:39-42) now says the hook
  writes to standard error directly, that a plain `cargo test` shows its
  lines for tests that pass, and that nextest keeps them with the test's
  output. That matches what I saw in the first round under both runners.
- N2 (what a test reads): resolved. The comment (fault_tests.rs:39-40)
  now says "[`failure`] still returns the panic's message, or `None`",
  which is true and no longer claims that every test reads the text.
- N3 (blocking-pool threads): resolved. `CASE_THREAD`'s doc
  (fault_tests.rs:28-29) now names the runtime's workers and its blocking
  pool, which is what `Builder::thread_name` names.

## First round, at 34e420c

Cold review of slice T13 (a faster test suite, factoring finding 111), base
c5e285a, Go reference d9c89c7. Commits read: 10b2a2f (test), 7b0b43e
(refactor), 53f14c5 (factory), 34e420c (docs).

### Gate

`CARGO_BUILD_JOBS=4 scripts/check full` at 34e420c: exit 0 (tests 2397
passed, 0 skipped; nextest summary 28.97 s on a machine still loaded by
other builds).

A first run of mine exited 1: the test stage was killed at 30 s, and the
backtraces in its log named source files under another checkout
(`.../scratchpad/base/...`, line 34 of the old `fault_tests.rs`). Another
session was building into the same `target/` directory at the same time,
so the binaries that ran were the base's. The run is not evidence about
34e420c; the second run, with nothing else building, passed. For the
measurements below I used two worktrees, each with its own target
directory.

### What was checked

1. `equal_json` (crates/gotoes/src/idempotency.rs:172-177). Before, both
   texts were read and `false` returned unless both were `Some`. After,
   `false` is returned when the left text is refused, otherwise the right
   text is read and compared. `parse::document`
   (crates/gotoes/src/idempotency/parse.rs:37) is a pure function: it reads
   from a slice into a fresh `Reader`, uses loops not recursion (so no stack
   overflow on a deep right text that the old code would have hit and the
   new code skips), and returns `Option`. It has no side effect and does
   not panic, so the result is the same for every input. The new order is
   also the order in Go: `EqualJSON` in internal/store/idempotency.go:41-51
   decodes `left`, returns `false` on error, then decodes `right`. No
   public signature or documentation changed. `cargo mutants` on the
   slice's diff to this file: 2 mutants, 2 caught.

2. The panic hook (crates/gotoes-testkit/src/contract/fault_tests.rs:28-53,
   58-73). The file is `#[cfg(test)]` (crates/gotoes-testkit/src/contract.rs:7-8),
   so there is no change to library code. The hook only changes what is
   written for a panic on a thread named `contract-case`; it does not catch,
   change or drop a panic. `failure` still learns of the panic from
   `JoinHandle::join`, and the payload it returns is the same. No test,
   case or assertion was changed: the diff touches only `failure` and adds
   the hook. 118 `refused!` tests and the other `is_some` tests pass on any
   panic, as before; the 3 `kept!` tests and
   `a_failed_case_names_itself_before_the_failure` compare the returned
   message, which is the same. No other `set_hook`/`take_hook` exists in the
   workspace. Other panics go to the replaced hook. No thread outside
   `failure` is named `contract-case`.
   - Under nextest (one process per test), the hook is installed once in
     that process. Checked with `--no-capture`: it writes
     `contract-case thread panicked at <file>:<line>:<col>:` and then the
     message.
   - Under plain `cargo test -p gotoes-testkit --lib` (all tests on threads
     of one process): 154 passed, 0 failed. See note N1 for the output.

3. Numbers in FACTORY.md "Tests" (53f14c5). I re-measured, alternating base
   and after, each in its own worktree and target directory, with
   `RUST_BACKTRACE=1`, `cargo nextest run --workspace --all-targets`:
   - Wall-clock, base: 20.9, 21.2 and 21.0 s. After: 19.1, 18.6 and 18.4 s.
     Recorded: 21.7, 20.1 and 21.0 s, then 18.3, 18.0 and 18.4 s.
   - Test time, base: 148.6, 150.0 and 149.1 s. After: 131.9, 130.1 and
     129.4 s. Recorded: 150.3 s, then 126.7 s.
   - Test time by crate after: `gotoes-testkit` 7.6-8.0 s (base 22.8-23.9;
     recorded 7, before 22), `gotoes` 31.0-31.5 s (base 33.8-34.7; recorded
     32), `gotoes-postgres` about 62 s, `gotoes-client` about 15.5 s.
   - The fault tests alone: 22.5 s of test time at base, 6.7 s after.
   - The ten slowest after are the same as the recorded list, within a few
     tenths of a second. That includes `snapshot_append_refuses_a_lock` at
     2.01 s.

   The numbers are plausible. The comparison is only sound with separate
   target directories: with the shared one, my alternating runs showed no
   fault-test gain, because the base binaries had been built into it (see
   "Gate").

4. Factory rules. Commit kinds hold: 10b2a2f changes one test file,
   7b0b43e one library file with no behaviour change, 53f14c5 only
   FACTORY.md, 34e420c only TIDY.md. The run budget (30 s, `scripts/check`
   line 40) and `test-threads` are unchanged. No `#[allow]`, no new
   `#[expect]`. No test is skipped or ignored, and the test count is 2397
   before and after. `gotoes-postgres` is untouched. The `structure` stage
   (source-file limits) passed. `fault_tests.rs` is 295 lines and
   `idempotency.rs` 199. No MAPPING.md or public-surface change.

### Findings

None that changes behaviour, public API or the truth of a statement.

### Notes (do not block; outcome above)

- N1. Under plain `cargo test`, the hook's lines skip libtest's output
  capture (fault_tests.rs:47). It writes with
  `writeln!(io::stderr(), ...)`, and libtest captures only what goes
  through the print macros and the standard hook. My `cargo test` run put
  246 `contract-case thread panicked` lines on the terminal for tests that
  passed. Before, the standard hook wrote them into each test's captured
  output, which is hidden when the test passes. This hides no failure: a
  failing `kept!` test still shows the message through `assert_eq!`. The
  gate runs nextest, which captures each process's stderr, so the gate is
  not affected. The doc comment does not claim capture, so it is not false.
- N2. The doc comment on `quiet_case_panics` (fault_tests.rs:39-40) says a
  test "reads the panic's message, which [`failure`] returns", and the
  message of 10b2a2f says "each test still reads the panic's message". The
  118 `refused!` tests and four others assert only `failure.is_some()`.
  They read the `Option` that `failure` returns, not the text. The claim
  the sentence supports, that what a test asserts is unchanged, is true.
- N3. `CASE_THREAD`'s doc (fault_tests.rs:28-29) says the case runs on "its
  own thread and the runtime's workers". `Builder::thread_name` also names
  the runtime's blocking-pool threads, so those panics are written
  without a backtrace too. That is what the hook is for; the comment is
  incomplete but not false.
