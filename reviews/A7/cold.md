Commit: 61a8b96411b375075abcf85fadd036f170052cb2
Verdict: fail

Cold review of slice A7 (store health types and the reserved-key rule), diff
f599af3..61a8b96, against Go `gotoesdev/gotoes` main at 9bdd029.

## Findings

### 1. `Display` of `HealthState` and `HealthCondition` drops width, fill and alignment; Go applies them; not recorded

- Rust: `crates/gotoes/src/health.rs:59` and `:198`, `formatter.write_str(self.as_str())`.
  `format!("{:>12}", HealthState::Ok)` is `ok`.
- The tests assert it as intended: `crates/gotoes/src/health/tests.rs:135` and
  `:147`, `assert_eq!(format!("{state:>12}"), go.value, "width is not applied")`.
- Go: `internal/health/health.go:21` and `:48`, both types are `string`. A
  program in my clone printed `fmt.Printf("[%12s] [%-12s]", health.HealthOK,
  health.HealthOK)` as `[          ok] [ok          ]`.
- `MAPPING.md`, "Health (slice A7)", says only that `Display` "give[s] Go's
  strings". That the width a caller asks for is not applied is a behaviour the
  slice chose and pinned with a test, it differs from what a Go string and a
  Rust `&str` both do, and no row records it.
- Either write with `formatter.pad(self.as_str())` and change the two test
  lines, or record the behaviour in the two rows. Small; it is the only
  behaviour here that differs from Go without a row.

### 2. The module documentation of `reserved_key.rs` states as fact what no code in this repository does

- `crates/gotoes/src/reserved_key.rs:1-7`: "PostgreSQL stores write two kinds
  of rows themselves ... so every store's public append paths refuse them; the
  memory store refuses them too, so an application behaves the same on both."
- At this commit the workspace holds one crate (`crates/gotoes`), no store, and
  no caller of `refuse_reserved_key` outside tests. The sentences are Go's
  (`internal/store/reserved_key.go:5-13`), where they are true because
  `prepare_batch_event.go:22` calls the rule; here they describe Go's stores,
  or stores still to be ported, and the text does not say which.
- Say that these are Go's stores and that the Rust stores are to call the rule
  on every public append path (as the test file's header already does: "how a
  store applies the rule on append is tested with the stores").

## Checked and found correct

- Gate: `scripts/check full` with the given `CARGO_TARGET_DIR` exited 0
  (132 tests passed).
- Reference files: `golden/gen/main.go` copied to `internal/zz_goldengen/` of a
  clean clone at 9bdd029 and run into an empty directory; all six files
  (`events`, `filter_contract`, `health`, `query_options`, `reserved_keys`,
  `times`) are byte for byte the committed ones. `golden/SOURCE` names 9bdd029.
- Health strings: the 3 states and 14 conditions, their order and their
  strings are those of `internal/health/health.go:24-98`; the root `health.go`
  aliases exactly those names (the generator stops otherwise).
- Reserved keys: `refuse_reserved_key` refuses exactly namespace `system` with
  aggregate type `system` or `watermark`, as `reserved_key.go:24`; the text is
  Go's (observed from Go: `event key namespace "system", aggregate type
  "watermark" is reserved for the store's gap markers and watermark
  checkpoints`); `System`/`watermark` is accepted by both. The error can hold
  only the two reserved keys (private `&'static str` fields), so writing the
  values between plain quotes equals `%q`.
- MAPPING claim that Go orders `Reasons` by the condition's string:
  `postgresstore/health_evaluate.go:31`, `strings.Compare`. True.
- MAPPING claim that `health.OK` has a zero `Since`: observed
  `{State:ok Reasons:[] Since:0001-01-01 00:00:00 +0000 UTC}`. Not ported, row
  "not yet mapped". Its only Go caller is `memorystore/health.go:14`.
- Differences from Go, each with a "proposed" row: enums in place of string
  types; `FromStr` with `UnknownHealthState` / `UnknownHealthCondition`; no
  `Default` on `Health`; no `Ord` on `HealthCondition`; `Copy` on the two
  enums; `Health.Clone` as a derive; `refuse_reserved_key` public and taking
  two strings; `ReservedKeyError` typed, private fields, two accessors.
- Condition documentation reworded where it named Go API (`Start`, `Close`,
  `Next`, `ReplicaBehindError`, `QueryOptions.AtLeastSequence`): each rewording
  says the same thing; `QueryOptions::at_least_sequence` exists
  (`query_options.rs:66`).
- Public surface: the nine new names in `lib.rs` are the nine new lines of
  `public-items.txt` and the items of the MAPPING rows; `scripts/public-surface
  crates/gotoes` prints exactly the committed `public-surface.txt`; derives and
  signatures on those lines are those the rows state. `HealthState::ALL` and
  `HealthCondition::ALL` are private.
- No `#[expect]`, no `allow`, no wait, no swallowed failure in the two new
  source files. Test file headers ("Go's `internal/health` has no tests of its
  own"; Go asserts the reserved-key rule only through its stores) are true of
  the Go checkout.
- `LEDGER.md`, `FACTORY.md` (unchanged) and the `lib.rs` crate documentation:
  nothing untrue of this commit found.
