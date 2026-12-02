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
3. Done by slice R1 (2026-12-02) for `gotoes-postgres`, which now has one `%q` writer, `go_quote`, built from Go's table; the three forms in `gotoes` are unchanged. The entry was: Go's `%q` has three forms in `gotoes`, and `gotoes-postgres` will need one (`table_name.go`, `endpoints.go`, `reader_error_class.go`, `fill_record.go`). Decide, with 2026-11-29 item 2, where Go text and wire rules shared by several crates live, before the P slice that ports `table_name.go` (finding 20). Founder.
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

## 2026-12-01, `reviews/factoring/2026-12-01-ef601ae.md` (the third factoring review, of `main` at `ef601ae`)

Changes to the earlier entries:
- 2026-11-29 item 10: superseded by 2026-12-01 (ef601ae) entry 2 and 2026-12-01 (edab7bf) item 3. Two more `%q` writers have been ported, in `gotoes-postgres`.
- 2026-11-29 item 13: eight reference tables are now hand-run (nine with P7). Nothing re-runs the `*_gen_test.go.txt` generators, and only one table records the Go version that wrote it.
- 2026-11-29 item 18: arguments to 4 is now also blocked by `gotoes-postgres/src/erasure/aggregate.rs:16` (library; entry 9 below) and `gotoes-postgres/src/schema_check/tests.rs:22`.
- 2026-12-01 (edab7bf) item 5: replaced by entry 3 below. Since P9 the crate has live public modules, so a crate-level `expect(dead_code)` would silence them and would not remove itself module by module.
- 2026-12-01 (edab7bf) item 8: more evidence. `gotoes-postgres/src/filter_sql/tests.rs:214-235` copies `Sequence` from `gotoes`. `GoFilter` (`filter_sql/tests.rs:40`) is `ContractFilter` (`gotoes/src/filter/tests.rs:26`). `gotoes-postgres/tests/public_api.rs:143` is a fourth `assert_value_type`. P7 adds another `EventMetadata` fixture.

New entries:
1. Done by slice R1 (2026-12-02): `schema_check` reads `crate::schema`, `RETIRED_COLUMNS` is in `schema.rs`, and `expected.rs` is deleted. The entry was: `gotoes-postgres` defines the events table twice (`src/schema.rs`, `src/schema_check/expected.rs`). Keep `schema.rs` (the port of `schema.go`, already read by `create_table_sql` and `derived_identifiers`), add `RETIRED_COLUMNS` to it, have `schema_check` read it with `index_name` and `constraint_name`, and delete `expected.rs` with its three rows (finding 33). Founder for the rows, then refactor; no public API.
2. Done by slice R1 (2026-12-02): the crate-level `go_quote` takes printability from `go_quote_table.rs`, the writer based on `escape_debug` is deleted, and the `%q` cases of both reference files are read against it. The entry was: `gotoes-postgres` has two `%q` writers that differ on the 10,615 characters between Unicode 15 and 17. Keep the table written from Go (`schema_check/go_quote.rs`, `go_quote_table.rs`) as crate-level `go_quote` with `quote` and `quote_char`, delete the one based on `escape_debug`, and read both reference files' `%q` cases in its tests (finding 34). Founder chooses, then refactor; no public API.
3. `gotoes-postgres/src/lib.rs`: put every unreached module under one one-line `#[cfg_attr(not(test), expect(dead_code, reason = "only tests use it until the store does"))]`. Move the tests of `go_quote`, `schema`, `table_name`, `reader_error_log` and `reader_failure` from the `#[path]` test crates `tests/internals/` and `tests/names_and_schema/` to beside the code, and delete the two `main.rs` files, whose stated reason is false (finding 35, question (3)). Refactor now, test-only for the moves.
4. Two slices in flight must not port the same Go file. A brief names its Go files, and the cold reviewer checks them against open branches' `LEDGER.md` rows (finding 36). Factory.
5. Reference files: split `postgres_schema_check.json` into its small sections and its cases; walk the cases in one test; write each distinct catalogue row once, referred to by index (8.4 MB to about 2.7 MB); add a per-file size limit for `golden/` to `structure-check`. Under nextest each test parses its own copy, so a `static` does not help (finding 37). Generator and test-only, then factory.
6. Reference files and readers by subject. Move `Sent`, `sent` and the erasure file's reader out of `bound_statement/tests.rs` (now `pub(crate) mod tests`, imported by `erasure` and `notification` tests). Split `postgres_query.json` and `postgres_erasure.json` by subject when the generators are next touched, with 2026-11-29 item 15 (finding 38). Test-only, low.
7. Rename `gotoes-postgres/src/reader_failure.rs` to `reader_problem.rs`; `ReaderFailure` is in `error_class.rs` (finding 39). Refactor now.
8. Correct the test doc comments at `gotoes-postgres/tests/public_api.rs:2-3` and `tests/names_and_schema/golden_tests.rs:1` (finding 40). Tidy now.
9. `validate_erase_scope` and `erase_aggregate_statement` take four scope strings in a row. Use a crate-private `AggregateScope` struct, which also lets the argument limit go to 4 in library code (finding 41). Founder for the rows; no public API.
10. `ReaderError.err` should be `cause`. Decide, for the workspace, whether public structs with public fields that port growing Go structs (`ReaderError`, P7's `BufferStats`) are `#[non_exhaustive]` (finding 42). Founder.
11. Name the table parameter `table_name` throughout `gotoes-postgres`'s crate-private functions (`erasure`, `notification`) (finding 43). Tidy, low.

## Authors' notes

- 2026-11-29, slice P4 (the author's note, not a review). `gotoes-postgres::go_time::parse_rfc3339` is a second implementation of the RFC 3339 decoding in `gotoes::rfc3339`, which is private to the `gotoes` crate. Both are checked against `golden/times.json`. One of them should serve both crates; making the `gotoes` one reachable changes that crate's surface, which is the founder's decision.
- 2026-12-02, slice W1 (the author's note, not a review). Decision W16 of `PROTOCOL.md` section 12 (gotoes-meta `0b2377b`) is taken: the RFC 3339 rules of `gotoes` become a public item of `gotoes`, a serde `with` module. W1 does not change `gotoes`'s public surface, so `gotoes-protocol` still reaches the rules through `gotoes::ErasureConfig` (`crates/gotoes-protocol/src/time_text.rs`). A later slice makes the rules a public item of `gotoes`, with a new `MAPPING.md` row in area A, deletes `time_text.rs`, and can let `gotoes-postgres::go_time::parse_rfc3339` (the P4 note above) use the same item.
- 2026-12-02, slice W1 (from the reviews in `reviews/W1/`). Two points the slice does not settle. (A third, that `gotoes::Event` accepts `metadata.seq` written twice, came from the fidelity review at `8c0e026` and was withdrawn: the cold review at `677519f` found it refused, as area A says.)
  1. `gotoes-protocol` refuses `{"seq":7.0}`, `{"seq":1e0}` and `{"seqs":[-0]}` in responses. Section 2 says sequences are "JSON numbers holding integers" and does not settle these forms (fidelity review N1). Founder, with the next change to `PROTOCOL.md`.
  2. Under W18 a response whose last value of a field is `null` reads that field as absent (`{"seq":7,"seq":null}` is refused as "field `seq` is required"); Go's `encoding/json` leaves an `int64` unchanged on `null` and would read 7 (adversary round 2, N25). The slice tests the W18 reading. Founder, with the next change to `PROTOCOL.md`.
- 2026-12-02, after slice W1 (the lead's note). `MAPPING.md` open point 14 names "`GET /v1/events/{seq}` and ... a stream" as its subject and then lists slice B1, which serves neither; add "and the event lines of a historical query" to the subject. The §8 row is exact (cold review of W1 at `7103c52`). Tidy, low.
- 2026-12-02, after slice E0 (the lead's note). Two points of wording in `LEDGER.md`'s first `d9c89c7` entry (the live-start bound), for slices E5 and E8 to settle when they port it: the bound of a not-ready reader is the cached persisted-watermark read, which reads 0 only while the endpoint is down, not a literal 0; and `ToSequence` is lowered for `FromLatestSchemaType` as well as for `FromNow` and `LatestN`. Check both against `live_start.go` at `d9c89c7`.

## 2026-12-02, slice E1 (from the reviews in `reviews/E1/` at `1c9a8c7`)

Two differences from Go that the slice does not settle. Each is the founder's.

1. `apply_schema` creates the current schema and leaves any other table as it is, returning success; the start-up check then refuses the table. Go's `ApplySchema` migrates naive timestamps and adds the origin columns, and its timestamp migration returns an error, `timestamp column %s has unsupported type %q`, for a `created` or `erasure_expires_at` column that is missing or of a type other than a timestamp (`postgresstore/timestamp_migration.go:64` at `d9c89c7`). `PLAN.md` section 2 leaves the migrations out but does not say that `apply_schema` reports success for a table it has not brought up to date (cold review finding 1). The lead recommends keeping the behaviour: one rule, that the start-up check refuses any table other than the current schema, covers every case. The alternative is for `apply_schema` to refuse a table it cannot bring up to date, as Go does in the cases above. The test `given_a_table_with_naive_timestamps_and_no_origin_when_applied_then_the_check_still_refuses_it` and the `MAPPING.md` row for `migrateTimestamps` record it as pending. Founder.
2. A catalogue value that is not UTF-8 fails `check_table`'s read (`CheckTableError::CatalogueQuery`), because `tokio-postgres` decodes text as UTF-8. Go scans the bytes into a string and prints them in the refusal with `%q` as `\x..` (`postgresstore/schema_check.go`, `readColumns`, `readIndexes`, `readNamed`). It can happen only on a database whose server encoding is not UTF-8, such as `SQL_ASCII`. The `%q` row of slice P5 asked the scanning slice to say what it does; the `MAPPING.md` row for `checkSchema`'s errors points here (cold review finding 2). Founder.
- 2026-12-02, slice E1 (from the reviews in `reviews/E1/`). Two notes the slice leaves:
  1. Go's `TestPostgresTableFromEnv_GivenALongTestName_CreatesEveryIndexOfApplySchema` (`internal/testutil`) tests Go's test fixture, not `ApplySchema`. It has no MAPPING row; it goes with the `gotoes-testkit` port (fidelity reviews at `1c9a8c7` and `f5fa306`). Mapping, with A8.
  2. `check_table` with an empty table name is not tested (adversary round 2, m29, class (c)); `check_table` has no library caller yet. Add the test with the store's start, which is its first caller.
