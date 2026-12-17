Commit: 4b2b7b92c33831299b13dab63c5f0369142f8323
Verdict: pass

Confirm pass of the slice T21 rows (founder decision 85, decision 24).
Earlier passes:
- 64422d698c4d455634af4809a854e06888606d7d: findings 1 to 5;
- 14613fc4342a901683f40f0731573a73c16814b8: findings 1 to 5 resolved, and
  finding 6 raised against the new `with_refusal` row.

This pass covers `git diff 14613fc 4b2b7b9 -- MAPPING.md`, which changes
rows 1258 and 1265 only. The uncommitted kit code in
`crates/gotoes-testkit/src/forwarding*` is not under review. The gate was not
run: the rows are reviewed before code.

## Earlier findings

1. **The forwarding store could not replace an answer, and `StandIn` was
   claimed (resolved at 14613fc, unchanged).** `with_refusal` replaces the
   next answer of a method with a given `S::Error`. The Go cell of row 1255
   names five of finding 147's six stores plus `Stuck`, and gives a true
   reason why `StandIn` stays: its `Given` holds an error type other than
   the store's (`crates/gotoes-server/tests/errors/support.rs:46-49`).
2. **`with_health` was not bounded (resolved, unchanged).** Row 1259 has
   `where S: HealthReporter`.
3. **When a call is recorded (resolved, unchanged).** A call is recorded
   when its method is called, before its future is first polled (rows 1255,
   1260, 1261).
4. **How `assert_all_stores` names a failure (resolved, unchanged).** Row
   1245 says Go's seven cases are named by their Go tests, and
   `assert_live_start`'s cases by names of their own.
5. **`ForwardedStream` was not `#[must_use]` and did not forward
   `FusedStream` (resolved, unchanged).** Row 1265 has `#[must_use]`,
   `FusedStream` where `St` is, and `size_hint` and `is_terminated` passed
   through.
6. **A query `with_refusal` answered gave its error once and ended, unlike
   the stores (resolved).** Rows 1258 and 1265 now say:
   - the refused stream yields the error from every poll and every
     `start_after`, and never ends;
   - its size hint is `(0, None)`;
   - it is not terminated.

   That is what the memory store's refused stream does
   (`crates/gotoes-memorystore/src/stream.rs:47`, `:83`, and `:99` for the
   size hint). PostgreSQL's refused stream does the same
   (`crates/gotoes-postgres/src/store_stream.rs:42-45`, `:143-145`), and so
   does Go's `stream.ErrorStream` (`MAPPING.md:872`). So the clause "as a
   stream the store refused does" is now true. The reason given for
   `S::Error: Clone`, that the error is given as often as it is asked, is
   true.

## The change to `Debug`

The commit drops `E: Debug` from `ForwardedStream`'s `Debug` impl, which is
now bounded only on `St: Debug`. The impl does not print the held error, so
the bound was not needed. No row claims that the refusal is printed. Nothing
needs to change.

`ForwardedStream`'s `Stream` impl has no `E: Clone` bound, although a
refused stream gives its error on every poll. That is not a defect in the
row. `with_refusal` is bounded `S::Error: Clone`, so the stream can keep
the means to make each copy in a private field built there (for example a
boxed closure that clones the error). The `Stream` impl then needs no bound
of its own. The slice's code must do it that way, or add the bound to the
row.

## Decision 85

Together, the rows do what decision 85 approves:
- **The forwarding store** forwards every `EventStore` method and the
  stream's `LiveStart`, records the calls, and lets a test replace one
  method's answer (`with_refusal`). It also holds a method (`with_hold`)
  and replaces the health (`with_health`), which the stores it replaces
  need.
- **The live-start suite** (`assert_live_start`) tests `LiveStart`'s
  store-independent contract. `LatestN` is left to each store, and
  `assert_all_stores` runs the suite.

No finding is left that changes behaviour, the public API or the truth of a
statement.
