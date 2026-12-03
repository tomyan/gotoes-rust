Commit: ac3a639ce1cd74c201aee5aaf97808740b44f7cc
Verdict: pass

Confirm pass, rows review (founder decision 24) of slice I4's rows, `gotoes-authorise`, `MAPPING.md` Area C "Read-filter rules", at ac3a639. Earlier passes: 44daeab (fail, F1 to F4) and db46fcc (fail, F5). Go reference: gotoesdev/gotoes d9c89c7, `authorise/filters.go` and `authorise/client.go`. No code exists yet, so the gate was not run. Between db46fcc and ac3a639, the only change to `MAPPING.md` is the wording of F5 (`git diff db46fcc ac3a639 -- MAPPING.md`, one line).

## Earlier findings, checked against ac3a639

- **F1 (`Error` derives), resolved.** `MAPPING.md:113`: `gotoes_authorise::Error` derives only `Debug`. The row gives the reason: the later slices wrap the resolvers' errors (`client.go:63-66`).
- **F2 (`narrow`'s result), resolved.** `MAPPING.md:107`: `ReadGrant::narrow(&self, by: &ClientFilters) -> Result<ReadGrant, ReadFilterError>`. The row cites Go's second check correctly (`client.go:74-75`, "invalid effective scope"). Its argument that the check cannot fail holds against `filters.go:91,96,121,155-179`: the result is not empty, has at most 64 filters and takes the granted owners, and each of its schema-type and aggregate-ID lists is the client's validated list, the granted list, or a de-duplicated part of the granted list.
- **F3 (`Error`'s `Display` and `source()`), resolved.** `MAPPING.md:113`: `source()` returns the wrapped `ReadFilterError`, as W-4 says, and `Display` writes its own text, `read filters refused`.
- **F4 (`FilterSource` against the field's name), resolved.** The field is `from: FilterSource` (`MAPPING.md:110`).
- **F5 (the stated origin of the name `FilterSource`), resolved.** The note now says the name comes from "idiom finding C-3 and `TIDY.md`'s plan for slice I4". That is true: see `reviews/idiom/2026-12-03-b4b35f6.md:72` and `TIDY.md:208`.

No new finding. I re-read each public row of the section at ac3a639 (`MAPPING.md:103-107`, `:110-113`) for idiom, and checked them against items 2 and 3.

## Observations (no change asked)

- When a later area C slice ports `QueryEventsWithError`, it must give Go's texts: `read authorisation failed: ...` and `read authorisation failed: invalid effective scope: ...` (`client.go:65-75`). It cannot rely on `Error::ReadFilter`'s `Display`.
- `TIDY.md` orders I4 after I1. `Error` implements the shared trait of decision 4 when I1 lands, so its row changes again then.
- The cold review of the built slice should confirm that the tests check every result of `narrow` against the grant rules, as row `:107` says they do.
