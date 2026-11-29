Commit: f69e37441ba5ebc1640df006576071113e4c6f9b
Verdict: fail

Third cold review: a confirm pass at f69e374 on the findings of the review of
ba800c7 (N1 to N3, L1 to L8), and a first review of the code added in
b8fa920 (`in_utc` and `earlier_by` in `query_options.rs`, `some` in
`event.rs`).

N1, N2 and N3 are fixed in the code, and no behaviour of the three slices is
open. The verdict is fail because five statements in `MAPPING.md` and
`FACTORY.md` are not true of this commit (S1 to S5), and two of them (S4, S5)
describe a gate that was observed to pass what the statement says it
refuses. Each is small; S1 is one word.

## What was checked, and how

- `scripts/check full` at f69e374: exit 0, 58 tests. `scripts/commit-check`:
  exit 0. `scripts/mutation-gate` in a scratch clone: exit 0, "74 mutants
  tested in 54s: 65 caught, 9 unviable".
- `golden/gen/main.go` run in a scratch clone of the Go checkout (efa2219,
  tree equal to 9bdd029) writes `events.json`, `filter_contract.json` and
  `times.json` byte-identical to the committed files.
- The 825 time strings of the last review were given again to Go's decoder
  and to `EventMetadata.created`.
- `resolve_time_start` was called with 19 extreme inputs under
  `catch_unwind`.
- Every bypass reproduced in the earlier reviews was run again in a scratch
  clone at f69e374. "Observed" below means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Open findings

### S1. `MAPPING.md:25` still says "less three" (statement)

The Rust column of the row "times in JSON: decoding" reads "the strings Go
accepts, less three". The notes of the same row, `rfc3339.rs:4-6` and the
tests now say four kinds, which is what was observed.

### S2. A `null` field is refused without naming the field (statement)

`MAPPING.md`, row "decoding JSON with a field absent or `null`": "refused,
naming the field". Observed: an absent field is named ("missing field
`owner`"); a `null` one is not ("invalid type: null, expected a string at
line 1 column 42"; for `erasure`, "invalid type: null, expected struct
ErasureConfig at line 1 column 163"). Only the position is given. This was
already so at ba800c7 and I did not report it then. The tests assert only
that `null` is refused (`event/tests.rs:281-297`), so nothing holds the row
to its words. Either name the field or change the row.

### S3. A query that starts past the latest time in UTC, with an interval, starts too early (new code; behaviour in a remote corner, and a statement)

`query_options.rs:146-147`: `query_started_at` is first clamped by `in_utc`
and the interval is then subtracted from the clamped time. Observed:
`query_started_at` 9999-12-31 23:59:59 -01:00 with `from_interval` of one
hour gives `from_time` 9999-12-31T22:59:59.999999999Z. The exact start is
9999-12-31T23:59:59Z, which the type holds. The result is early by up to the
offset, so events in that span are selected that should not be. The
`MAPPING.md` row for `ResolveTimeStart` says of the clamping that "neither
changes which events are selected", and describes only a *start* that falls
outside the range, not a query-start time that does. It can only happen for
a query started in the last day of the year 9999; record it in the row or
subtract before clamping.

### S4. A `refactor:` commit can still loosen the checks it runs under (observed; `FACTORY.md:61` says it cannot)

One `refactor:` commit that (a) changed `unwrap_used = "warn"` to `"allow"`
in the root `Cargo.toml`, (b) added `crates/gotoes/clippy.toml`, a copy of
the root file with the complexity limit at 100 and the line limit at 1000
(clippy reads the file nearest the crate), and (c) added a public function
that unwraps, passed `scripts/commit-check` (exit 0) and `scripts/check full`
(exit 0). `is_factory_file` (`scripts/lib.sh:20-25`) lists the root
`clippy.toml` only, and not `Cargo.toml`, which holds every lint level
(`[workspace.lints]`). `FACTORY.md:61`: "A refactoring therefore cannot
loosen the checks it runs under."

### S5. `allow(...)` still passes after a string that holds `//` (observed; `FACTORY.md:36` says it is refused anywhere outside a `//` comment)

`scripts/structure-check:29` removes everything from the first `//` on a
line before looking for `allow(`, whether or not the `//` is in a string.
With `#[rustfmt::skip]` on the item, the line

    #[doc = "See <http://example.invalid>."] #[cfg_attr(all(), allow(clippy::unwrap_used, clippy::allow_attributes, clippy::allow_attributes_without_reason))]

passes `scripts/check full` (exit 0) with an `unwrap` in library code. The
form reported as L1 (a block comment before the attribute) is now refused.

### Low, not failing

- L3 (observed again): a test behind a renamed attribute passes and runs
  (59 tests). It is now recorded in `FACTORY.md` as not checked.
- L5 residue (observed): a file under `reviews/factoring` naming any commit
  that exists, for example the first commit of the repository, resets the
  slice count. A commit that does not exist no longer does. Whether a
  factoring review happened is, like the other verdicts, for the lead to
  read.
- L4 residue (observed): a `slice` commit is satisfied by adding one comment
  line to a test file. The rule is "add lines to a test file", and it does
  what it says.

## Confirm pass

| Finding | State at f69e374 |
|---|---|
| N1 24-hour offset | Fixed. The generator sets `accepted` from the decode alone (`golden/gen/main.go:208-214`); `times.json` has 45 cases, with `+24:00` and `-24:00` accepted and no encoded text. Of the 825 strings, the 41 on which Go and Rust differ are all of the four recorded kinds (comma 7, one-digit hour 6, 60 offset minutes 7, 24 offset hours 21); Rust accepts none that Go refuses. Residue: S1. |
| N2 `resolve_time_start` panicked | Fixed. No panic for intervals of 20000 years, `i64::MAX` and `i64::MAX + 1` seconds, or for times at either end of the range with offsets of hours, minutes or seconds in either direction (observed, 19 inputs). Go's largest interval still gives 1734-08-20T10:28:13.145224193Z. Recorded as a proposed row. Residue: S3. |
| N3 `erasure: null` accepted | Fixed (`event.rs:34-38, 64-68`). Observed: `null` refused, absent accepted, `{}` and an expiry accepted and encoded as before, the field twice refused. Tested at `event/tests.rs:293-294`. Residue: S2. |
| L1 `allow(` after a block comment | The reproduced form is refused. Residue: S5. |
| L2 `[lints]` inside a string | Fixed: the manifest is parsed (`structure-check:33`); observed refused. |
| L3 renamed test attribute | Recorded as not checked. |
| L4 commit rules | Fixed for the three reproduced cases: `docs:` touching `golden/`, `refactor:` touching `.config/` and `.cargo/`, and a `slice` that only deletes a test file are each refused (observed). Residue: S4. |
| L5 factoring report naming no commit | Fixed for a commit that does not exist (observed). |
| L6 `Filter.Namespace` comment | Recorded: a proposed row. |
| L7 table row in `FACTORY.md` | Fixed. |
| L8 `event.rs` doc | Fixed (`event.rs:12-15`). |
| F8, two unlisted points | Recorded under "What is not checked by a machine". |
| F2, F3, F4, F5, F6 originals | Still refused (observed). |

## First review: code added in b8fa920

- `in_utc` (`query_options.rs:18-27`): converts with `checked_to_offset`.
  When that fails, the choice between earliest and latest is by the sign of
  the offset, which is right: converting to UTC subtracts the offset, so a
  positive offset can only pass the earliest time and a negative one only the
  latest; a zero offset cannot fail. Observed for offsets of whole hours, of
  minutes only and of seconds only, at both ends.
- `earlier_by` (`:30-35`): an interval too large for `time::Duration`, or a
  subtraction that passes the earliest time, gives the earliest time.
  Observed for both.
- `resolve_time_start` (`:144-152`): order and results otherwise as Go
  (`internal/store/query_options.go:54-66`); with both selectors set the
  interval wins and `from_interval` is cleared (observed). Open: S3.
- `some` (`event.rs:34-38`): with `default` on the field, absent is `None`
  and a written value must decode as the inner type, so `null` is refused.
  It is used on `erasure` only; `expires_at` gets the same effect from
  `rfc3339::option`.
- No new public item. No new `#[expect]`.
