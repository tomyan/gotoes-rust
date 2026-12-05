Commit: 48b999dc15c681b47ac8533778363836be213fd5
Verdict: pass

# Cold review of slice I2 (`gotoes-protocol`, the idiom pass)

Sixth pass, at `48b999d`. The commit merges origin/main `f77c894`. `git diff --stat 2699202 48b999d` shows only `PLAN.md`, one added line: founder decision 31. Decision 31 assigns the move of the section 11 limits out of `gotoes-protocol` to slice I3. That agrees with the I2 rows, which keep those limits in the crate until the founder decides, and with `TIDY.md` item 3. It keeps `DEFAULT_WAIT_TIMEOUT` in `gotoes-protocol`, as I2 does. It contradicts nothing in slice I2. No code changed, so the gate was not run again; it exited 0 at `54c85bf`. No new finding.


## Fifth pass, at `54c85bf` (the merge of main; verdict was pass)

`54c85bf` merges origin/main `458d056` (slice I5b) into the slice branch at `ee61802`. `ee61802` is `d20d1be` plus changes in `reviews/I2/` only. What this pass checked:

- `git diff d20d1be 54c85bf -- crates/gotoes-protocol` is empty.
- The `MAPPING.md` changes the merge brings are in area A (the `gotoes::Seq` row) and in the `gotoes-postgres` rows (lines 192, 281 to 307, 362). None is in area B. The `TIDY.md` changes are in "2026-12-03 (a0fbc58)", "slice I1", and a new "2026-12-04, slice I5b" section. The "2026-12-04, slice I2" section is unchanged.
- `scripts/check full` at `54c85bf` (working tree holds only uncommitted `reviews/I2/` files): exit 0, "full gate passed".

No new finding.

Observation, not a finding: the `gotoes::Seq` row (`MAPPING.md` line 68) says Go's 0 for "none" (`ErrEventAlreadyExists.Sequence` in a batch among them) "is to be `Option<Seq>` here", and that "the protocol's sequences follow in slice I2". The merge changed only the slice I5b clause of that sentence. Slice I2 converted the success responses' sequences to `Seq`. It kept `ErrorKind`'s sequences as `i64`, `EventAlreadyExists::sequence` among them, until the founder settles `TIDY.md` "2026-12-04, slice I2" item 1. When that item is settled, the row's sentence should be brought into line with the outcome.


## Fourth pass, at `d20d1be` (verdict was pass)

What this pass checked: `git diff --stat 1f23ccc d20d1be` changes only `TIDY.md` (one line, item 6 of "2026-12-04, slice I2") and `reviews/I2/`. No code, row or test changed since `d8e4044`, whose `scripts/check full` exited 0, so I did not run the gate again. I read the new item 6 against `reviews/I2/adversary.md` and the tests at `d20d1be`.

Finding 4: resolved. Item 6 now says that both tests are not written. The wn7 test "would pin today's mismatch rather than remove it". ek4 is a survivor "which no test refuses", and the test that would refuse it is named as not written. Both statements match the code: neither assertion is in `crates/gotoes-protocol/src/wire_name/tests.rs` or `src/error/tests.rs`. They also match the adversary's report. The rest of item 6, and item 7, are unchanged and were checked in the third pass. No new finding.


## Third pass, at `1f23ccc` (verdict was fail)

What this pass checked: `git diff --stat d8e4044 1f23ccc` changes only `TIDY.md` (two lines, items 6 and 7 of "2026-12-04, slice I2") and `reviews/I2/` (`adversary.md`, `cold.md`, `fidelity.md`). No code, row or test changed, so the second pass's conclusions on the code still hold. I did not run `scripts/check full` again, because no code changed. I read items 6 and 7 against `reviews/I2/adversary.md`, `scripts/review-check`, decision 28 (`PLAN.md` line 219) and the tests at `1f23ccc`.

### 4. `TIDY.md` item 6 says tests refuse wn7 and ek4, and neither test exists (truth of a statement). Status: resolved at `d20d1be` (see the fourth pass).

- `TIDY.md` (2026-12-04, slice I2, item 6) says: "The report also lists one class (c) survivor, ek4 [...], refused by `assert_eq!(unknown.to_string(), "rate_limited")` in `error::tests::given_a_width_then_the_kind_s_name_is_padded`." That test, at `crates/gotoes-protocol/src/error/tests.rs:343-351`, has no such assertion. Its only assertion on `unknown` is `format!("[{unknown:>14}]")`, which gives a width, so ek4 passes it. No test in the crate compares `unknown.to_string()` with `"rate_limited"` (I searched for it). The adversary's report (`reviews/I2/adversary.md`, "Class (c) variants that passed", ek4) calls it "The test that would refuse it", a test not yet written. So the `TIDY.md` text says ek4 is caught when it survives.
- The same item says of wn7: "The other test that refuses it, `format!("[{:>17}]", ...) == "[payload differs]"` in `crates/gotoes-protocol/src/wire_name/tests.rs`, would fix the mismatch in place." No such assertion is in that file (no width 17 and no padded `PayloadDiffers` at `1f23ccc`). "Refuses", in the present tense, says the test exists. "Fix the mismatch in place" can be read as "correct the mismatch", but the adversary's report says the test "would pin the mismatch", that is, it would keep the current behaviour.
- Fix: say that each is the test that *would* refuse the variant, as FACTORY.md line 105 asks a `TIDY.md` entry to name it. For wn7, write "would pin the current mismatch" or similar. A text-only change to `TIDY.md` after the reviewed commit is the case decision 28 covers. Item 7 says `scripts/review-check` does not yet allow it, so the reviewers must confirm again.

### Item 7

Item 7 is accurate. `scripts/review-check` (line 44) refuses any path outside `reviews/` that differs between a report's commit and `HEAD`, with no exception for `TIDY.md`. Decision 28 (`PLAN.md` line 219) says the script "is to allow it".

The rest of item 6 is accurate: `IdempotencyConflictReason`'s `Display` uses `write_str` (`crates/gotoes/src/idempotency.rs:31`); wn7 gives the same text for `HealthState` and `HealthCondition`; the proposal goes to slice I6 with item 2. This matches finding 2's observation below.

## Second pass, at `d8e4044` (verdict was pass)

This is the confirm pass at `d8e4044`. The first round was at `57f94e3`, base `ba372f0`. Go reference gotoesdev/gotoes `d9c89c7` (`internal/store/idempotency.go`); protocol reference `PROTOCOL.md` at gotoes-meta `095fe02`.

`scripts/check full` at `d8e4044` (working tree clean, HEAD at the commit): exit 0, "full gate passed". The first round's run at `57f94e3` also exited 0.

What the confirm pass checked: `git diff 57f94e3 d8e4044`, which is commits `984b5b2` (rows), `2a61660` (code), `98541e3` (the first-round reports) and `d8e4044` (tests). Each first-round finding is checked against it below, and the changes were checked for new findings.

## First-round findings

### 1. `MAPPING.md` named public variants that do not exist. Status: resolved.

Open point 12 (`MAPPING.md` line 495) now reads: "each is a `WireName`, which holds a value the crate knows as that value and any other as the text sent". It no longer names `WireName::Known` or `WireName::Other`. That matches `crates/gotoes-protocol/src/wire_name.rs`.

### 2. `WireName`'s `Display` applied width and fill to a known name but not to other text. Status: resolved.

`wire_name.rs:77` now writes other text with `formatter.pad(text)`. The doc comment (`wire_name.rs:71-73`) and the `WireName` row say so. `src/wire_name/tests.rs` (`given_a_width_then_known_and_other_names_are_padded_alike`) checks width, fill, alignment and precision on unknown text, and width on a known `HealthState`. `Serialize` still goes through `collect_str`, which formats with no width, so the JSON form is unchanged.

Observation, not a finding: for `T = IdempotencyConflictReason`, a known reason is still written without padding, because `gotoes::IdempotencyConflictReason`'s `Display` uses `write_str` (`crates/gotoes/src/idempotency.rs:31`). The row and the doc comment say that a known value is written as its own `Display` writes it, which is true. The difference belongs to the `gotoes` crate, not to this slice.

### 3. `ErrorKind` had `name()` but no `Display`. Status: resolved.

`impl fmt::Display for ErrorKind` (`crates/gotoes-protocol/src/error.rs:115-121`) writes `name()` with `formatter.pad`. It is in `error.rs` because `kind.rs` is at the 300-line limit. The §10 table-of-kinds row gained the `Display` before the code (`984b5b2`, then `2a61660`), as decision 24 asks. `public-surface.txt` lists it. Tests: `error/tests.rs` checks `to_string()` against each name in the table of section 10, and `given_a_width_then_the_kind_s_name_is_padded` checks padding on `Unknown`, on `Internal` and with a precision.

## New in this pass

No new finding.

- The test-only additions in `d8e4044` add cases and do not loosen any. They add statuses 200, 204 and 302 to the unknown-kind decoding test, three near-miss names to `WireName`'s unknown-text test, and a test that `From<&Health>` keeps the times' offsets. The offset test matches the code (`health.rs`, `From<&Health>` copies `since` as it is) and the row ("Times are written in UTC" applies when encoding).
- The rows that changed (§10 table of kinds, `WireName`) add only what the code does. No other public item changed.

## Not findings (recorded in the first round, unchanged)

- `Error` (`src/crate_error.rs`) implements `std::error::Error` with no `source`, as its row says. That is true at this commit: neither error it holds has a source.
- The sequences of `ErrorKind` stay `i64`, against decision 18. That is recorded for the founder in `TIDY.md` "2026-12-04, slice I2" item 1.
- `-0` in a request's `marker` or `batch_index` is refused, where Go reads 0. That is unchanged from slice W1 and sent to the founder in `TIDY.md` item 4.
- The equality of `WireName<IdempotencyConflictReason>` depends on the crate's list of variants being complete. The row states it, and `TIDY.md` item 2 sends it to slice I6.
