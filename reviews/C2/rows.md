Commit: 83103a0a692750dd3d7e0dd30fb078e862ec40ca
Verdict: fail

Rows review (founder decision 24) of slice C2's proposed rows: `MAPPING.md` Area C, the client row replaced at `:144` and the section "Write scope, origin, read scope and filter/map (slice C2)", `:146-174`, at 83103a0 (base 8fa936d, `origin/main`). Go reference: gotoesdev/gotoes d9c89c7, `authorise/write_scope.go`, `read_scope.go`, `filter_map.go`, `client.go` and their tests (`write_scope_test.go`, `read_scope_test.go`, `filter_map_test.go`, `filter_map_isolation_test.go`, `client_write_test.go`). No code exists yet, so the gate was not run. I checked the trait shapes by compiling a prototype of the rows' signatures on cargo 1.97, edition 2024. The prototype stands in a `Box<str>` for `Box<RawValue>` and has no dependencies. The findings below that say "compiled" rest on that prototype.

## Findings

### F1. `ReadScope` cannot be built with no filter/map once the resolver has one (`MAPPING.md:168`, `:166`, `:167`)

`ReadScope::new` and `From<ReadGrant>` are defined only for `ReadScope<NoFilterMap>`. `ReadScope` is `#[non_exhaustive]`, so another crate cannot write a struct literal. Take a resolver whose `FilterMap` is a real type `M`. It cannot return a `ReadScope<M>` whose `filter_map` is `None` unless it first makes a value of `M`, calls `with_filter_map` and then clears the public field. In Go, `ReadGrant[C].FilterMap` is an interface value that each call sets or leaves nil (`read_scope.go:19-26`), and the client skips the wrapper when it is nil (`client.go:81`). So "one subscriber gets a filter/map, another gets none" is ordinary Go. The rows give no way to write it. Row `:166` says "a resolver that gives different subscribers different filter/maps gives one type that covers them", but that does not cover "none". Compiled: `ReadScope::<Redact>::new(grant)` gives E0599 ("no associated function named `new` found for `ReadScope<Redact>`").

Change: add a constructor of `ReadScope<M>` for every `M` with no filter/map (for example `impl<M> ReadScope<M> { fn without_filter_map(grant: ReadGrant) -> Self }`, or make `new` generic). Keep in mind that a type parameter's default does not drive inference, so a `new` for every `M` makes `ReadScope::new(grant)` ambiguous in a closure resolver. Say in the row which form is chosen and why.

### F2. `WriteIntent::from_params` does not say what a namespace `Some("")` becomes (`MAPPING.md:158`)

`EventParams::namespace` can be `Some("")`, either through `with_namespace("")` (`crates/gotoes/src/prepare/params.rs:72-76`) or through the field. `EventParams` documents that `Some("")` takes the default namespace (`params.rs:9-11`). Go passes that case to the resolver as `Namespace: ""` (`client.go:96-100`), which is `WriteIntent`'s `None` under this row ("Go's empty string is `None`"). The row says only that `from_params` takes "the namespace ... of the parameters". If it copies `Some("")`, the resolver sees a value Go cannot give it, and two appends that Go treats alike give intents that are not equal. Decision 42 keeps `Some("")` as a value for `Filter`, not for `EventParams`.

Change: state that `from_params` turns `None` and `Some("")` into `None`. The built slice should test both.

### F3. The rows cite `TIDY.md` entries that do not exist at this commit (`MAPPING.md:144`, `:158`, `:172`)

Three statements point to `TIDY.md`:
- `:144`: "`TIDY.md` ("2026-12-05, slice C2") lists what that slice takes from slice C2";
- `:158`: "`TIDY.md` asks the founder whether it should" (set `SchemaType`);
- `:172`: "`TIDY.md` records it for the founder" (the metadata-change refusal Rust cannot express).

83103a0 changes only `MAPPING.md` (`git show --stat 83103a0`), and `TIDY.md` has no "slice C2" text (`grep -n "slice C2" TIDY.md` finds nothing). Two of the three are questions for the founder about a difference from Go (CLAUDE.md: "Where Go leaves a behaviour open ... stop and report it"). Leaving out the metadata refusal is a difference from Go's documented behaviour (`filter_map.go:14-18`: "The stream fails if Apply changed that copy, whether or not it includes the event"), so it needs that entry before it is built.

Change: add the `TIDY.md` section the rows name, with the two founder questions, in the commit that holds the rows.

### F4. The closure impls lose type inference and rule out `&R`/`Box<R>` forwarding impls (`MAPPING.md:154`, `:162`, `:164`, `:167`, `:171`)

The rows implement each trait for every `F: Fn(&C, ...) -> Fut`. I compiled them. Two things follow that the rows do not say:

1. **A closure must name its reference argument types.** Callers pass a resolver where the bound is the trait, not `Fn`, for example to the client's constructor. There the compiler gets no expected signature, so `|actor, intent| async move { ... }` is refused with "implementation of `Fn` is not general enough". Only `|actor: &Ctx, intent: WriteIntent| ...` is accepted. `:162` says "A closure is a resolver" without this condition.
2. **Coherence.** `&F` and `Box<F>` implement `Fn` when `F` does. So the blanket impl conflicts with any later `impl<R: WriteScopeResolver<C>> WriteScopeResolver<C> for &R` (compiled: E0119, "conflicting implementations ... for type `&_`"), and the same holds for `Box<R>`. `Arc<R>` is still possible. The workspace already gives forwarding impls for `&C` and `Arc<C>` to slice A8's `Clock`, so this is a real limit on the API's future shape.

The usual Rust form of Go's `...Func` adapter is a wrapper constructor, as in `tower::service_fn` or `futures::stream::poll_fn`. It would be `write_scope_fn(f) -> WriteScopeFn<F>`, with the `Fn` bound on the function. The bound on the function lets an unannotated closure infer its higher-ranked signature (compiled), and it leaves `&R`, `Box<R>` and `Arc<R>` free. Either adopt that shape, or keep the blanket impls and say in the shared notes (`:154`) that closure arguments must be annotated and that `&R`/`Box<R>` forwarding is ruled out.

### F5. "An implementation writes it as `async fn`" holds only when `C: Sync` (`MAPPING.md:151-152`)

Each method returns `impl Future + Send` and takes `&C` with `C: ?Sized` and no `Sync` bound. An `async fn` body captures `&C`, and `&C` is `Send` only when `C: Sync`. So a generic implementation written as `async fn` is refused. Compiled: the row's own `impl<C> EventFilterMap<C> for NoFilterMap` (`:169`) written as `async fn` fails with "future returned by `filter_map` is not `Send` ... because `C` is not `Sync`". It compiles only as a plain `fn` whose future does not capture `C`. An implementation for one concrete `Sync` context type is fine.

Change: either bound the context `C: ?Sized + Sync` on the traits (the client needs `C: Sync` anyway to send its futures between tasks), or state in `:151-152` that a generic implementation written as `async fn` needs `C: Sync`.

### F6. `Error::EmptyScope` has no producer and its row says nothing about one (`MAPPING.md:160`)

`WriteGrant::new` returns `EmptyScope` (`:159`). Each resolver returns its own `Self::Error` (`:161`), and the client wraps that error (`:153`). No row says which operation returns `gotoes_authorise::Error::EmptyScope`. If the reason is that a resolver may use `gotoes_authorise::Error` as its error type, so that `WriteGrant::new(scope)?` works, say so. Otherwise the variant adds public API with no use (item 3).

### F7. "The client's prefix makes Go's text" depends on the resolver (`MAPPING.md:159`, `:160`, `:168`)

In Go the client writes `write authorisation failed: scope is required` itself, whatever the resolver does (`client.go:105-107`). The same holds for `read authorisation failed: <validateReadGrant's text>` (`client.go:67-69`). Under these rows the refusal comes from inside the resolver, as an `EmptyScope` or a `ReadFilterError`. The client then writes its prefix before the resolver's error's `Display`. The text is Go's only when the resolver returns that refusal unchanged, or in an error whose `Display` is its `Display`. A resolver that maps it into its own error with other text changes what callers see. That is the cost of decision 20's validated types, and I accept the shape, but the statement as written is unconditional.

Change: write "when the resolver returns the refusal as its error, or an error whose `Display` is the refusal's", in both rows.

## Checked, no finding

- `WriteIntent` (`:158`): `#[non_exhaustive]` with a reason, `new` with the two values Go's client always sets, and setters that read `""` as `None`, as `Filter::with_namespace` does. Go never sets `SchemaType` (`client.go:96-100`, `client_write_test.go:202-235`); the row reports this rather than settling it, subject to F3.
- `WriteGrant` (`:159`): a validated type in decision 20's form; private fields, so `#[non_exhaustive]` would add nothing; no `Default`, since a scope is required. `with_namespace("")` giving `None` matches `client.go:123`.
- `EmptyScope` (`:160`): `#[non_exhaustive]` error unit struct as `ZeroBackoff`; kind `Other`.
- The stamping (`:165`, crate-private) follows Go's order and fields, `client.go:115-125`: owner `Some(scope)`, origin replaced, namespace from the grant only when it has one, every other field kept.
- The resolver traits (`:161`, `:163`, `:166`): owned `WriteIntent` and borrowed context are justified; associated `Error` types follow decision 4 and slice A8.
- `NoFilterMap` (`:169`): an uninhabited enum, exhaustive with a stated reason.
- `EventFilterMap` (`:170`): taking metadata by shared reference and returning `Option<Box<RawValue>>` makes Go's run-time refusal (`filter_map.go:83-101`) impossible to write. This is a Rust-shaped answer to the same rule. `None` and `Some` replace Go's `(Event, bool)` pair. Go's test cases for the refusal move to `compile_fail` examples, which keeps them traceable.
- The crate-private `FilterMapError` (`:173`) writes the callback's text in `Display` and also returns the callback's error from `source()`. The workspace already does the same for `%w` (`PrepareError`, `MAPPING.md:189`).
- The `serde_json` dependency (`:174`) is already a public dependency of `gotoes` through `Event`'s default payload.
- The replaced client row (`:144`) lists the remaining Go items, apart from its `TIDY.md` reference (F3). `sanitiseStreamState` and `filterMapStream`'s ending after an error are left to the client slice by `:173`.
