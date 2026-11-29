Commit: 7a98ba20890e7d6431a915b61a7e5f11a955841c
Verdict: fail

Cold review of slice A7 at 7a98ba2, base 026bc3d (A6's reviewed head), Go
reference gotoesdev/gotoes at 9bdd029. I checked that `internal/health/health.go`,
root `health.go` and `internal/store/reserved_key.go` are the same at 9bdd029
and at the Go checkout's HEAD.

`scripts/check full` (with CARGO_TARGET_DIR unset) exited 0.

## Findings

### 1. `golden/gen/main.go` holds unresolved merge-conflict markers and does not compile

`golden/gen/main.go` lines 38-43 and 338-893 at 7a98ba2:

    38:<<<<<<< HEAD
    40:=======
    43:>>>>>>> 0d8f26d (slice(A7): store health types and the reserved-key rule)
    338:<<<<<<< HEAD
    753:=======
    893:>>>>>>> 0d8f26d (slice(A7): store health types and the reserved-key rule)

The rebase onto A6 left the conflict between A6's `seqRefCases` and A7's
`healthNames` / `reservedKeyCases` unresolved. The markers are there from the
rebased first commit, 2108052, through every later commit. `git grep` finds no
other conflict markers in the tree. The file is not Go: `scripts/gen-golden`
cannot run, so the claims in FACTORY.md line 119 ("`scripts/gen-golden`
regenerates them") and in `crates/gotoes/src/health/tests.rs` lines 2-3
(`golden/health.json` "which `golden/gen/main.go` reads from the source of
`internal/health/health.go`") are no longer true at this commit. The gate does
not compile the generator (FACTORY.md line 99), so it passed anyway.

Deleting the marker lines is not enough to fix it. The HEAD side of the second
conflict ends at `return out` of `seqRefPatchCases` without its closing `}`
(it comes after the A7 side). With only the markers deleted, `go run` fails
with `syntax error: unexpected name healthNames, expected (` at the line where
`healthNames` starts.

How I know: I copied the file to a scratch worktree of Go at 9bdd029. I
removed the markers and added the missing `}` before the A7 side, so that both
sides were kept, and ran it as `scripts/gen-golden` does. With those fixes it
writes all seven files, and each one is byte-for-byte equal to the file in
`golden/` at 7a98ba2 (events, filter_contract, health, query_options,
reserved_keys, seq_ref, times). The reference files are therefore correct. Only
the generator that records how they are made is broken.

Fix: resolve the conflict by keeping both sides. In `main`, keep the A6 line
and both A7 lines. Close `seqRefPatchCases` with `}` before the A7 types begin.

## Checked and found correct

- Behaviour against Go: the three state strings and the fourteen condition
  strings, in Go's declaration order (`internal/health/health.go`). The text of
  `ReservedKeyError` matches `reserved_key.go`. The comparison is exact
  (namespace `system`, aggregate type `system` or `watermark`), whatever the
  owner. Every field doc says what Go's comment says. `HealthState::Failed`
  drops "from Next", which is a Go method that does not exist here.
- Public surface: every item in `health.rs`, `reserved_key.rs` and the `lib.rs`
  re-exports matches its row in the A7 sections of MAPPING.md: derives,
  `as_str`, `Display` with width and precision, `FromStr` and its two error
  types, `HealthReporter`, `refuse_reserved_key`, and `ReservedKeyError` with
  private fields and two accessors. `public-items.txt` and
  `public-surface.txt` list exactly these.
- The rebase merge of the shared records: MAPPING.md, LEDGER.md,
  `public-items.txt`, `public-surface.txt` and `lib.rs` only add lines relative
  to 026bc3d. No A6 line was removed (`git diff` shows no `-` lines in them).
- The split of `tests/public_api.rs`: the 38 functions in `public_api.rs` at
  6e8b07f are the same set as the functions in the three files at 7a98ba2. That
  set is also the union of A6's file at 026bc3d and A7's file at 2bd4d1b. A
  line-level comparison shows only `use` lists and module doc lines changed.
  Each file is under 500 lines (252, 165, 248).
- No `#[expect]` or `#[allow]` added. No waits.

## Note, not a finding on this slice

The gate does not check `golden/gen/main.go` for conflict markers or that it
parses. A check for conflict markers in committed files would have caught this.
That is a factory change, so it is for the founder.
