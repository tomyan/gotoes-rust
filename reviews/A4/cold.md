Commit: 5e1b1c6a5866db08a2172e259774e2475387fe3d
Verdict: fail

Fourth cold review: a confirm pass at 5e1b1c6 on the findings of the review
of f69e374 (S1 to S5 and three residues), and a review of the code changed
in c3022a4.

S1, S2, S4 and S5 are fixed, and S3 is fixed for the case reported. Two
findings are open. S6 is the mirror of S3 at the other end of the time
range, where the `MAPPING.md` row is still untrue; that is what fails this
pass. G1 is a gap in the `allow` check that is not recorded.

## What was checked, and how

- `scripts/check full` at 5e1b1c6: exit 0, 66 tests. `scripts/commit-check`:
  exit 0. `scripts/mutation-gate` in a scratch clone: exit 0, "74 mutants
  tested in 52s: 65 caught, 9 unviable".
- `golden/gen/main.go` run in a scratch clone of the Go checkout (efa2219,
  tree equal to 9bdd029) writes all three reference files byte-identical to
  the committed ones.
- The 825 time strings were given again to Go's decoder and to
  `EventMetadata.created`: 41 differ, all of the four recorded kinds (comma
  7, one-digit hour 6, 60 offset minutes 7, 24 offset hours 21); Rust accepts
  none that Go refuses.
- `resolve_time_start` was called with 16 inputs at and near both ends of
  the time range under `catch_unwind`: no panic.
- Every bypass reproduced in the earlier reviews was run again in a scratch
  clone at 5e1b1c6, and two new spellings of `allow` were tried. "Observed"
  below means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Open findings

### S6. The S3 fix leaves the same error at the earliest end of the range (behaviour in a remote corner; the `MAPPING.md` row is untrue of it)

`crates/gotoes/src/query_options.rs:148` now subtracts first:
`in_utc(earlier_by(query_started_at, interval))`. `earlier_by` (`:32-37`)
subtracts in the time's own offset, and gives the earliest time when that
subtraction leaves the range. For a time west of UTC the local form leaves
the range before the UTC form does.

Observed: `query_started_at` -9999-01-01 00:30 -01:00 (01:30 UTC) with
`from_interval` of 45 minutes gives `from_time` -9999-01-01T00:00:00Z. The
exact start is -9999-01-01T00:45:00Z, which the type holds. With an interval
of zero the same start time gives 01:30Z, correctly.

`MAPPING.md:51` says: "The interval is subtracted first and the result
converted to UTC. A start that would then fall before the earliest time is
the earliest time ... neither changes which events are selected." Here the
start would not fall before the earliest time, it is made the earliest time,
and events created in the 45 minutes between would be selected.

It needs a query started in the first hours of the year -9999 at a negative
offset, and events of that year cannot be decoded from JSON (a negative year
is refused), so nothing real reaches it. The case reported as S3 (the last
day of 9999) is now exact: observed 9999-12-31T23:59:59Z, and it is tested
(`query_options/resolve_tests.rs:104-105`). No order of the two existing
steps is exact at both ends: converting first is wrong at the latest end
(S3), subtracting first at the earliest. Either try the conversion first and
subtract in UTC when it succeeds, falling back to the present order when it
does not, or say in the row that within one offset of the earliest time the
start may be early by up to that offset.

### G1. Two spellings of `allow` pass the whole gate (observed; a gap not recorded)

`scripts/structure-check:30` looks for `allow` followed by `(` on one line.
Both of these passed `scripts/check full` (exit 0, 66 tests) with an
`unwrap` in library code and no `#[expect]`:

- the word and the bracket on different lines, kept apart by
  `#[rustfmt::skip]`:

      #[rustfmt::skip]
      #[cfg_attr(all(), allow
          (clippy::unwrap_used, clippy::allow_attributes, clippy::allow_attributes_without_reason))]

- `allow` passed to a local macro as an identifier, so that `allow(` is
  never written:

      macro_rules! relaxed {
          ($level:ident, $item:item) => {
              #[$level(clippy::unwrap_used, clippy::allow_attributes, clippy::allow_attributes_without_reason)]
              $item
          };
      }
      relaxed!(allow, /// ... pub fn probe(x: Option<u8>) -> u8 { x.unwrap() });

In both the attribute names `clippy::allow_attributes`, so clippy's own lint
does not report it. The sentence at `FACTORY.md:36` ("`allow(...)` is
refused on every line that is not wholly a `//` comment") is true as
written: neither form has `allow(` on a line. But the rule it serves
(`FACTORY.md:46`, "A lint is relaxed only with `#[expect(...)]`"; `CLAUDE.md`,
"No `#[allow]`") is not enforced against these, and "What is not checked by
a machine" does not say so, as it does for a test behind a renamed
attribute. A search of the text cannot be complete here. Record it there;
this does not need another pattern.

### Low, recorded or as designed

- A test behind a renamed attribute still passes and runs (observed, 67
  tests). Recorded in `FACTORY.md:96` as not checked.
- A `refactor:` commit that adds `exclude = ["crates/gotoes"]` to the root
  `Cargo.toml` passes `commit-check` (observed). `FACTORY.md:61` now says the
  list of gate files is not proven complete, which covers it.

## Confirm pass

| Finding | State at 5e1b1c6 |
|---|---|
| S1 "less three" | Fixed: `MAPPING.md:25` says "less four kinds". |
| S2 a `null` field said to be named | Fixed: the row now says an absent field is named and a `null` one is reported by its position. Observed: "missing field `owner`"; "invalid type: null, expected a string at line 1 column 42". |
| S3 start past the latest time with an interval | Fixed for the case reported, and tested. Residue: S6. |
| S4 `refactor:` lowering lints | Fixed. A `refactor:` commit adding `crates/gotoes/clippy.toml` or `.clippy.toml`, or changing a level in `[workspace.lints]`, is refused; one that only reformats a lint line passes, as it should (all observed). |
| S5 `allow(` after a string holding `//` | Fixed: observed refused. The block-comment form and the plain `cfg_attr` form are refused too. Residue: G1. |
| L5 residue, factoring report naming any commit | Fixed: a report naming the repository's first commit, or forty zeros, does not reset the count; one naming a commit on the branch after the factory began does (observed). |
| L4 residue, one comment line satisfies `slice` | As designed; the rule is "add lines to a test file". |
| Earlier bypasses (F2, F3, F4, F5, F6, L1, L2, L4) | Still refused (observed). |

## Review: code changed in c3022a4

- `resolve_time_start` (`query_options.rs:146-153`): one line changed. The
  order is now subtract, then convert and clamp. With both selectors set the
  interval still wins and `from_interval` is cleared; an interval of 60 s
  from a start at +02:00 gives the UTC time less 60 s; Go's largest interval
  gives 1734-08-20T10:28:13.145224193Z as before; intervals of 20000 years,
  `i64::MAX + 1` seconds and `Duration::MAX` give the earliest time (all
  observed). Open: S6.
- `in_utc` and `earlier_by` are unchanged and were reviewed at f69e374.
- `MAPPING.md:51` describes the new order. No public item changed. No new
  `#[expect]`.
- The new test file `query_options/resolve_tests.rs` is declared under
  `#[cfg(test)]` (`query_options.rs:8-9`) and is a test file to the tooling
  by its name.
