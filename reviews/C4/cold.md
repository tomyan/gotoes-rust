Commit: 6c20441755090176579a6622abe3fa456664bd0a
Verdict: pass

Cold review of slice C4 (founder decision 85; `TIDY.md` "2026-12-16,
factoring review 12" entry 1), `git diff c82bcf6 6c20441`. Go reference:
d9c89c7. `scripts/check full` was run in a scratch worktree with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. It exited 0 ("full gate
passed"). The worktree has been removed.

## Findings

None.

## What was checked

### Behaviour against Go

- `filter_map_event` (`crates/gotoes-authorise/src/filter_map.rs:186-202`)
  has the same body as before. The only change is that `async fn` became
  `fn -> impl Future + Send { async move { .. } }`. It matches
  `authorise/filter_map.go:83-98`:
  - the callback's error is wrapped as `event filter/map failed: %w`
    (`error.rs:21-31`: `Display` and `source()`);
  - the delivered event keeps the metadata it was read with and takes the
    callback's data;
  - `None` leaves the event out.

  Go's run-time `errMetadataChanged` has no Rust form. That difference is
  already recorded in `TIDY.md` "2026-12-05, slice C2" item 2, and this
  slice leaves it as it was.
- `WriteIntent::from_params` (`write_scope.rs:93-100`) has the same body as
  before. It matches `authorise/client.go:96-100`: the namespace, aggregate
  type and aggregate ID, with no schema type. The schema type is still open
  in `TIDY.md` "2026-12-05, slice C2" item 1, and this slice does not settle
  it.

### The server's answers stay byte for byte as they were

- The write intent. The old copy in `Caller::write` was
  `WriteIntent::new(&*aggregate_type, &*aggregate_id)`, plus
  `with_namespace(ns)` when the namespace was `Some`. `with_namespace` maps
  `""` to `None` through `non_empty`. `from_params` gives
  `namespace.clone().and_then(non_empty)` and copies the same two strings.
  So both copies give the same value for every input. The resolver sees
  the same intent, and the grant and stamp that follow are unchanged.
- The filter/map step. `Scoped::apply` used to box the callback's error, and
  the route wrapped it in `FilterMapFailure`. Its `Display` was
  `event filter/map failed: {}` and its `source()` was the callback's error.
  Now the route boxes `FilterMapError<M::Error>`. Its `Display` is the same
  text (`error.rs:21-25`). `Served::source` calls `source()` on the
  `Box<dyn Error>`, which forwards to `FilterMapError::source`, so it still
  returns the callback's error. `Served::Display` forwards to the box's
  `Display`.
- The kind is still `Other`, with no details (`visible.rs:57-83`).
- The only output that changes is `Served`'s `Debug` text. I searched
  `crates/gotoes-server/src` outside the tests for `:?` and `Debug::fmt`.
  No answer and no log formats a `Served` with `Debug`, so `TIDY.md`'s
  statement about this holds.
- No code downcasts the boxed error.

### The authorised boundary

- `filter_map_event` is a free function. Its body takes the event's
  metadata from the event, passes it to the callback by shared reference,
  and puts the original metadata back with the callback's data. No
  implementation of `EventFilterMap` can override it.
- `FilterMapError`'s field is `pub(crate)`, so only `filter_map_event` can
  make one outside the crate.
- `from_params` builds an intent, which carries no authority. The
  resolver's grant and `WriteGrant::stamp` still decide the scope and the
  namespace that are stored.
- The server's `scoped` (`authorisation.rs:207-216`) is the same
  construction that was inline before. It pairs the scope's filter/map with
  the caller it was resolved for.
- No grant, scope, narrowing or filter rule is touched.

### `test:` commit ec34585 (`routes/visible/tests.rs`)

- The stream test used to apply a hand-written `FilterMap` impl (`Odd`).
  It now applies the route's real `scoped` with `filter_map_fn`. It keeps
  every assertion: the sequences `[1, 3]`, the error text, and that an
  all-left-out stream ends with no error. It now also runs the step and
  the wrapping the route really uses.
- The served-error test used to build `Served::FilterMap` directly. It now
  gets the error from `Visible` through the real step. It keeps every
  earlier assertion: kind `Other`, no `existing_seq`, no `conflict_reason`,
  no `batch_position`, no detail, no held store error, and `source()` is
  the callback's error. It adds an assertion on the full `Display` text.
- So the test asserts at least as much as before. No other test file
  changed. The new `tests/public_api_steps.rs` only adds tests.

### Public items against `MAPPING.md` (lines 310 and 325) and idiom

- `public-surface.txt` and `public-items.txt` add exactly what the rows
  give:
  - `filter_map_event` with the row's bounds and return type;
  - `FilterMapError<E>` as a tuple struct with a private field;
  - `into_inner`, marked `#[must_use]`;
  - the derives `Debug, Clone, PartialEq, Eq`;
  - `Display` and `Error` under the row's bounds;
  - `WriteIntent::from_params`, marked `#[must_use]`, taking `&EventParams<P>`.
- The row gives a reason for leaving out `#[non_exhaustive]`: the field is
  private, so the attribute would change nothing. That reason holds.
- The row's reasons for an associated `from_*` function rather than `From`,
  and for borrowing, hold. `Caller::write` passes `params` by value to
  `stamp` after building the intent.
- No item stutters.

### Lints

- The new `#[expect(clippy::manual_async_fn, reason = "...")]`
  (`filter_map.rs:182-185`) gives a true reason. With `async fn`, whether
  the future is `Send` would be inferred from the body through auto-trait
  leakage, and would not be written in the public signature.
- The two `dead_code` expectations are removed, and both items now have
  callers outside their crate.

### Documentation and records

- `TIDY.md` entry 1 is marked done. Its claims are true:
  - the two copies agreed;
  - two expectations went, and the base `filter_map_event` reason covered
    `FilterMapError`;
  - only the `Debug` text differs.
- The new "2026-12-17, slice C4" entry lists the slice's own choices for
  the lead.
- The doc comments on `Answer`, `Served::FilterMap`, `FilterMapError` and
  `filter_map_event` describe what the code does.
- The doctests compile and pass under the gate.
