# Tidy list

Factoring findings not yet fixed, with the date found and the review that found them.

## 2026-11-29, `reviews/factoring/2026-11-29-b00c5b6.md` (the first factoring review, of `main` at `b00c5b6`)

1. The commit rules have no kind for a test-only restructuring; let `refactor:` and `tidy:` change test files when they change nothing else (finding 1). Factory.
2. Go's time format and strict JSON decoding are private to `gotoes`, and `gotoes-protocol` will need them; settle where they live before the B1 mapping rows (finding 3). Founder.
3. `HealthState` and `HealthCondition` repeat `ALL`, `as_str`, `Display` and `FromStr`, and their tests repeat in pairs; a private `GoName` trait and generic tests (finding 4). Code: refactor; tests: needs item 1.
4. `generated_tests.rs` tests two modules from the crate root; `near_misses` is written three times; `assert_refused` has five arguments (finding 5). Needs item 1.
5. `seq_ref` tests are siblings of the code, so `draw_marker` and `marker_from_random_bits` are `pub(super)` for tests only (finding 6). Needs item 1.
6. Duplicated test helpers in `seq_ref/find_tests.rs` and `patch_tests.rs`, `fixed_markers` and `scripted`, and three `EventMetadata` fixtures (finding 7). Needs item 1.
7. Test helpers shared between `gotoes` and `gotoes-authorise` belong in `gotoes-testkit`; consider bringing a minimal test kit forward to before `gotoes-postgres` (finding 8). Founder.
8. `tests/public_api.rs` still asserts every area's types in one function (finding 9). Needs item 1.
9. Whether to keep Go's shape for `SeqRefMarker`, `SeqRefMarkers` and `SeqRefError` while their rows are proposed (finding 11). Founder.
10. Move `GoQuoted` to a crate-level module when a second Go `%q` text is ported (finding 12). Watch.
11. The test-file rule is written in both `scripts/lib.sh` and `scripts/public-surface` (finding 13). Factory.
12. `public-items.txt` repeats `lib.rs`; make `public-surface` record a whole `pub use` and remove it (finding 14). Factory.
13. The Go commit of a reference table is recorded in `golden/SOURCE` and in `LEDGER.md`; one line per table in `golden/SOURCE` (finding 15). Factory.
14. Four test files are within 25 lines of the limit; split `seq_ref/markers_tests.rs` (drawing against handing out) and `health/tests.rs` (names against values) along their seams (finding 16). Needs item 1.
15. `golden/gen/main.go`: one file per area, registered in `init()`; `scripts/gen-golden` copies `golden/gen/*.go` (finding 17). Factory, then a test-only change.
16. The every-scalar test sets the suite's duration (3.0 s); ask the adversary whether one character per general category would do (finding 18).
17. Shared records: split `MAPPING.md` per crate, move "Ported from" into it, add `scripts/rebase-records` for the derived records (section "Shared records"). Docs and factory.
18. Lower `too-many-arguments-threshold` to 4 (or 3) after item 4, and the source-file limit to 250. Consider a library-only clippy configuration with complexity 5 and lines 36 (section "Thresholds"). Factory.

## 2026-12-01, `reviews/factoring/2026-12-01-edab7bf.md` (the second factoring review, of `main` at `edab7bf`)

Changes to the 2026-11-29 entries:
- Item 12: half done by dffe1ee; what remains is to delete `public-items.txt`, `scripts/public-names` and the check at `structure-check:55-62`.
- Item 16: superseded by the 2026-12-01 entry on splitting tests to fit the deadline.
- Item 18: drop the library-only complexity limit of 5 (`same_value` is at 8). Arguments can go to 4 but no longer to 3. Source files to 250 still holds.

New entries:

1. The first review's three "fix at once" findings were neither fixed nor entered: move `present`, `some` and `object_only_serde!` from `event.rs` into `object_only.rs`, and give the macro a generics arm (first review finding 2); make `rfc3339::parse` private (first review finding 6); describe each crate without listing its areas (first review finding 10, and finding 31: `gotoes`, `gotoes-authorise` and `gotoes-server`, `Cargo.toml` and `lib.rs`). Refactor or tidy now.
2. Tests split into numbered parts to fit the per-test deadline: `generated_tests.rs` (eight ranges) and `idempotency/table_tests.rs` (twelve shares). Parse each text once in the pair tables; ask the adversary whether one character per general category would do for the code points; then lower the per-test deadline (finding 19). Test-only, then factory.
3. Go's `%q` has three forms in `gotoes`, and `gotoes-postgres` will need one (`table_name.go`, `endpoints.go`, `reader_error_class.go`, `fill_record.go`). Decide, with 2026-11-29 item 2, where Go text and wire rules shared by several crates live, before the P slice that ports `table_name.go` (finding 20). Founder.
4. Go-unexported items ported before their caller follow three policies (C1 and A5 public with a reason, S1 public without one, P3 `pub(crate)` with `expect(dead_code)`). Settle one rule; under the proposed rule, S1's `heartbeat_frame`, `event_frame`, `stream_options`, `resume_after` and `RequestRefusal` become `pub(crate)` (finding 21). Founder.
5. `gotoes-postgres`: replace the per-module `#[expect(dead_code)]` block with one crate-level expectation naming slice E2 (finding 22). Refactor now, before P4. Separately, `scripts/public-surface` records derives and `impl` lines of private types (factory, low).
6. `gotoes-postgres` tests: split by subject into `table_tests.rs`, `shape_tests.rs` and `name_tests.rs`; keep one name-substitution helper (`with_names`); list the column names once (finding 23). Test-only.
7. Query options from a golden bit mask are written in `gotoes` and `gotoes-server` tests and in two Go generators; move to the test kit with the other `gotoes` fixtures (finding 24). With the test kit.
8. Test helpers repeated across crates: decide whether a dev-only test-support crate (no `gotoes` dependency, usable by `gotoes`'s unit tests) and an early `gotoes-testkit` (fixtures of `gotoes` types) need `MAPPING.md` rows; then move the helpers listed in finding 25. Founder, then test-only.
9. Golden files encode bytes in hex in two tables and as one character per byte in one; use hex throughout when `golden/gen/main.go` is split (finding 26). Test-only, with 2026-11-29 item 15.
10. `ReadFilterError::SelectorLimit` carries `source` and `selector` as `&'static str`; use two enums whose `Display` gives Go's words, and rename `source` (finding 27). Founder.
11. `Observation` keeps Go's struct shape, with fields that mean nothing for most kinds; make it an enum with data before the handler slice brings `Observer` (finding 28). Founder.
12. `gotoes-server/src/observability/tests.rs` repeats by hand the strings `table_tests.rs` checks against Go; delete the two hand-written string tests (finding 29). Test-only.
13. `idempotency` holds the classification and a Go-compatible JSON reader and comparison; move `equal_json` and its reader to `json_equality` (finding 30). Refactor now for the code, test-only for its tests; together with item 2.
14. `gotoes-authorise` test helpers are exported between sibling test files and two are written twice; one builders file, and rename `attack_tests.rs` to `validation_tests.rs` (finding 32). Test-only.
15. Shared records: use one mapping file per area under `mapping/<crate>/`, each naming the Go commit it was ported from, in place of one per crate; remove the "Ported from" table from `LEDGER.md`; point the reviewer prompts at the area files. `MAPPING.md:113` (Idempotency under Area C) is the evidence (question (2)). This replaces the per-crate proposal of 2026-11-29 item 17. Docs and factory.
