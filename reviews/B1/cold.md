Commit: b23081384b9897f6ba2576a44b5470005a047c95
Verdict: pass

This is a confirm pass of the cold review of slice B1 at `b230813`. The previous pass was `5b1dda1`, on the code of `398e296`. Since then the first-parent history has four commits:

- `bf8de20` merges `origin/main` at `65a9171` (slice K2).
- `d6c25fe` changes the docs: the query rows are checked against `PROTOCOL.md` version 1, section 6.
- `520d182` changes the slice: `latest_n` becomes any integer, and 0 or below means unset.
- `b230813` merges `origin/main` at `ee354e6` (tidy-T9).

## What I ran

All of it ran in my own worktree at `b230813`, which I have since removed.

- **Gate.** `scripts/check full` exited 0: "full gate passed", 1753 tests run, 1753 passed, 0 skipped.
- **What the merges did to B1's files.** B1's files are every file under `crates/` that a non-merge commit on the first-parent line from `846a26c` touches.
  - `bf8de20` changes none of them.
  - `b230813` changes only `crates/gotoes-protocol/src/error.rs` and `crates/gotoes/src/error.rs`. That is tidy-T9's change of `held()` to return `&dyn StoreError`.
- **The `latest_n` change.** I read `git diff d6c25fe^ 520d182`, both the code and the docs.

## The `latest_n` change (`520d182`, `d6c25fe`)

What changed:

- `QueryRequestOptions::latest_n` is now `Option<i64>`, decoded as any 64-bit integer (`query.rs:129`, `:262`).
- `convert` (`options.rs:107-126`) applies, in this order:
  1. Go's four rules, in which `latest_n` counts whenever it is present, whatever its value;
  2. the refusal of a `to_sequence` of 0 or below;
  3. the refusal of an `at_least_sequence` of 0;
  4. the refusal of a `latest_n` above `u32::MAX`, with `QueryOptionsError::LatestNTooLarge(i64)`.
- `start` reads a `latest_n` of 0 or below as `Start::Beginning`.

How it compares with Go and the docs:

- Go counts a non-nil `LatestN` in `ValidateQueryOptions` (`internal/store/query_options.go:36`).
- Go's stores read a value of 0 or below as no `LatestN` (`memorystore/store.go:121,232`, `postgresstore/query_builder.go:60`).
- The area B rows and `TIDY.md` item 3 state this, in Go's order.
- Refusing a value above `u32::MAX` is a choice of this port. Go would ask the store for that many events. `TIDY.md` item 3 gives the founder three options: refuse, read the value as `u32::MAX`, or widen `Start::LatestN`.

The new variant:

- It is listed in `public-surface.txt`. `QueryOptionsError` stays `#[non_exhaustive]`, so adding a variant breaks no one.
- Its text is stated in the row.
- Tests cover a value of 0, a negative value, `u32::MAX` (accepted), `u32::MAX + 1` (refused), and the combination rule with a value of 0 or below (`options_tests.rs:260-334`).
- The rows review of the changed rows passed at this commit (`reviews/B1/rows.md`, working tree: `Commit: b230813...`, `Verdict: pass`).

## The tidy-T9 merge (`b230813`)

`gotoes_protocol::Error::batch_position` is now `self.held().batch_position()`. Of the held errors, `ErrorDecodeError` and `QueryOptionsError` give the provided `None`, and `BatchSeqRefError` gives its position. That is the same behaviour as B1's `match`.

`gotoes::Error` keeps B1's `batch_position`, which gives the position of a `PrepareError` and `None` otherwise. Only its `held()` changed.

Tests exercise both through the crates' errors, and they pass.

## Earlier findings

- **1 to 10: resolved**, as the earlier passes recorded.
- **11: recorded by deferral.** This is `gotoes_postgres::Error`, which holds a reason and a position but gives neither through `conflict_reason` or `batch_position`. `TIDY.md` item 16 still records it. No route reaches it, because `PostgresStore` does not implement `EventStore`.

## Observations, not counted against the verdict

- **The tidy-T9 doc on `held()`.** Main's tidy-T9 version of `gotoes_protocol::Error::held()` (`crates/gotoes-protocol/src/error.rs:47-48`) says the held error's "text, source and kind are this error's". But `impl std::error::Error for Error {}` gives no source. This is main's code, not B1's, and B1's `QueryOptionsError` has no source.
- **What "unset" means in section 6.** Version 1 says `latest_n` "0 or below is unset". One could read that to mean it is also not counted by the rule against combining it with a start selector. The slice counts it, as Go's `ValidateQueryOptions` does, and says so in the row and in `TIDY.md` item 3, so the founder can see the reading.
- **Still open from earlier passes:**
  - `gotoes-dev-server/src/main.rs:47` writes the address it was given if `local_addr` fails.
  - The `unwrap_or_default()` fallbacks for the `internal` body cannot be reached.
  - `TIDY.md` item 15 lists the tests the adversary's survivors still need.

## New findings

None.
