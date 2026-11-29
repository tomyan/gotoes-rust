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

