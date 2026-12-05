Commit: ba476a7000ca3d32a6c8cdb37b8ee07188ac3f17
Verdict: fail

Confirm pass, rows review (founder decision 24) of slice C2's rows: `MAPPING.md` Area C, the client row (`:144`) and the section "Write scope, origin, read scope and filter/map (slice C2)" (`:146-174`), with `TIDY.md` "2026-12-05, slice C2" (`:380-391`), at ba476a7. Earlier pass: 83103a0 (fail, F1 to F7). Go reference: gotoesdev/gotoes d9c89c7, `authorise/write_scope.go`, `read_scope.go`, `filter_map.go`, `client.go` and their tests.

No code is reviewed. The draft code in the working tree under `crates/gotoes-authorise` was ignored, and the gate was not run. I compiled the new rows' signatures in a stand-in crate (cargo 1.97, edition 2024, `Box<str>` for `Box<RawValue>`, no dependencies), as in round 1. "Compiled" below refers to that crate.

## Round-1 findings, checked against ba476a7

- **F1 (`ReadScope` with no filter/map for a real `M`): resolved, but the change introduced F8.** `:168` now defines `ReadScope::new` and `From<ReadGrant>` for every `M`. A resolver whose filter/map type is `Redact` can return `ReadScope::new(grant)` in one branch and a scope with a `Redact` in the other, provided the setter is fixed (see F8). The row explains that a default type parameter does not drive inference.
- **F2 (`from_params` and a namespace `Some("")`): resolved.** `:158`: "both `None` and `Some("")` read as `None` (Go hands the resolver `""` for either)".
- **F3 (`TIDY.md` entries missing): resolved.** `TIDY.md:380-391` holds items 1 to 3, and the rows cite them by number (`:144`, `:158`, `:172`, `:173`). Item 1 (the intent's schema type) and item 2 (no run-time metadata refusal) are put to the founder, and item 2 states the behaviour that differs.
- **F4 (blanket `Fn` impls): resolved.** The shared notes at `:154` and the rows at `:162`, `:164`, `:167` and `:171` now use `write_scope_fn`/`WriteScopeFn` and their siblings. Compiled: an unannotated `write_scope_fn(|actor, intent| ...)` and `read_scope_fn(|s| ...)` passed to a client constructor that is generic over the traits is accepted. A forwarding `impl<R: WriteScopeResolver<C>> WriteScopeResolver<C> for &R` now compiles alongside the wrapper.
- **F5 (`async fn` needs `C: Sync`): resolved.** Every trait and wrapper is now bounded `C: ?Sized + Sync` (`:152`, `:161-171`), with the reason stated. Compiled: `NoFilterMap`'s implementation written as `async fn` is accepted.
- **F6 (`Error::EmptyScope` has no producer): resolved.** `:160` says the variant is for a resolver whose error type is `gotoes_authorise::Error`, so that `WriteGrant::new(scope)?` and `ReadGrant::try_from(filters)?` both convert.
- **F7 ("the client's prefix makes Go's text"): resolved.** The "Errors" note (`:153`) now states the condition: the resolver returns the refusal in an error whose `Display` is the refusal's. It also says that in Go the client writes the texts itself (`client.go:67-69,105-107`). `:159` and `:168` refer to that note.

## New findings

### F8. `ReadScope::new(grant).with_filter_map(f)` no longer compiles (`MAPPING.md:168`)

With `new` defined for every `M` and `with_filter_map<N>(self, N) -> ReadScope<N>` changing the type, nothing fixes the `M` of the intermediate `ReadScope::new(grant)`. That `M` is thrown away, so inference has no way to find it. Compiled:

    Ok::<_, MyErr>(ReadScope::new(grant()).with_filter_map(Redact))
    error[E0282]: type annotations needed ... cannot infer type of the type parameter `M` declared on the struct `ReadScope`

The same error comes with `ReadScope::from(grant)` and with a `FilterMapFn` from `filter_map_fn`. This chain is the one way the rows give to attach a filter/map. The row's statement that a caller names `M` only "where nothing else fixes `M` (a closure resolver with no filter/map)" is therefore untrue: every caller that adds a filter/map would have to write `ReadScope::<NoFilterMap>::new(grant)`.

Change: make the setter keep the type, `with_filter_map(self, filter_map: M) -> Self` (`#[must_use]`). Then `M` comes from the argument. Compiled with that change:
- `ReadScope::new(grant).with_filter_map(Redact)` works;
- `ReadScope::new(grant).with_filter_map(filter_map_fn(...))` works;
- a resolver that gives one subscriber `ReadScope::new(grant)` and another `ReadScope::new(grant).with_filter_map(Redact)` works, with unannotated closures;
- the closure resolver with no filter/map still needs the return type named (`let scope: ReadScope = ReadScope::new(grant)`), as the row says.

Nothing in the rows needs to change a scope's filter/map type after it is built. Then correct the row's sentence on where `M` must be named.

### F9. Line citations into `client.go` that do not match d9c89c7 (`MAPPING.md:148`, `:158`, `:159`, `:165`; `TIDY.md:384`, `:390`)

I checked against `git -C /home/user/gotoes show d9c89c7:authorise/client.go`:
- `:158` and `TIDY.md:384` cite `client.go:94-98` for the intent Go builds. The `WriteIntent{...}` literal is at lines 96-100; lines 94-95 are the end of the nil-resolver check and a blank line.
- `:165` cites `client.go:116-123` for the origin check and stamping. The check starts at 115 (`if origin.Actor == ""`), and the namespace override ends at 125.
- `:159` cites `client.go:120-123` for "Go's empty `Namespace` keeps the namespace the caller gave". The lines are 122-125 (`authoritative.Namespace = params.Namespace` to the closing brace of the override).
- `TIDY.md:390` cites `client.go:58-60,87-89,109-111` for the resolver-is-required checks. They are at 59-61 (`read-scope resolver is required`), 92-94 (`write-scope resolver is required`) and 108-110 (`origin resolver is required`). Lines 87-89 are the `AddEvent` doc comment and the store's nil check.
- `:148` gives `AddEvent`'s stamping as "lines 94-123". `AddEvent` is lines 88-127, and the intent and stamping it ports are lines 96-125.

The citations at 83103a0 already held `94-98`, `116-123` and `120-123`. Round 1 should have caught them.

Change: correct the line numbers.

## Checked again for idiom, no finding

- The wrapper types (`:154`, `:162`, `:164`, `:167`, `:171`) follow the `tower::service_fn` form. They have a private field, `Clone` and `Copy` when the closure has them, and a `Debug` with no bound on the closure. Exhaustive with the reason stated (private field). Their names, `WriteScopeFn`, `OriginFn`, `ReadScopeFn` and `FilterMapFn`, do not repeat the crate's name.
- The resolver traits and `EventFilterMap` with `C: ?Sized + Sync`; the owned `WriteIntent`; the associated `Error` and `FilterMap` types.
- `WriteIntent`, `WriteGrant`, `EmptyScope` and `NoFilterMap`: unchanged apart from the wording checked under F2, F6 and F7.
- `ReadScope` `#[non_exhaustive]` with public fields; `new` as a `const fn` for every `M`. Coherence: `impl<M> From<ReadGrant> for ReadScope<M>` does not overlap the reflexive `From` impl (compiled).

## Observation (no change asked of this slice)

`TIDY.md:387` plans each of the client's prefixes as "a variant of `gotoes_authorise::Error` that keeps the held error as its source". Such a variant's `Display` writes a prefix before the held error's text. Decision 43 says each crate's `Error` passes through the held error's `Display` and `source`. The client slice's rows will need to say how the two fit: for example, a prefixed error type held by a transparent `Error` variant.
