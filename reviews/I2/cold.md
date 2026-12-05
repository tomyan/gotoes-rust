Commit: d8e40445b2947b7361947d008db6b71240ea8d0e
Verdict: pass

# Cold review of slice I2 (`gotoes-protocol`, the idiom pass)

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
