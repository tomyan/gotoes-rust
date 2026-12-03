Commit: db46fcc5e1a86dae333a6e7985e9de7d0da5d1cb
Verdict: fail

Confirm pass, rows review (founder decision 24) of slice I4's rows, `gotoes-authorise`, `MAPPING.md` Area C "Read-filter rules", at db46fcc (diff against 44daeab, the commit of the first pass). Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go` and `authorise/client.go`. No code exists yet, so the gate was not run.

## Earlier findings, checked against db46fcc

### F1 (`Error` derives): resolved

`MAPPING.md:113` now derives only `Debug` on `gotoes_authorise::Error` and gives the reason: the later slices wrap the resolvers' errors (`client.go:63-66`, checked: line 65 wraps the resolver's error with `%w`). `ReadFilterError` keeps `Clone, PartialEq, Eq`, which is sound because it holds only values the crate makes.

### F2 (`narrow`'s result): resolved

`MAPPING.md:107` now returns `Result<ReadGrant, ReadFilterError>`. The row cites Go's second check at `client.go:74` (checked: line 74 is `validateReadGrant(effective)`, and line 75 wraps it as `invalid effective scope`. My first pass cited 71-73, which was wrong). The row's argument that the check cannot fail holds against `filters.go`:
- the result is not empty (`:96`) and has at most 64 filters (`:91`);
- its owners are the granted filter's (`:121`), which `ReadGrant` has already checked;
- each schema-type and aggregate-ID list is the requested list when the granted one is empty, which `ClientFilters` limits to 100, or else the granted list, or a de-duplicated part of the granted list (`:155-179`).

The row also says tests check every result against the grant rules, which the cold review of the built code can confirm.

### F3 (`Error`'s `Display` and `source()`): resolved

`MAPPING.md:113` now follows W-4: `source()` returns the wrapped `ReadFilterError`, and `Display` writes its own text, `read filters refused`, so each text appears once in the chain. This is also the shape of Go's caller, which adds its own context and wraps the inner error (`client.go:68,72`).

### F4 (`FilterSource` against the field's name): resolved in substance, but the row's reason is untrue

The field is now `from: FilterSource` in `BranchLimit` and `SelectorLimit` (`MAPPING.md:110`). It reads naturally and no longer clashes with `Error::source`, so I withdraw the naming point. New finding F5 below concerns the reason the row gives for keeping the name.

## Finding

### F5. The row says decision 20 names `FilterSource`, but decision 20 does not (`MAPPING.md:110`)

The note says "the enum keeps the name `FilterSource` that decision 20's plan gives it". Decision 20 (`PLAN.md` section 10) covers idiom finding C-1 only: `ReadGrant`, `ClientFilters` and `narrow`. It does not mention `FilterSource`, and neither does any other part of `PLAN.md` (I searched it at db46fcc). The name comes from idiom finding C-3 (`reviews/idiom/2026-12-03-b4b35f6.md:72`), which decision 22 adopts. `TIDY.md` ("2026-12-03, idiom review b4b35f6", item 4) plans it into slice I4 as a separate point from decision 20 (`TIDY.md:208` at db46fcc). The fix is a wording change only: "the name `FilterSource` that idiom finding C-3 and `TIDY.md`'s plan for slice I4 give it".

## Observations (no change asked)

- `Error`'s `Display` text `read filters refused` is new; Go has no matching type. When a later area C slice ports `QueryEventsWithError`, Go's texts are `read authorisation failed: ...` and `read authorisation failed: invalid effective scope: ...` (`client.go:65-75`). That slice must give those texts, and the authorised client's error, their own form. It cannot rely on this variant's `Display`.
- The sequencing point from the first pass still stands: `TIDY.md` orders I4 after I1, and the `Error` row says it implements the shared trait when the trait lands.
- The section introduction (`MAPPING.md:99`) now says "replaces"; resolved.
