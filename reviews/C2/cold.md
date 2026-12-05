Commit: 2c1482472034b55578e8bba7040fe28ac122842e
Verdict: pass

Cold review of slice C2: the write scope, the origin, the read scope and the filter/map, in `gotoes-authorise`, without the client. The base is 8fa936d. The Go reference is gotoesdev/gotoes d9c89c7: `authorise/write_scope.go`, `read_scope.go`, `filter_map.go` and `client.go`, with `write_scope_test.go`, `read_scope_test.go`, `filter_map_test.go`, `filter_map_isolation_test.go` and `client_write_test.go`. The rows are in `MAPPING.md` Area C, section "Write scope, origin, read scope and filter/map (slice C2)" (`:146-174`), approved in `reviews/C2/rows.md` at 6f49422.

## Gate

`CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` exited 0 ("full gate passed"). That run covered format, structure, lints, tests, doc tests, docs and dependencies.

## The change to the rows after approval

`git diff 6f49422 2c14824 -- MAPPING.md TIDY.md` changes one sentence, in the shape note on Go's `...Func` adapters (`MAPPING.md:154`). The old sentence said a closure "needs no annotations". The new one says it "names at most its context's type ... where nothing else fixes it". The adapters' module documentation says the same (`src/resolvers/adapters.rs:4-7`). I compiled against the crate in a separate probe crate, and the new sentence is true:
- `takes(filter_map_fn(|carrier, metadata, data| ...))` compiles with no annotations, where `takes` requires `impl EventFilterMap<String>`;
- `let f = filter_map_fn(|_c, _m, data| ...); takes(f);` also compiles: the later use fixes `C`.

So the context's type is needed only when nothing fixes `C`. The change narrows a claim and does not change any item, so it needs no new approval.

## Behaviour against Go

- **Stamping** (`client.go:115-125`, `WriteGrant::authorise`, `src/write_scope.rs:171-184`). The order is the same as Go's: refuse an empty origin actor, set the owner to the scope, set the origin, and override the namespace only when the grant has one. Every other field is kept. Go checks only the empty string, and so does the Rust code. A `Some("")` agent is kept, as Go keeps `""`.
- **Empty scope** (`client.go:105-107`, `WriteGrant::new`, `src/write_scope.rs:126-135`). Only `""` is refused. The text is Go's without its prefix. `with_namespace("")` gives `None`, which keeps the caller's namespace, as Go's empty `Namespace` does (`client.go:123-125`).
- **The intent** (`client.go:96-100`, `WriteIntent::from_params`, `src/write_scope.rs:90-97`). Namespace, aggregate type and aggregate ID come from the parameters. `None` and `Some("")` both become `None`, with a test (`src/write_scope/tests.rs:48-60`). No schema type is set, as in Go's client, and `TIDY.md` item 1 records that.
- **Filter/map step** (`filter_map.go:80-98`, `filter_map_event`, `src/filter_map.rs:155-171`).
  - The callback's error is wrapped as `event filter/map failed: <error>`, with the callback's error as `source()`, as Go's `%w` does.
  - When the callback includes the event, the event delivered has the metadata it was read with.
  - Go's run-time check for changed metadata becomes a rule of the types, which the approved row allows and `TIDY.md` item 2 records.
  - I compiled both `compile_fail` examples outside rustdoc. Each fails only with the error code it names: E0594, assigning through `&EventMetadata`, and E0596, `as_mut` on `metadata.erasure`. Neither fails for an unrelated reason.
  - `EventMetadata` and `ErasureConfig` hold no shared pointer or interior mutability (`crates/gotoes/src/event.rs:84-110,224-232`), so the note that Go's isolation copy has nothing to guard against holds.
- **Resolver adapters** (`write_scope.go`, `read_scope.go`). They pass the context and the intent through and return the closure's result unchanged. The three Go adapter tests are ported (`src/resolvers/tests.rs`) and name their Go tests.
- **Ported tests** name their Go source. The ported `client_write_test.go` cases each test the step this slice owns: the namespace and owner override, keeping the namespace, the origin with and without an agent, and the empty origin actor.

I found no behaviour that differs from Go and was not recorded.

## Public items against the rows

`public-items.txt` adds exactly the items of the approved rows:
- `EmptyScope`, `EventFilterMap`, `FilterMapFn`, `NoFilterMap`, `OriginFn`, `OriginResolver`, `ReadScope`, `ReadScopeFn`, `ReadScopeResolver`, `WriteGrant`, `WriteIntent`, `WriteScopeFn`, `WriteScopeResolver`;
- the four `*_fn` functions;
- `Error::EmptyScope`.

Signatures, bounds, derives, `#[non_exhaustive]`, `#[must_use]` and `const fn` match each row (`public-surface.txt`). The wrappers' `Debug` has no bound on `F` and writes `XFn { .. }`. It is tested with closures, which have no `Debug`. The items the rows make crate-private are crate-private: `from_params`, `authorise`, `EmptyOriginActor`, `filter_map_event` and `FilterMapError`.

## Idiom, failures, lints, statements

- **Idiom.** The public items follow the approved shape. Go's sentinels `""` are `Option` or a refused constructor. The adapters are `service_fn`-style wrappers. `NoFilterMap` is exhaustive, and its row says why. The error and options-like types carry `#[non_exhaustive]`. I found no idiom finding beyond what the rows review settled.
- **Failures.** No failure is swallowed or defaulted. Resolver errors are returned unchanged (`src/resolvers/tests.rs:69-87`). There are no waits. The test helper `ready` panics on `Pending` instead of waiting.
- **Lints.** Each `#[expect(dead_code)]` is under `cfg_attr(not(test), ...)`, on `from_params`, `authorise`, `EmptyOriginActor`, `filter_map_event` and `FilterMapError`. Its reason, "the authorised client ... calls it; until then only its tests do", is true: only `#[cfg(test)]` code calls them. The gate passing shows each expectation is met.
- **Statements.** Comments, documentation and `TIDY.md` item 3 say what the code does. `TIDY.md` item 3 names `StreamState::queued`, which is not on main. It is the name in slice A8's proposed rows (`origin/slice-A8:MAPPING.md:153`), so the reference is consistent.

## Notes (no change asked)

- `src/filter_map.rs:37`: the first example of `EventFilterMap`, `HideOthersPrices`, imports `std::convert::Infallible` and does not use it; its error type is `serde_json::Error`. It is harmless, since rustdoc does not deny warnings in doc tests, but the import could go.
- `src/write_scope.rs:47`: the field documentation "The schema type of the event, if given." is true. A resolver behind the client, though, will always see `None` until `TIDY.md` item 1 is decided. The client slice may want to say so on the field.
