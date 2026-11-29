Commit: ba800c7630e611792bf48451eac65849db6757ff
Verdict: fail

Cold review at ba800c7 (base b9690d5): a confirm pass on the findings of
`reviews/A2/cold.md` (A1 to A7, F1 to F11), a first review of slices A3
(filters) and A4 (query options), and a review of the new `rfc3339` module.

Three findings are open that change behaviour or the truth of a statement
(N1, N2, N3). The rest of what is open is low and listed at the end.

## What was checked, and how

- `scripts/check full` at ba800c7: exit 0, 41 tests, no usage error in the
  output.
- `scripts/commit-check` on the repository: exit 0. `scripts/mutation-gate`
  in a scratch clone at ba800c7: exit 0, "72 mutants tested in 47s: 65
  caught, 7 unviable".
- Go reference: `/home/user/gotoes` at efa2219, tree equal to 9bdd029.
  `golden/gen/main.go` run in a scratch clone of it writes `events.json`,
  `filter_contract.json` and `times.json` byte-identical to the committed
  files.
- Times: 825 strings (28 zone forms by 15 fraction forms, 22 dates by 18 times
  of day, and odd strings) were given to Go's `time.Time` JSON decoder
  (go1.24.7) and to `EventMetadata.created` here, and the results compared.
- Every bypass reproduced in the first review was run again in a scratch
  clone at ba800c7. "Observed" below means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

Public surface: `Filter`, `OWNER_WILDCARD`, `Filter::matches`,
`matches_filters`, `QueryOptions`, `QueryOptionsError`, `validate`,
`resolve_time_start`, `at_least_target` are each a proposed row of
`MAPPING.md` and match it. The one `#[expect]` (`rfc3339.rs:96`,
`clippy::ref_option`) has a true reason: serde's `with` passes `&Option<T>`.

## Open findings that fail the review

### N1. Go's decoder accepts an offset of 24 hours; the reference file says it does not, and the difference is not recorded (rfc3339; statement and unrecorded difference)

Observed: Go decodes `"2026-11-29T10:15:30+24:00"` (and `-24:00`, `+24:60`)
without error. Go then fails to *encode* the decoded time ("timezone hour
outside of range [0,23]"). `golden/gen/main.go:201-208` sets `Accepted` only
when the decode and the encode both succeed, so `golden/times.json` records
`+24:00` as `accepted: false`. Rust refuses it at decode.

So these statements are false for that input:
- `golden/gen/main.go:141`: "whether Go accepts it"; `:149`: "which time
  strings Go's decoder accepts".
- `MAPPING.md`, "times in JSON: decoding": "`golden/times.json` records, for
  39 strings, whether Go's `time.Time` decoder accepts each. Rust accepts the
  same ones except three". There are four kinds: comma, one-digit hour,
  60 offset minutes, and 24 offset hours.
- `crates/gotoes/src/rfc3339.rs:4-6` and `rfc3339/tests.rs:1-2, 19-21` say the
  same "three".

In the 825-string comparison every difference between Go and Rust is one of
those four kinds (42 strings); there is no string Rust accepts and Go
refuses, and for every string both accept the encoded text is the same. The
decoder itself is therefore as the rows describe, apart from this fourth
kind. Fix: record it (row, module comment, test list), and either name the
field for what it is (decoded and encoded again) or record the decode result
separately.

### N2. `resolve_time_start` panics for values its types admit (A4; behaviour, failure not handled)

`crates/gotoes/src/query_options.rs:119` (`query_started_at.to_offset(UTC) -
interval`) and `:121` (`from_time.to_offset(UTC)`). Observed, with
`query_started_at` 2026-11-29T10:15:30Z:
- `from_interval: Some(Duration::from_secs(20000 * 365 * 86400))`: panic;
- `from_interval: Some(Duration::from_secs(i64::MAX as u64))`: panic;
- `from_time: Some(9999-12-31 23:59:59 -01:00)`: panic.

Go's `ResolveTimeStart` (`internal/store/query_options.go:54-66`) cannot
panic: a `time.Duration` is at most about 292 years, and `Add` and `UTC` do
not fail. With Go's largest duration Rust returns a time (1734-08-20), as Go
does. The `MAPPING.md` row for `QueryOptions` records that the Rust interval
cannot be negative; it does not record that it can be larger than any Go
interval, nor what happens then. The clippy lints against `unwrap`, `expect`
and `panic!` do not see a panic inside an arithmetic operator. No test
covers it. What a too-large interval should do (an error from `validate`,
or the earliest time) is not the port's to decide.

### N3. `erasure: null` is accepted; the row says a `null` field is refused (A2 confirm; statement)

Observed: `"erasure":null` decodes to `erasure: None` (`event.rs:55-56`, an
`Option` field with no `deserialize_with`). The `MAPPING.md` row "decoding
JSON with a field absent or `null`" says `null` is refused and lists
`erasure` only among fields that may be *absent*. `"erasure":{"expires_at":null}`
and `"agent":null` are refused (observed), so `erasure` is the one field
where `null` is taken. Go accepts all three. Either refuse it or say so in
the row and in the doc comment at `event.rs:33-34`.

## Confirm pass: slice A2 findings

| Finding | State at ba800c7 |
|---|---|
| A1 times Go refuses were accepted; leap second changed | Fixed. `rfc3339.rs` refuses lower-case `t`/`z`, a space, a 60th second (observed over 825 strings). The comma, one-digit hour and 60 offset minutes are recorded as a proposed row. Residue: N1. |
| A2 refusals beyond the approved row | Recorded: proposed rows for `null`, a field twice, field-name case, lone surrogate. Residue: N3. |
| A3 absent `data` accepted for an `Option` payload | Fixed (`event.rs:21-29`); observed "missing field `data`" for `Event<Option<Value>>`. Recorded row. |
| A4 encoding differences not stated | Recorded: white space in a raw payload (`EventMetadata` row), offset seconds and year (`times in JSON: encoding` row). |
| A5 reference files use `Event[json.RawMessage]` | Recorded in the `gotoes.Event` row as a decision. |
| A6 no mutant for a declarative slice | Recorded as a known limit (`FACTORY.md`, "What is not checked by a machine"). The gate still prints nothing to say it made zero mutants. |
| A7 statements ahead of the code | Fixed: `lib.rs:1`, the crate description, the first paragraph of `MAPPING.md`; `macros` is now a dev-dependency feature. |

## Confirm pass: factory findings

| Finding | State at ba800c7 |
|---|---|
| F1 pre-build always failed, ignored | Fixed (`scripts/check:31-41`); the run shows no usage error and each failure is returned. |
| F2 `cfg_attr(..., allow(...))` passed | The reproduced bypass is refused (observed: structure fails). Still open in one form, L1. |
| F3 crate without `[lints]` | The reproduced bypass is refused (observed). Residue L2. |
| F4 test spellings | The three reproduced spellings are refused (observed). Residue L3. |
| F5 `factory:` could change code; merges unchecked | `factory:` touching `crates/` is refused (observed). A merge must be `merge:` (observed: a bad subject on a merge is refused); what a merge changes is recorded as not checked. The by-reading parts are still open, L4. |
| F6 review lines read from anywhere | Fixed (observed: refused; reports with the two lines first pass). |
| F7 any commit under `reviews/factoring` reset the count | A file with no `Commit:` first line no longer resets it (observed). Residue L5. |
| F8 `main` can move without `merge-slice` | Recorded as not checked. Not recorded: that `golden/` matches the generator's output, and that the ID given to `merge-slice` is the slice in the commits. |
| F9 hooks checked the working tree | Fixed by reading (`hooks/pre-commit:4-7`, `hooks/pre-push:4-14`); not run, since installing the hooks is not allowed here. |
| F10 `gen-golden` | Fixed by reading (`gen-golden:14-15, 18-23`); not run. |
| F11 smaller points | Fixed: `--no-tests=fail`, the unused profile removed, timeouts on docs and dependencies. Test-file naming is recorded as not checked. |

## First review: slice A3 (filters)

`crates/gotoes/src/filter.rs` against `internal/store/filter_match.go` and
`store.go:82-88`: no difference found.

- `Filter::matches` (`filter.rs:30-39`) evaluates the five conditions of
  `MatchesFilter` (`filter_match.go:30-36`) in the same order with the same
  empty-means-any rules; `matches_owner` is `matchesOwners`; `matches_any` is
  `matchesAny`; `matches_filters` is `MatchesFilters`, with no filters
  selecting every event.
- The test over `golden/filter_contract.json` (5 fixtures, 15 cases) passes,
  and the file is what Go writes.
- The mutation gate made mutants in this file and all were caught.

Low, L6: the Go comment on `Filter.Namespace` (`store.go:84`, "Required if
filter is provided") disagrees with `MatchesFilter`, which takes an empty
namespace to match every namespace, as Rust does. The `Owners` comment has a
row that reports the same kind of disagreement as a Go finding; `Namespace`
has none.

## First review: slice A4 (query options)

`crates/gotoes/src/query_options.rs` against
`internal/store/query_options.go` and `store.go:27-79`:

- `validate` (`:84-97`): the same four rules in Go's order
  (`query_options.go:19-49`); a set `latest_n` of 0 counts, as Go's non-nil
  pointer does.
- `Display` (`:56-72`): each text is Go's, character for character
  (`query_options.go:10-12, 46`).
- `resolve_time_start` (`:117-124`): interval first, then `from_time` to UTC,
  `from_interval` cleared, as Go (`:54-66`). Observed: a start time with an
  offset and both selectors set gives the UTC time less the interval. Open:
  N2.
- `at_least_target` (`:130-133`): as Go (`:72-81`).
- `DisableNotifications` left out, `latest_n: Option<u32>`, the unsigned
  interval and "max 100" are each recorded rows.

## Review: `rfc3339` module

- `parse` (`rfc3339.rs:23-33`): the shape check is on bytes after
  `split_at_checked`, so a string with a multi-byte character where a digit
  belongs is refused and cannot split inside a character (observed with `é`
  and non-ASCII digits in several positions: refused, no panic).
- Fraction: `.` and at least one digit; digits past the ninth dropped
  (observed equal to Go with 10 and 12 digits).
- Ranges (month, day, leap day, hour 24, minute 60, year 0000 and 9999,
  offsets to 23:59) agree with Go on every string tried.
- Encoding agrees with Go for every string both accept.
- `option::deserialize` refuses `null` for `expires_at` (Go takes it as no
  expiry); this is covered by the "absent or `null`" row.
- Open: N1.

## Low findings still open (none fails the review by itself)

- L1 (observed). `scripts/structure-check:29` matches `allow(` only on a line
  with no `/` before it. With `#[rustfmt::skip]` on the item,
  `/* why */ #[cfg_attr(all(), allow(clippy::unwrap_used, clippy::allow_attributes, clippy::allow_attributes_without_reason))]`
  passes `scripts/check full` (exit 0) with an `unwrap` in library code. By
  reading, any attribute with a `/` in a string before `allow(` on the same
  line passes too. `FACTORY.md` says "`allow(...)` is refused in any
  attribute".
- L2 (observed). `structure-check:33` accepts a manifest in which
  `[lints]` / `workspace = true` is text inside a multi-line string; that
  crate is then not linted and the gate passes.
- L3 (observed). A test attribute under another name passes the structure
  check and runs: `use core::prelude::v1::test as check;` then `#[check]`
  in `lib.rs` (42 tests instead of 41, gate exit 0).
- L4 (observed). The commit rules pass: a `docs:` commit that changes
  `golden/times.json` (a test file to `is_test_file`, and refused to
  `factory:`, `refactor:` and `tidy:`); a `refactor:` commit that changes
  `.config/nextest.toml` and `.cargo/mutants.toml` (it added
  `exclude_re = [".*"]`, which stops every mutant); a `slice` commit whose
  only test change is deleting a test file. `FACTORY.md` does not list
  these among what is not checked.
- L5 (observed). A file added under `reviews/factoring` whose first line is
  `Commit: ` and forty zeros resets the slice count. The commit named is not
  checked to exist or to be an ancestor of HEAD.
- L6. The Go comment on `Filter.Namespace` (above).
- L7. `FACTORY.md:58`: the `merge: ...` row of the commit-rules table is not
  indented with the rest, so the table breaks there when rendered.
- L8. `crates/gotoes/src/event.rs:14`: "The JSON form is the one Go's
  `event.Event` encodes to" is unqualified; `MAPPING.md` now carries the
  qualifications (compact payloads, string escaping).
