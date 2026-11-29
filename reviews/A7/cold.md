Commit: 2bd4d1b37ddb1683859c3f8fa4a41595240c47a4
Verdict: pass

Confirm pass of the cold review of slice A7 (store health types and the
reserved-key rule), against Go `gotoesdev/gotoes` main at 9bdd029. The first
pass reviewed 61a8b96 and failed it on two findings; this pass checks both
against 2bd4d1b and reviews the diff 61a8b96..2bd4d1b (f7eb791 adds review
reports only).

## Earlier findings

### 1. `Display` dropped width, fill and alignment: closed

- `crates/gotoes/src/health.rs:62` and `:204` now call
  `formatter.pad(self.as_str())`.
- Compared with Go on the same formats, with a program in my clone and a Rust
  program using `pad`:

  | Go | Go prints | Rust | Rust prints |
  |---|---|---|---|
  | `%12s` of `HealthOK` | `[          ok]` | `{:>12}` | `[          ok]` |
  | `%-12s` of `HealthOK` | `[ok          ]` | `{:<12}` | `[ok          ]` |
  | `%.3s` of `HealthDegraded` | `[deg]` | `{:.3}` | `[deg]` |
  | `%8s` of `ConditionClosed` | `[  closed]` | `{:>8}` | `[  closed]` |
  | `%-10s` of `ConditionHoleOpen` | `[hole_open ]` | `{:<10}` | `[hole_open ]` |
  | `%.4s` of `ConditionNotStarted` | `[not_]` | `{:.4}` | `[not_]` |
  | `%1s` of `HealthFailed` | `[failed]` | `{:1}` | `[failed]` |
  | `%10.3s` of `HealthDegraded` | `[       deg]` | `{:>10.3}` | `[       deg]` |

- The two test lines that pinned "width is not applied" are replaced by
  `assert_same_formatting` (`health/tests.rs:130`), which holds each name to
  what a `&str` of the same text gives, and by a test with literal results that
  equal Go's output above.
- Both MAPPING rows record it: `Display` "applies a width, fill, alignment and
  precision as for a string". That is what the code does.

### 2. Module documentation of `reserved_key.rs` stated as fact what no Rust code does: closed

- `crates/gotoes/src/reserved_key.rs:1-11` now says "what follows describes
  Go's stores", names each store as Go's, and ends "This crate holds the rule
  only. No Rust store exists yet; each is to call the rule on every public
  append path when it is ported." True of this commit: `crates/` holds
  `gotoes` only and nothing outside tests calls `refuse_reserved_key`.

## This pass

- Library code changed: the two `Display` bodies and their comments, the module
  documentation above, and `#[cfg(test)] mod generated_tests;` in `lib.rs`.
  Nothing else. No public item added or changed: `public-items.txt` is
  unchanged and `scripts/public-surface crates/gotoes` prints exactly the
  committed `public-surface.txt`.
- Gate: `scripts/check full` with the given `CARGO_TARGET_DIR` exited 0
  (137 tests passed).
- Reference files: `golden/gen/main.go` of this commit, run from a clean clone
  at 9bdd029 into an empty directory, writes all six files byte for byte as
  committed. `reserved_keys.json` holds 32 values and the same two refusals;
  MAPPING's "every pair of 32 values" and the tests' `32` and `32 * 32` agree.
- New tests read for untrue statements: the apostrophe and non-ASCII names,
  the white-space near misses, and `generated_tests.rs` (fixed-seed sequence,
  single edits, the alphabet's description, the `is_reserved` oracle, which is
  Go's rule at `internal/store/reserved_key.go:24`). Nothing found that
  changes behaviour or misstates what is tested.

## Notes, not findings

- Formats on which Rust and Go still differ, because the two languages format
  every string so, not because of this code: with a width and no alignment Go
  pads on the left (`%12s` gives `[          ok]`) and Rust on the right
  (`{:12}` gives `[ok          ]`); and Go's `%012s` pads a string with zeros
  (`[0000000000ok]`) where Rust's `{:012}` pads a string with spaces. The
  MAPPING rows say "as for a string", which holds in each language.
- `crates/gotoes/src/generated_tests.rs:95`, the helper `generated`, is
  documented as making "one to three edits". One to three are attempted; a
  deletion or substitution drawn at the position past the end changes nothing,
  so a string may carry fewer. No assertion depends on the count.
- The commit message records that the adversary's C1 and C2 (a default method
  on `HealthReporter`, `#[doc(hidden)]`) are not changed because they need a
  factory change. Not part of the cold review's question; left to the
  adversary's confirm pass.
