Commit: 81e95da870bcf93ee1935519709e4fab315efc7e
Verdict: pass

Second confirm pass of slice A8's rows review (founder decision 24). This pass checks the three findings of the first confirm pass, made at 1d5ead0705930da614a39dd364e97a8a70e33b8d, against 81e95da. Changes checked: `git diff 1d5ead0 81e95da -- MAPPING.md`. Go reference: `/home/user/gotoes` at `d9c89c7`. No slice code exists yet, so the gate was not run. Line numbers are of `MAPPING.md` at 81e95da.

The range 1d5ead0..81e95da also holds commit 85d2e9f ("refactor: move StoreErrorKind and StoreError to their own module"). It changes `crates/gotoes/src/error.rs`, adds `crates/gotoes/src/error/store_error.rs` and updates `crates/gotoes/public-surface.txt`. That is code, not rows, so it is outside this review; the cold review of the built slice covers it.

## Earlier findings

Findings 1 to 13 of the first round were resolved at 1d5ead0, and none of the rows they concern changed in 1d5ead0..81e95da apart from those below.

- **N1. Row 140 (`EventStore.QueryEvents`).** Resolved. The note no longer says that the events a query sees are fixed at the call. It names what Go fixes when `QueryEvents` is called, which is now fixed when the future completes:
  - the memory store's copy of the matching events;
  - the PostgreSQL store's latest-of-schema boundaries (`postgresstore/store.go:208-211`);
  - the PostgreSQL live stream's open bound (`fixOpenBound`, `:274`);
  - in both stores, the time start.

  It also says that the PostgreSQL historical stream still reads its rows in batches as it is polled, as Go reads them at each `Next` (`postgresstore/historical_stream.go:36-46`). Each statement matches the Go source.
- **N2. Row 148 (`BackoffOptions`).** Resolved. The Status cell `proposed` is restored. Every row of the section (`MAPPING.md:137-165`) now has the same number of cells.
- **N3. Row 149 (`ZeroBackoff`).** Resolved. The type is now `#[non_exhaustive]`, with decision 19 (an error type) given as the reason, as for `gotoes_server::ZeroDurationError`. A side effect: a `#[non_exhaustive]` unit struct cannot be built outside `gotoes`, which is right for an error that only `gotoes`'s setters return.

## New findings

None.
