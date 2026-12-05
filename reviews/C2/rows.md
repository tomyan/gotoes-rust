Commit: 6f49422d9ac27ad1dc46faa9ccda5f66aad7c2bc
Verdict: pass

Second confirm pass, rows review (founder decision 24) of slice C2's rows: `MAPPING.md` Area C, the client row (`:144`) and the section "Write scope, origin, read scope and filter/map (slice C2)" (`:146-174`), with `TIDY.md` "2026-12-05, slice C2" (`:380-391`), at 6f49422. Earlier passes:
- 83103a0: fail, F1 to F7;
- ba476a7: fail, F8 and F9.

Go reference: gotoesdev/gotoes d9c89c7, `authorise/write_scope.go`, `read_scope.go`, `filter_map.go`, `client.go` and their tests. No code is reviewed. The draft code in the working tree under `crates/gotoes-authorise` was ignored, and the gate was not run. "Compiled" below means I compiled the rows' signatures in a stand-in crate (cargo 1.97, edition 2024, `Box<str>` for `Box<RawValue>`, no dependencies). Between ba476a7 and 6f49422, `MAPPING.md` and `TIDY.md` change only in the `ReadScope` row and the line citations (`git diff ba476a7 6f49422 -- MAPPING.md TIDY.md`).

## Findings of the first pass (83103a0), resolved at ba476a7 and unchanged since

- **F1 (`ReadScope` with no filter/map for a real `M`): resolved.** `ReadScope::new` and `From<ReadGrant>` are defined for every `M` (`:168`).
- **F2 (`from_params` and a namespace `Some("")`): resolved.** `None` and `Some("")` both give `None` (`:158`).
- **F3 (`TIDY.md` entries missing): resolved.** `TIDY.md:380-391` holds items 1 to 3, and the rows cite them by number.
- **F4 (blanket `Fn` impls): resolved.** The rows use the wrapper constructors `write_scope_fn`, `origin_fn`, `read_scope_fn` and `filter_map_fn`. Compiled: unannotated closures are accepted, and a forwarding `&R` impl does not conflict.
- **F5 (`async fn` needs `C: Sync`): resolved.** The traits are bounded `C: ?Sized + Sync`, and the reason is stated (`:152`).
- **F6 (`Error::EmptyScope` has no producer): resolved.** The row says the variant is for a resolver whose error type is `gotoes_authorise::Error` (`:160`).
- **F7 ("the client's prefix makes Go's text"): resolved.** The "Errors" note states the condition (`:153`).

## Findings of the first confirm pass (ba476a7)

- **F8 (`ReadScope::new(grant).with_filter_map(f)` did not compile): resolved.** `:168` now gives `with_filter_map(self, filter_map: M) -> Self`. Compiled with exactly that signature:
  - `ReadScope::new(grant).with_filter_map(Redact)` works;
  - `ReadScope::new(grant).with_filter_map(filter_map_fn(...))` works;
  - a resolver that gives one subscriber no filter/map and another a `Redact` works, with unannotated closures;
  - a scope with no filter/map still needs the type named (`let scope: ReadScope = ReadScope::new(grant)`).

  The row's corrected sentence matches this: "`with_filter_map` keeps the type, so `ReadScope::new(grant).with_filter_map(f)` fixes `M` as `f`'s type", and `M` is named only "where nothing fixes `M` (a scope with no filter/map whose type nothing else names, such as a closure resolver's)".
- **F9 (line citations into `client.go`): resolved.** I checked each citation in the section and in `TIDY.md` "2026-12-05, slice C2" against `client.go` at d9c89c7:

| Citation | What it cites | Lines at d9c89c7 |
|---|---|---|
| `96-126` (`:148`) | `AddEvent`'s intent and stamping | 96-126, up to the store call |
| `96-100` (`:158`, `TIDY.md:384`) | the `WriteIntent` literal | 96-100 |
| `115-125` (`:165`) | the actor check and stamping | 115-125 |
| `123-125` (`:159`) | the namespace override | 123-125 |
| `65,68,72,103,113` (`:153`) | each prefixed wrap | 65, 68, 72, 103, 113 |
| `67-69,105-107` (`:153`) | Go's own refusal texts | 67-69, 105-107 |
| `59-61,92-94,108-110` (`TIDY.md:390`) | the resolver-is-required checks | 59-61, 92-94, 108-110 |

The other citations were already right: `81`, `106`, `67`, and `filter_map.go:14-18,80-98`.

No new finding. I re-read every public row of the section at 6f49422 for idiom (item 4), and checked items 2 and 3 where a row states behaviour.

## Observations (no change asked of this slice)

- The coordinator has noted for the client slice that `TIDY.md:387` plans the client's prefixes as variants of `gotoes_authorise::Error`. Decision 43 asks that `Error` pass the held error's `Display` through unchanged. The client slice's rows need to say how the two fit.
- The cold review of the built slice should check:
  - that `from_params` maps `Some("")` to `None`, with a test;
  - that the wrappers' `Debug` has no bound on the closure;
  - that the `compile_fail` examples named at `:172` fail for the reason given (metadata borrowed, not owned), not for an unrelated error.
