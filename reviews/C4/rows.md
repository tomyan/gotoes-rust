Commit: 94a6f758b22ae4b17e21a0891431f69adf51925f
Verdict: pass

Rows-first review (founder decision 24) of slice C4's two changed rows of
`MAPPING.md` (`git diff 94a6f75~1 94a6f75 -- MAPPING.md`): the `WriteIntent`
row (line 310) and the `filterMapStream.apply` row (line 325). Checked
against item 4 (Rust idiom), items 2 and 3 where a row says what the item
does, founder decision 85 (`PLAN.md:280`; `TIDY.md` "2026-12-16, factoring
review 12" entry 1), and the authorised boundary. Go reference: d9c89c7.
The gate was not run (rows come before code).

## Findings

None.

## What was checked

### `WriteIntent::from_params` (line 310)

- Behaviour against Go: `authorise/client.go:96-100` builds the intent from
  `params.Namespace`, `AggregateType` and `AggregateID`, and never sets
  `SchemaType`. The row's rule (namespace `None` and `Some("")` both read as
  `None`, no schema type) matches it, and matches the current crate-private
  body (`crates/gotoes-authorise/src/write_scope.rs:89-96`). The schema-type
  question is still open with the founder (`TIDY.md` "2026-12-05, slice C2"
  item 1); the row points there rather than settling it.
- The server's copy (`crates/gotoes-server/src/authorisation.rs:185-188`)
  builds the same value (`with_namespace("")` sets `None`, no schema type),
  so replacing it with `from_params` changes nothing the resolver sees.
- Boundary: the intent carries no authority. The resolver's grant decides
  the scope, and `WriteGrant::stamp` decides the namespace stored. Making
  the constructor public lets no caller widen a grant.
- Idiom: it borrows, and the row gives the reason, which holds: the server
  passes `params` by value to `grant.stamp(params, origin)` after building
  the intent (`authorisation.rs:204`). `#[must_use]`. The row gives a reason
  for choosing an associated `from_*` function over `From<&EventParams<P>>`
  (the function drops fields and reads `Some("")` as `None`). That reason
  holds, and `from_*` is the usual Rust name for such a constructor. No
  stutter.
- Matches decision 85: made public, and the server calls it in place of its
  own copy.

### `filter_map_event` and `FilterMapError` (line 325)

- Behaviour against Go: `authorise/filter_map.go:83-98`. The callback's error
  is wrapped as `event filter/map failed: %w`. That is the row's `Display`,
  with `source()` standing in for `%w`. An event left out gives `None`, and
  an event included keeps the metadata it was read with. Go's run-time
  metadata refusal (`errMetadataChanged`) has no Rust form. That difference
  is already recorded in the row before this one and in `TIDY.md`
  "2026-12-05, slice C2" item 2, and this slice does not change it.
- Boundary: it is a free function, not a provided method of
  `EventFilterMap`. The row's reason is true: an implementation could
  override a provided method, but it cannot replace a free function. The
  function takes the `Event` by value, passes the metadata to the callback
  by shared reference, and rebuilds the event from the original metadata
  and the callback's data (`filter_map.rs`, current body). So no
  implementation of the trait can deliver changed metadata through the
  public step. The caller that passes the event in is the server or the
  client, which is trusted code. `FilterMapError`'s field is private, so
  only `filter_map_event` can make one. Nothing in the row widens a grant,
  a scope or a filter rule.
- Signature: `-> impl Future<...> + Send`, written the way the traits'
  methods are written. The workspace is on edition 2024
  (`Cargo.toml:6`), so the returned future captures the lifetimes of
  `&M` and `&C` with no `use<..>`. `Send` holds:
  - `M: Send + Sync` comes from `EventFilterMap`'s supertraits, and
    `C: Sync` is in the bounds.
  - The callback's future is `+ Send`.
  - `M::Error: Send` comes from the associated type's bound.
  - `EventMetadata`, which the future holds across the await, is `Send`.

  The row's sentence names only the first two reasons. It is incomplete
  but not false, so it is not a finding.
- The server's change works as the row says. The server's
  `Answer` uses `BoxError = Box<dyn Error + Send + Sync>`
  (`authorisation.rs:31-34`), and `FilterMapError<M::Error>` meets that
  bound because `M::Error: Send + Sync + 'static`. Once the whole
  `FilterMapError` is boxed, `Served::FilterMap` gives the same `Display`
  (`event filter/map failed: X`) and the same `source()` (X)
  (`routes/visible.rs:56-69`) as `FilterMapFailure` gives now. The kind
  stays `Other` (`visible.rs:73-76`), as before.
- Idiom: the type is generic over the callback's error, and `into_inner`
  is `#[must_use]`, as std types do it. Each derive (`Debug`, `Clone`,
  `PartialEq`, `Eq`) applies only when `E` has the trait. `Display` and
  `Error` are implemented under the bounds they need. Decision 19: the
  row says why the type has no `#[non_exhaustive]`. The field is private,
  so outside code cannot build the type or match it exhaustively, and the
  attribute would change nothing. That reason holds. The type has no
  `StoreError`, which loses nothing against Go: Go's `errors.Is` sees
  through the `%w` wrap, and a Rust caller reaches the callback's error
  through `source()`. No stutter: `gotoes_authorise::filter_map_event` and
  `gotoes_authorise::FilterMapError`.
- Matches decision 85: both become public, and the server's `Scoped::apply`
  body and `FilterMapFailure` go.

### Other rows

`MAPPING.md` and `PLAN.md` contain no other mention of the three items as
crate-private.
