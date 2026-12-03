Commit: 44daeab9b905eb898e69136d1999602a2e9e63a3
Verdict: fail

Rows review (founder decision 24) of slice I4's proposed rows, `gotoes-authorise`, `MAPPING.md` Area C "Read-filter rules" as changed by 44daeab (diff against 44daeab^). Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go` and `authorise/client.go:55-84`. No code exists yet, so the gate was not run.

Rows checked: `MAPPING.md:103` (MAX_BRANCHES), `:104` (MAX_SELECTOR_VALUES), `:105` (ReadGrant), `:106` (ClientFilters), `:107` (ReadGrant::narrow), `:110` (ReadFilterError), `:111` (FilterSource), `:112` (Selector), `:113` (Error).

The rules and their order, as the rows state them, match Go: grant count (none, then more than 64), then per filter the selector limits, an owner present, no owner empty or `*` (`filters.go:19-41`); client count, then per filter no owners, then selector limits (`filters.go:43-56`); selector order owners, schema types, aggregate IDs (`filters.go:63-65`); intersection order, the `> 64` check after each append, and the empty refusal (`filters.go:83-98`). The Display texts stated for `BranchLimit` match `filters.go:24` and `:45`. Private fields with no `#[non_exhaustive]` on `ReadGrant` and `ClientFilters` is correctly reasoned. `ClientFilters: Default` and no `Default` on `ReadGrant` match what each accepts.

## Findings

### F1. `gotoes_authorise::Error` commits to `Clone, PartialEq, Eq` although it will have to hold foreign errors (`MAPPING.md:113`)

The row says the later slices of area C return `Error`. What those slices port includes errors the crate does not own: `client.go:63-66` wraps the read-scope resolver's error with `%w` (`read authorisation failed: %w`), and the write path wraps resolver errors the same way. A Rust variant that keeps such an error as its `source()` holds a `Box<dyn Error + Send + Sync>` or `Arc<dyn Error + Send + Sync>`, and neither has `PartialEq`/`Eq` (and `Box` has no `Clone`). `#[non_exhaustive]` lets a variant be added, but it does not let a derived trait be removed: dropping `PartialEq`, `Eq` or `Clone` later breaks every caller that compares or clones the error. The workspace has already met this: decision 23 (c) took `PartialEq` off `ReaderErrorCause` so that it could keep the driver's error as `source()`. Either derive only `Debug` on `Error` (with `Clone` only if the row decides on an `Arc` for foreign causes, as 23 (c) did), or the row states why `Error` will never hold a foreign error. `ReadFilterError` itself can keep its derives: it holds only values the crate makes.

### F2. `ReadGrant::narrow` returns `Vec<Filter>`, not a `ReadGrant`, and the row leaves out Go's check of the result (`MAPPING.md:107`)

Go's one caller validates the intersection as a read grant: `client.go:71-73`, `validateReadGrant(effective)`, refused as `read authorisation failed: invalid effective scope: %w`. The row cites `client.go:67` for the check of the grant and says nothing about this second check, so the next slice has no record of it. The result of `narrow` is always a valid grant under the rows' own rules: it is non-empty (`filters.go:96`), has at most 64 filters (`:91`), each filter's owners are the granted filter's (`:121`, already non-empty, concrete and at most 100), and each of its schema types and aggregate IDs is the granted list, the requested list (at most 100, `ClientFilters` being validated) or a de-duplicated subset of the granted list (`:155-179`). Returning `Vec<Filter>` throws away what decision 20 exists to carry: the effective scope is a grant, and the type should say so (it is also what the authorised client passes on as its scope, in place of re-running `ReadGrant::try_from`). Either return `ReadGrant` and state in the row that this holds Go's `client.go:71-73` check by construction (with the argument above, so the cold review can test it), or keep `Vec<Filter>` and state that the caller validates the result as Go's does, with Go's `invalid effective scope` context.

### F3. `Error`'s `Display`/`source()` arrangement departs from idiom finding W-4 as adopted, without the founder (`MAPPING.md:113`)

W-4's replacement (`reviews/idiom/2026-12-03-b4b35f6.md:19`) is variants that wrap the per-operation types "and return them from `source()`". Decision 22 adopts each finding "as the review recommends", and has the lead ask the founder where the lead disagrees. The row does the opposite: `Display` writes the wrapped error's text and `source()` skips the wrapped error and returns its source (a transparent wrapper). That is a defensible Rust shape, and the row gives a reason, but it is a departure from an adopted finding that the row settles by itself. Go itself is not transparent here: its caller adds context (`read authorisation failed: %w`, `client.go:66,70`), which is the shape W-4 describes (own text, inner error as `source()`). Follow W-4, or record the departure as an item for the founder and keep the row `proposed` until it is answered.

### F4. `FilterSource` names a field called `list` (`MAPPING.md:110`, `:111`)

The row renames C-3's field `source` to `list` so that it does not read as `Error::source`, but keeps the enum name `FilterSource`, so the field and its type now name the same thing two ways (`list: FilterSource`). The reason given for the field applies equally to the type's name. Name the enum for what the row says it is ("whose list a refusal is about"), e.g. `FilterList { Grant, Client }`, so the field and its type agree.

## Observations (no change asked)

- `TIDY.md` ("2026-12-03, idiom review b4b35f6", item 4) orders I4 after I1, for the shared error trait. The brief says I1 is not on `main` and the `Error` row says it implements the trait "when it is". That trait has a `kind()` returning a kind enum (decision 4), so `Error` will change again in I1 or later; building I4 first is the lead's sequencing choice, recorded here so the cold review of the built slice does not mistake it for an omission.
- The section introduction (`MAPPING.md:99`) says slice I4 "replaced" the three functions; the rows are proposed and nothing is built. Correct it to the present state when the slice lands, if the code differs.
