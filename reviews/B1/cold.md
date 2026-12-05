Commit: d50391953f7243fcdc9392be65db7b360c811a9c
Verdict: pass

This is a confirm pass of the cold review of slice B1 at `d503919`. The previous pass was at `b230813`. Since then the branch has three commits:

- `6e092ca`: the review reports.
- `7fff7f6`: a `refactor:` commit with one condition in `crates/gotoes-protocol/src/query/options.rs`.
- `d503919`: a merge of `origin/main` at `cf56590` (tidy-T10, which changes only `gotoes-client`), with `TIDY.md` item 12 reworded.

## What I ran

All of it ran in my own worktree at `d503919`, which I have since removed.

- `scripts/check full` exited 0: "full gate passed", 1753 tests run, 1753 passed, 0 skipped.
- `git diff b230813 d503919 -- . ':!reviews'`.
- A diff of B1's own files across the merge `d503919`: it is empty. B1's files are every file under `crates/` that a non-merge first-parent commit from `846a26c` touches. The merge changes only `gotoes-client` and `TIDY.md`.

## `7fff7f6`

The `LatestNTooLarge` condition went from `u32::try_from(*value).is_err() && *value > 0` to `*value > i64::from(u32::MAX)` (`options.rs:114`). The two are the same for every `i64`:

- `try_from` fails exactly when the value is negative or above `u32::MAX`.
- Requiring the value to be positive removes the negative values.
- What is left is exactly the values above `u32::MAX`.

The check sits in the same place, after the `to_sequence` and `at_least_sequence` refusals, as the row states. No behaviour or text changed.

## `TIDY.md`

Item 12 now says that `Client` implements `EventStore` since K2 (`crates/gotoes-client/src/store.rs:17`), so the gap is now reachable: a server over a client store answers a conflict with 500 `internal`. It also says that each of the two methods is now one line on `gotoes_client::Error` (`self.held()...`).

The gap is in `gotoes-client`, not in B1's code. It stays a stated limitation with a named owner, the next slice that changes `gotoes-client`. The rows review accepted that deferral (rows finding 22). Because the gap is now reachable, it is listed under the observations below.

Item 15 now also lists the adversary's survivors 3 and 4: tests owed for where the `LatestNTooLarge` check sits among the other refusals. The code puts it where the row says.

## Earlier findings

- 1 to 10: **resolved**, as the earlier passes recorded.
- 11 (`gotoes_postgres::Error`): **recorded by deferral** in `TIDY.md` item 16, and unreachable, because `PostgresStore` does not implement `EventStore`.

## Observations, not counted against the verdict

- **Reachable now.** The gap in `TIDY.md` item 12 can now be reached. A server built over `gotoes_client::Client` answers an `idempotency_conflict` with 500 `internal`, and a refused batch event without its `position`, because the client's errors give no `conflict_reason` or `batch_position`. The fix is two one-line methods in `gotoes-client`, owned by the next slice that changes that crate. Nothing in B1 runs a server over a client store.
- **Unchanged from earlier passes:**
  - `gotoes-dev-server/src/main.rs:47` reports the address it was given if `local_addr` fails.
  - The `unwrap_or_default()` fallbacks for the `internal` body cannot be reached.
  - Main's doc on `gotoes_protocol::Error::held()` names a source that `Error` does not give.

## New findings

None.
