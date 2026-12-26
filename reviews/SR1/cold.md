Commit: 928600978bc96ec3c04c0db9957d49a1c21ec4b2
Verdict: fail

Cold review of slice SR1 (`gotoes::query_rules`), `git diff 5211ab4 9286009`,
Go reference d9c89c7.

## Gate

`scripts/check full` in a scratch worktree at 9286009, own target
directory, `CARGO_BUILD_JOBS=2`: exit 0 on the third run (3084 tests
passed in 28.5 s; doc tests, docs, dependencies ok). The first two runs
exited 1 at the tests stage: the 30 s budget killed 12 `gotoes-postgres`
tests (SIGTERM) while the load average was 4.6 to 8.3 on 4 cores from
other reviewers. A run of the whole suite without the budget passed all
3084. The failures were the machine, not the slice; the suite is close to
its budget.

## Behaviour

I found no behaviour change in the memory store, and no departure from Go
beyond founder decisions 90, 92 and 94, which R1 made and the slice keeps:
- `EventMetadata::is_expired` (`crates/gotoes/src/event.rs:130`) is the
  expiry check of Go's `eventMatchesRange`, `!ExpiresAt.After(now)`
  (`memorystore/store.go:195`).
- `Boundaries::resolve` (`crates/gotoes/src/store/query_rules/boundaries.rs:31-75`)
  reads the events once, newest first, and fixes each filter's first hit.
  That gives the same sequence as Go's forward scan that keeps the last
  hit (`memorystore/latest_schema.go:10-32`) and as the per-filter
  `rev().find` it replaces.
- The `LatestN` backward read with its `limit` truncation
  (`query_rules/start.rs:69-109`) gives the same events, window, position
  and reported start as the removed `start.rs`, `window.rs::delivered` and
  `live_window`. This includes "one below the first of the last n, or
  `highest`", which is not affected by `limit`.
- The historical path `selected` and the snapshot keep their old filter
  and `take(limit)`.
- The refusal of an `Interval` start is unchanged.

No memory-store test file changes.

Public items match their rows:
- `Selection`, `Selection::new`, `Selection::accepts`,
  `From<Vec<Filter>>`;
- `ResolvedStart` and its four accessors;
- `EventMetadata::is_expired`;
- the `AsRef<EventMetadata>` impl;
- the module path.

The derives and `#[must_use]` attributes are as the rows say. I found no
idiom finding on the code beyond what the rows review settled.

## Findings

1. **A comment names a function the slice deleted.**
   `crates/gotoes-memorystore/src/query.rs:56-58` says "it reports the
   start `starts` reports for `Now`". `starts` (`src/start.rs`) does not
   exist at 9286009; this slice removed it. The merge brought the comment
   in from R1 (it is among the 14 lines `query.rs` gains in
   `git diff 4ad9905 9286009`) and did not rewrite it. It should name
   `ResolvedStart::start_after` (`Start::Now => Self::at(highest, highest)`,
   `query_rules/start.rs:47`).

2. **`MAPPING.md` names a module that is not there in R1's form.**
   - `MAPPING.md:269` (the section's preamble) says the rules are moved
     from `gotoes-memorystore`'s `... start.rs, live/cursor.rs`, "in the
     form slice R1 gave them".
   - `MAPPING.md:278` says the memory store's private "`live/cursor`
     modules ... are replaced".
   - `crates/gotoes-memorystore/src/live/cursor.rs` exists at the rows
     commit 9da9622 but not at the base 5211ab4: R1 removed it, and its
     rules are in R1's `start.rs`, which the rows also list. So in R1's
     form there is no `live/cursor` module to move or replace. Drop
     `live/cursor` from both places, or say that R1 folded it into
     `start.rs`.

3. **The docs say a live `LatestN` query keeps only the window's ends;
   the code keeps an end for every event it reads.**
   - `ResolvedStart::into_latest`'s documentation
     (`crates/gotoes/src/store/query_rules/start.rs:150-153`) and its
     `MAPPING.md` row (line 277) say: "`None` for a live query, which
     keeps only the window's ends".
   - `ResolvedStart::latest` builds `ends: Vec<WindowEnd>`
     (`start.rs:78`) and pushes one `WindowEnd` for each selected event,
     up to `n` (`start.rs:88`). It does this for a live query too, and
     only then truncates and takes the first and last.
   - What is true is that a live query holds no events (`E`). It does
     hold up to `n` sequence and time pairs, not two.
   - Either state that, or keep the count and the two ends as the loop
     runs.
   - Behaviour is unchanged: the old `live_window` collected every
     selected `&Event`.

Findings 1 to 3 do not change behaviour or the public API. Each is a
statement the code or the repository does not bear out, so the verdict is
fail.
