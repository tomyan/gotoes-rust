Commit: ed1c94ca7edd80886b69f3631f9c1c6620a21626
Verdict: pass

Cold review of slice D1b. Base 758acdb (origin/main). Go reference
gotoesdev/gotoes d9c89c7 (`projection/writer.go:117-131`, `RollupID`). Rows
review: `reviews/D1b/rows.md` (pass, at 0fe3d73).

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` at ed1c94c: exit 0 ("full gate
passed"; dependencies: advisories, bans, licenses and sources ok).

## What was checked

- Behaviour against Go. `RollupID` is `"rollup-" +
  hex.EncodeToString(sha256.Sum256(json.Marshal(identity)))`
  (`writer.go:118-131`). `rollup_id.rs:47-61` hashes the bytes that
  `identity` (`rollup_id.rs:66-83`) builds, the same JSON with Go's escapes
  (`go_escaped`, unchanged), and writes lower-case hex after `rollup-`. The
  split into `identity` is private, and `rollup_id` uses it, so it is not
  test-only code. The `unwrap_or_default` and `let _ = write!` are
  unchanged from the base.
- Expected IDs. I regenerated every expected ID in
  `src/rollup_id/tests.rs` with Go 1.24, calling `projection.RollupID` from
  a scratch module that has `replace` to /home/user/gotoes at d9c89c7. All
  23 match: the four in `ids_are_gos`, the one in
  `ids_of_strings_go_escapes_are_gos`, the 13 in `PADDING_CASES` and the
  three in `ids_at_the_padding_boundaries_with_escapes_are_gos`. Go's
  `json.Marshal` gives the same byte lengths that the tests assert through
  `identity(...).len()` (62 to 65, 119, 120, 127 to 129, 183, 184, 191 and
  192; then 64, 120 and 128 for the cases with escapes). So the cases are on
  the padding boundaries they name.
- Shortest identity. Go gives 61 bytes for `("", 1, "", 1)` and for
  `("", 1, "", 0)`. That confirms the claim in the row and in the test
  comment (`tests.rs:75-76`) that 55 and 56 cannot be reached.
- `seq` copy (TIDY entry 9). The test file no longer defines `seq`. Go's
  `throughSequence` is an `i64`, and `Seq::try_from(...).ok()` turns it into
  `Option<Seq>`, with Go's 0 as `None`. A value that failed to convert by
  mistake would change the ID, and the assertion would catch it.
- Dependency. `crates/gotoes-projection/Cargo.toml:21` adds
  `sha2 = "0.11.3"` with default features. `postgres-protocol` 0.6.12
  declares `sha2 = "0.11"` with default features. `Cargo.lock` holds one
  `sha2` (0.11.3). `cargo tree -i sha2` shows it reached from
  `gotoes-projection`. The comment in the manifest is true.
- Deletion. `src/sha256.rs`, `src/sha256/tests.rs` and `mod sha256;` are
  gone. Nothing under `crates/`, `scripts/` or `FACTORY.md` still refers to
  them.
- Public API. No signature changes. The `MAPPING.md` row (line 907)
  changes only its notes, and each statement in them is true of the code
  and the tests: the boundaries listed, `sha2` 0.11.3, decision 51, and
  "no new code to the workspace's build", which picks up rows-review
  observation 1. Status stays `proposed`, as before.
- TIDY. "2026-12-05, slice D1" item 1 is marked done, and its description
  matches the commit. Entry 9's note on `rollup_id/tests.rs` is true.
- Commit message. It names Go commit d9c89c7.

## Findings

None.

## Observations (not findings)

1. `tests.rs:2-5` says the IDs of the padding tests were printed by Go
   1.24.7. I reproduced them with the Go installed here. They match, so
   which Go 1.24 release printed them makes no difference.
