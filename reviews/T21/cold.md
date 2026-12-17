Commit: 7f03090bb5c3148cfac26d8bc2d751b3459db263
Verdict: fail

Cold review of slice T21 (base 7311281, Go d9c89c7). Scope: `git diff
7311281 7f03090`, the rows of `MAPPING.md` "The forwarding test store and
the live start suite (slice T21)" and the changed `assert_all_stores` row
(Area T, slice TK2), `TIDY.md` "2026-12-16, factoring review 12", and each
commit message's claims.

## Gate

`scripts/check full` in a scratch worktree, with its own target directory
and `CARGO_BUILD_JOBS=2`:
- First run: exit 1 at the tests stage. The 30 s budget ran out with
  2827 of 2828 tests passed. The one killed by SIGTERM was the
  pre-existing `gotoes-testkit
  contract::fault_tests::streamed_reports_a_writer_whose_append_never_returns`,
  which runs last. The load average was 8 to 9 on 4 CPUs, from two other
  reviewers building at the same time.
- Two runs of the test suite alone, under the same load: 25.8 s, all
  passed.
- Second full run: exit 0, with the tests stage at 20.1 s.

None of the slowest tests is new in this slice. I count the first failure
as caused by the machine's load, not as a finding.

## Findings

1. **`serve.rs`'s module doc names a user it does not have.**
   `crates/gotoes-server/tests/support/serve.rs:1-5` says the file is shared
   by "the three integration test crates of `gotoes-server`, its shutdown
   suite, `gotoes-client`'s contract suites and `gotoes-postgres`'s served
   suites". The shutdown suite does not include `serve.rs`:
   - the only `#[path]` includes of it are `tests/errors/support.rs:22`,
     `tests/reads/support.rs:17`, `tests/stream/support.rs:20`,
     `gotoes-client/tests/contracts/remote.rs:13` and
     `gotoes-postgres/src/database_tests.rs:38`;
   - `tests/shutdown/cases.rs:70-71` says it keeps its own `loopback`
     because including `serve.rs` would leave the file's other functions
     unused;
   - `TIDY.md` entry 6's "Done" note and commit 0d75b45 say the same.

   Fix: drop "its shutdown suite" from the doc.

2. **`TIDY.md` entry 8 says more was removed than was.** `TIDY.md:1471`:
   "The memory store's and PostgreSQL's own tests of the cases it runs are
   gone". Two such cases are still in the stores' own tests:
   - The memory store's historical read is kept:
     `crates/gotoes-memorystore/src/live/reported_start_tests.rs:124-126`,
     `given_a_historical_read_then_it_gives_not_supported`.
   - PostgreSQL's store-not-started case is kept, inside
     `given_a_store_not_started_or_closed_then_the_stream_gives_the_error_its_poll_gives`
     (`crates/gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs`,
     its first assertion, `Err(Error::StoreNotStarted)`).

   Keeping both is reasonable, and commit 9d23903's message lists exactly
   what was removed and what was kept, which is true. The `TIDY.md`
   sentence does not match it. Fix: say which cases were removed, as the
   commit does.

3. **`ForwardingStore`'s type carries a bound its row does not state**
   (item 3). `crates/gotoes-testkit/src/forwarding.rs:64` declares
   `pub struct ForwardingStore<S: EventStore>`. So:
   - every inherent method needs `S: EventStore`: `new`, `store`, `calls`,
     `streams_dropped`, the builders;
   - `Default` (`:206`) is implemented where `S: EventStore + Default`, and
     `Debug` (`:213`) where `S: EventStore + Debug`.

   The row says `ForwardingStore<S>` with no bound, `Default` where
   `S: Default` and `Debug` where `S: Debug`. The bound itself is idiomatic,
   since a field holds `S::Error` (as `std::iter::Peekable<I: Iterator>`
   holds `I::Item`). So the code need not change, but the public item
   differs from its approved row. Fix: the row states the type's bound
   `S: EventStore`.

## Checked and found true

- **71641e0 (refactor):** `format_rfc3339` has the same body as the
  removed `health::details::rfc3339`. Its one caller in `error/primary.rs`
  and its caller in `details.rs` now use it.
- **9e075e6 (refactor):** a file rename, plus 18 path changes.
- **d6666a9 (tidy):** renames of crate-private items only
  (`EndedByShutdown`, `ShutdownSignal`, `StartAfter`), plus a manifest
  comment.
- **bccf39d (tidy):** a word diff shows only `///` and `//!` line breaks
  moved, plus the `super::super::super` path replaced by
  `crate::routes::error_body`.
- **The kit items against their rows:**
  - `ForwardingStore`: calls are recorded when the method is called
    (non-`async` trait methods); a hold is taken at the call and awaited
    before the forward; a refusal is taken once, at the call, and replaces
    the answer after the hold.
  - `ForwardedStream` passes through items, `size_hint`, `is_terminated`
    and `start_after`. Its refused form gives the error on every poll and
    every start, with `(0, None)`, and is not terminated. It is
    `#[must_use]`. Its `Stream` impl needs no `E: Clone`, because the
    error comes from a stored closure.
  - `Call` and `Method` are `#[non_exhaustive]` with the derives the rows
    list.
  - `called_within` checks the recorded calls under a deadline and panics
    naming the method and both counts.
  - `with_health` is bounded on `HealthReporter`.
- **`assert_live_start` against its row:**
  - the five cases are as the row describes;
  - each start is under `DEADLINE`, 5 s;
  - the not-started case checks the kind, then that the first item of a
    second stream has the same kind and text;
  - the historical case checks `NotSupported`, the text, and then the
    delivery.

  The fault tests refuse each case. `assert_all_stores` runs it after Go's
  seven cases.
- **Removed per-store cases:**
  - The memory store's Now-empty, AfterSeq (1, 2, 5), the starts that
    report `None`, and not-started cases are run on `Memory`
    (`gotoes-memorystore/tests/contracts.rs:106`, whose `unstarted` is an
    unstarted `MemoryStore`). The kit checks the not-started refusal by
    kind, not by variant, as the commit says.
  - PostgreSQL's Now-empty, AfterSeq (1, 5), the starts that report
    `None`, and historical cases are run on `Postgres`
    (`kit_tests.rs:188`) and through a served client
    (`served_kit_tests.rs:132`). The removed starts-with-no-sequence test
    waited for the reader to reach 2 first. The kit does not, but the
    expected answer, `None`, does not depend on that.
  - No `gotoes-client` case was removed.
- **The test stores moved onto `ForwardingStore`:**
  - `Spy`: queries and filters are read from `calls()`, drops from
    `streams_dropped`.
  - `Recorder`: only live queries, as before.
  - `Wrapped`: the wait is held for ever; the health comes from
    `with_health`.
  - `Unopened`: queries are held for ever, over an unstarted store, as
    before.
  - `Gated`: appends wait on a semaphore permit, now consumed with
    `forget`, where before the permit was released after the append. Each
    test makes one append, so nothing changes. Waits are held for ever.
  - `Stuck`: batch appends are held for ever.
  - The `Notify` waits become `called_within` with the same deadlines.
- **0d75b45 and 18f86fa (test commits):** `serve_until_stopped` is the
  same as the two copies it replaces. `next_seq`, `bind_loopback`,
  `serve_on` and `client_of` are the same as the code they replace. The
  merged deadline test checks everything the two removed tests checked.
  `Running::start` and `send`/`exit_within` are the removed code, moved.

Note, not a finding: `crates/gotoes-dev-server/tests/serving.rs:12` puts
`#[cfg(test)]` on `mod binary`, which has no effect in an integration
test. `tests/signals/cases.rs` does not.
