Commit: 57f94e3c8dc8c69d2268bbbb13f3f3ffbd0aec4f
Verdict: fail

# Cold review of slice I2 (`gotoes-protocol`, the idiom pass)

Base `ba372f0`. Go reference gotoesdev/gotoes `d9c89c7` (`internal/store/idempotency.go`); protocol reference `PROTOCOL.md` at gotoes-meta `095fe02`.

`scripts/check full` at `57f94e3` (working tree clean, HEAD at the commit): exit 0, "full gate passed".

What was checked: the diff against the Area B rows of `MAPPING.md`, which are the same at `57f94e3` as at the rows review's commit `177025c` (`git diff 177025c 57f94e3 -- MAPPING.md` is empty). Also checked: `public-surface.txt` against the rows; findings B-1 to B-5, W-2, W-3 and W-4 of `reviews/idiom/2026-12-03-b4b35f6.md`; decisions 12, 13, 14, 18, 19 and 23 (a); and the reason texts against Go (`idempotency.go:15-16`, "schema type differs", "payload differs", which match `gotoes::IdempotencyConflictReason`'s `Display`). Every public item matches its row. `CheckedBatch::try_from` checks in the order the row gives: event order, then `seq_refs` order, then range, repeat, `batch_index`. It uses `gotoes::MIN_SEQ_REF_MARKER` and `gotoes::MAX_SEQ_REF_MARKER`, and refuses a negative `batch_index` as `NotEarlier`. `issued_sequence` keeps the protocol's narrower range on top of `Seq::try_from`. `wait_timeout` follows section 9 (default 5000 ms, cap 60000 ms). The removed tests were rewritten for the new types, not dropped.

## Findings

### 1. `MAPPING.md` names public variants that do not exist (truth of a statement)

`MAPPING.md` line 495, item 12 of "Open points of `PROTOCOL.md` (slice W1)", which this slice changed: "from slice I2 a value it knows is held as `WireName::Known` and any other as `WireName::Other`". `WireName` is a struct with one private field (`crates/gotoes-protocol/src/wire_name.rs:42`). `Known` and `Other` are variants of the private enum `Name<T>` (`wire_name.rs:46-51`), and a reader of the crate cannot name either. The `WireName` row (line 475) and the §9 row (line 470) describe the type correctly: a private field, and `known()` gives `Option<&T>`. The text should say what the type does instead, for example "held as a `WireName` whose `known()` is `Some`, and any other as the text sent".

### 2. `WireName`'s `Display` applies width and fill to a known name but not to other text (behaviour)

`crates/gotoes-protocol/src/wire_name.rs:70-78`. For `Name::Known` it calls `fmt::Display::fmt(value, formatter)`. `HealthState` and `HealthCondition` write their names with `formatter.pad` (`crates/gotoes/src/health.rs:99` and `:269`), so width, fill, alignment and precision are applied. For `Name::Other` it calls `formatter.write_str(text)`, which ignores all four. So `format!("{:>12}", name)` pads `degraded` but not a state a newer server sends, though both are a `WireName<HealthState>`. The type exists so that a caller handles both cases alike. Go has no such type, so this is a choice the port made, not one it ported. `formatter.pad(text)` for `Other` makes the two agree with the `HealthState` and `HealthCondition` rule. `IdempotencyConflictReason`'s own `Display` uses `write_str` (`crates/gotoes/src/idempotency.rs:31`), so for that `T` both paths ignore width either way. No test covers a format spec on a `WireName` (`src/wire_name/tests.rs`).

### 3. `ErrorKind` has `name()` but no `Display` (Rust idiom, item 4)

`crates/gotoes-protocol/src/error/kind.rs:116-143`, row "§10 table of kinds". `name()` gives the kind's text on the wire. Neither `ErrorKind` nor `ErrorBody` implements `Display`. The workspace's other enums with names on the wire, `gotoes::HealthState` and `gotoes::HealthCondition`, have both `as_str` and `Display`. `WireName` itself is written through `Display`. A client that logs or reports a refused request's kind must call `name()` where `{}` would be expected. The row is approved and was carried over from slice W1, but item 4 applies to approved rows too. A `Display` writing `name()` (padded, as in `gotoes`) would need the row changed first, under decision 24.

## Not findings (recorded)

- `Error` (`src/crate_error.rs:60`) implements `std::error::Error` with no `source`. `gotoes::Error` forwards `held().0.source()` (`crates/gotoes/src/error.rs:213-217`) instead. The row says "no source: neither error held has one", and that is true at this commit: neither `ErrorDecodeError` nor `BatchSeqRefError` has a source.
- The sequences of `ErrorKind` stay `i64`, against decision 18. That is recorded for the founder in `TIDY.md` "2026-12-04, slice I2" item 1, with the conflict with W14 stated.
- `-0` in a request's `marker` or `batch_index` is refused, where Go reads 0. That is unchanged from slice W1 and sent to the founder in `TIDY.md` item 4.
- The equality of `WireName<IdempotencyConflictReason>` depends on the crate's list of variants being complete. The row states it, and `TIDY.md` item 2 sends it to slice I6.
