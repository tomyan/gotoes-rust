Commit: 441bd1328bb0350c99cc5871d997f572788f8028
Verdict: pass

Fifth cold review: a confirm pass at 441bd13 on the two findings open at
5e1b1c6 (S6, G1), and a first review of the code changed in ddd45ff and
441bd13.

S6 is fixed and G1 is recorded. I have no finding that changes behaviour,
public API or the truth of a statement. What remains is known limits that
`FACTORY.md` records, and differences from Go that `MAPPING.md` records as
proposed rows awaiting the founder.

## What was checked, and how

- `scripts/check full` at 441bd13: exit 0, 73 tests. `scripts/commit-check`:
  exit 0. `scripts/mutation-gate` in a scratch clone: exit 0, "78 mutants
  tested in 2m: 70 caught, 8 unviable".
- `git diff 5e1b1c6 441bd13` is empty for `scripts/`, `.github/`, `.config/`,
  `.cargo/`, `Cargo.toml`, `clippy.toml`, `deny.toml`, `golden/`, and for
  `event.rs`, `rfc3339.rs`, `filter.rs` and `lib.rs`. The gate, the
  reference files and those sources are therefore as reviewed at 5e1b1c6,
  where the reference files were regenerated from Go and found identical,
  the 825 time strings were compared with Go, and every earlier bypass was
  re-run. Those were not run again.
- `resolve_time_start` was called with 29 inputs under `catch_unwind`, each
  with the exact answer worked out beforehand, and the offset of each result
  was checked.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Confirm pass

| Finding | State at 441bd13 |
|---|---|
| S6 start early at the earliest end of the range | Fixed. Observed: `query_started_at` -9999-01-01 00:30 -01:00 with an interval of 45 minutes gives -9999-01-01T00:45:00Z, the exact start. The S3 case (one hour before 9999-12-31 23:59:59 -01:00) still gives 9999-12-31T23:59:59Z. Both ends are tested (`query_options/resolve_tests.rs:104-130`). `MAPPING.md:51` now says the start is computed as an instant and is exact whenever it is a time the crate holds, which is what was observed. |
| G1 two spellings of `allow` pass the gate | Recorded at `FACTORY.md:96` under "What is not checked by a machine", naming both forms and saying the cold reviewer reads for it. I read for it: no `allow` in any spelling, and no macro that takes a lint level, in `crates/` at this commit. |

## First review: `query_options.rs` as changed in ddd45ff and 441bd13

`resolve_time_start` (`:142-150`) now takes the Unix timestamp of the time
in nanoseconds, subtracts the interval's nanoseconds, and makes a UTC time
from the result with `utc_at` (`:20-27`), which clamps only when the result
is outside what the type holds.

- No overflow. The timestamp of any `OffsetDateTime` is below 4e20 in size
  and `Duration::MAX` is about 1.8e28 nanoseconds; their difference is far
  inside an `i128`. The comment on `nanoseconds` (`:29-33`) says its fallback
  is never used, and that is so: `Duration::MAX.as_nanos()` converts.
- No panic (observed), including `Duration::MAX` from the present and from
  the latest time, `i64::MAX + 1` seconds, and times at either end of the
  range with offsets of one second and of 25:59:59 in both directions.
- Exact at both ends (observed). The earliest and the latest time are
  returned as themselves; one nanosecond before the latest is
  23:59:59.999999998; one nanosecond before the earliest, and an interval
  that lands exactly on the earliest, give the earliest; a time one second
  past the latest by its offset gives the latest, and one second inside it
  gives 23:59:58.999999999.
- The clamp's direction is by the sign of the instant (`:21-25`, the
  refactor in 441bd13). That is right: the earliest time held has a negative
  timestamp and the latest a positive one, so an instant that is out of range
  and negative is before the earliest, and otherwise after the latest.
- The result is in UTC in every case (observed), as Go's
  (`internal/store/query_options.go:54-66`).
- As Go otherwise: with both selectors set the interval wins and
  `from_interval` is cleared; with neither set the options are unchanged;
  Go's largest interval from 2026-11-29T10:15:30Z gives
  1734-08-20T10:28:13.145224193Z; an interval of 60 s from a start at +02:00
  gives the UTC time less 60 s; a time before 1970 with a fraction is kept
  exactly.
- The doc comment (`:137-140`) and the `MAPPING.md` row say what the code
  does. No public item changed. No `#[expect]` added.

## Known limits and proposed rows (none is a finding)

- `FACTORY.md`, "What is not checked by a machine": a lint relaxed by `allow`
  split across lines or passed to a macro; a test behind a renamed
  attribute; that `golden/` is what the generator writes; what a merge
  commit changes; that `main` moves only through `merge-slice`; the list of
  gate files only a `factory:` commit may change is not proven complete.
- `MAPPING.md`: every difference from Go found in these reviews is a
  proposed row: the four kinds of time string Go accepts and Rust refuses;
  refusal of absent, `null`, repeated and differently-cased fields and of a
  lone surrogate; the raw payload kept byte for byte; string escaping; the
  unsigned interval and `latest_n`; clamping of a query start outside the
  range the time type holds. They await the founder's approval.
