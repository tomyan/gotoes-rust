Commit: b46fdbc242e00e6d358bd19691766212c3da90ab
Verdict: pass

# Fidelity review, slice A6: sequence reference markers

Base 2ed3b47a21cab610e507755edffe78f52e595578 (current `main`). Go reference: gotoes `main` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`golden/SOURCE`). The local Go clone is at efa2219; `git diff 9bdd029 efa2219 -- internal/store/` is empty, so the Go tests below are the same at both.

This is the sixth review. The fifth passed 9dda01d0c5994a2f4735014d209ee061ff1b50e3, the fourth 50906ebd56688465b88b0b5df4cf04f89d5b113d, and the third a0bb7cf77a3920506cb37ab5f0da069993064575. Between a0bb7cf and 50906eb the branch was rebased onto `main`; that diff touches nothing under `crates/gotoes/src/seq_ref/`, `seq_ref.rs`, `crates/gotoes/tests/` or `golden/seq_ref.json`. The checkout's HEAD is b551543, a later commit that changes only files under `reviews/` (`git diff --stat b46fdbc b551543`).

`git diff 50906eb 9dda01d` was read in full. Outside `reviews/` it changes three files. `golden/gen/main.go` and `golden/seq_ref.json` each gain the same two patch rows: "one located marker given twice, the higher position first" and "two spans with one start, the longer given first". Go refuses both with "its marker's span ... is not in the encoded data", for batch position 0 and for batch position 1. `table_tests.rs` changes two counts: patch cases go from 74 to 76, and the cases Go refuses from 49 to 51. No assertion was removed or loosened, and no library code changed. Both new rows have markers that tie on their start. For two elements Go's `sort.Slice` uses insertion sort and keeps the order given, which is the order the MAPPING row for `PatchSeqRefMarkers` gives for ties. `git diff 9dda01d b46fdbc` was also read in full. Outside `reviews/` it adds three more patch rows to `golden/gen/main.go` and `golden/seq_ref.json`, and Go refuses all three:
- "two spans with one start, the shorter given first": position 0, the data holds "1234" at 1:5;
- "two markers with one span, the higher marker given first": position 0, the data holds "1234567890123456" at 1:17, not 6543210987654321;
- "two markers with one span, the lower marker given first": position 1, its span 1:17 is not in the encoded data.

The only other change is in `table_tests.rs`, where two counts move: patch cases from 76 to 79, and refused cases from 51 to 54. Again no assertion was removed or loosened, and no library code changed. For two elements Go's insertion sort keeps the order given, and Rust gives the same result for each row.

Every Go test and table case was read again against the Rust tests at b46fdbc.

Nothing is missing and nothing is weakened. Every Go test function and every table case has a Rust test with the same inputs and the same expected value or error text.

## What was run

- Go: `go test ./internal/store -run SeqRefMarker -count=1` passes (16 test functions, 12 subtests).
- Rust: `cargo test -p gotoes` passes whole: 149 unit tests, 53 of them in `seq_ref` (the same 53 as at a0bb7cf, 50906eb and 9dda01d), and 15 in `tests/public_api.rs`.
- Golden files: `golden/gen/main.go` at b46fdbc was run against an extract of Go 9bdd029 (`git archive`, in the scratchpad, as `internal/zz_goldengen`) into an empty directory. `events.json`, `filter_contract.json`, `query_options.json`, `seq_ref.json` and `times.json` are each byte for byte the committed file.

## Go tests and their status

Rust test names are in `crates/gotoes/src/seq_ref/`; the file is given once per group.

### `internal/store/seq_ref_markers_test.go` -> `markers_tests.rs`

| Go test or case | Status | Rust test |
|---|---|---|
| `fixedMarkers` (helper) | ported | `fixed_markers`: same values in order, then the last for ever; also counts calls |
| `TestRandomSeqRefMarker_GivenManyDraws_...SixteenDigitsInsideTheRange` | ported | `given_many_draws_when_drawn_then_each_is_sixteen_digits_inside_the_range`: 10,000 draws, no error, both bounds, 16 digits |
| `TestSeqRefMarkers_GivenASourceThatRepeatsOnce_...` | ported | `given_a_source_that_repeats_once_when_two_are_taken_then_the_repeat_is_skipped`: same three values, same two results |
| `TestSeqRefMarkers_GivenASourceStuckOnOneValue_...` | ported | `given_a_source_stuck_on_one_value_when_a_second_is_taken_then_refuses_after_the_bounded_draws`: same text, plus the variant and the count of draws |
| `TestSeqRefMarkers_GivenASourceOutsideTheRange_...` / below the floor | ported | `given_a_source_outside_the_range_when_taken_then_refuses`, case "below the floor": same value, same text |
| the same / above the ceiling | ported | the same test, case "above the ceiling" |
| `TestSeqRefMarkers_GivenASourceThatFails_...` | ported | `given_a_source_that_fails_when_taken_then_returns_its_error`: text "entropy unavailable" |

### `internal/store/seq_ref_find_test.go` -> `find_tests.rs`

| Go test or case | Status | Rust test |
|---|---|---|
| `markerA`, `markerB` | ported | `MARKER_A`, `MARKER_B`, same values |
| `errEntropy` | out of scope | declared here, used only by `prepare_batch_event_test.go` (payload typing slice) |
| `..._GivenTwoMarkersInNestedData_...` | ported | `given_two_markers_in_nested_data_when_found_then_each_is_located_at_its_digits`: same bytes, 31:47 and 73:89, both slices of the data checked |
| `..._GivenAMarkerEncodedBesideOtherKeys_...` | ported | `given_a_marker_encoded_beside_other_keys_when_found_then_it_is_located`: 15:31 |
| `..._GivenAMarkerMissingFromTheData_...` | ported | `given_a_marker_missing_from_the_data_when_found_then_refuses_naming_the_reference`: same text |
| `..._GivenTheMarkerDigitsElsewhereInTheData_...` / as another number, inside a string, inside a longer number | ported (3 of 3) | `given_the_marker_digits_elsewhere_in_the_data_when_found_then_refuses_as_repeated`: same three inputs, same text |
| `..._GivenTheOnlyOccurrenceInsideALongerToken_...` / a digit before, a digit after, a fraction after, an exponent, an upper-case exponent before, an exponent sign before, a sign before | ported (7 of 7) | `given_the_only_occurrence_inside_a_longer_token_when_found_then_refuses`: same seven inputs, same text |
| `..._GivenNoMarkers_...` | ported | `given_no_markers_when_found_then_returns_none` |

### `internal/store/seq_ref_patch_test.go` -> `patch_tests.rs`

| Go test or case | Status | Rust test |
|---|---|---|
| `locate` (helper) | ported | `locate` |
| `..._GivenTwoMarkersInNestedData_...` | ported | `given_two_markers_in_nested_data_when_patched_then_each_holds_its_positions_sequence_and_nothing_else_changes`: same bytes, markers out of data order, seqs 10, 11, 12, same output |
| `..._GivenNoMarkers_...` | ported | `given_no_markers_when_patched_then_the_data_is_returned_unchanged`: same bytes; also that the data is borrowed (MAPPING row for `PatchSeqRefMarkers`) |
| `..._GivenAMarkerNamingAPositionWithoutASequence_...` | ported | `given_a_marker_naming_a_position_without_a_sequence_when_patched_then_refuses`: same text |
| `..._GivenASpanNotHoldingTheMarker_...` | ported | `given_a_span_not_holding_the_marker_when_patched_then_refuses`: same text |
| `..._GivenASpanPastTheData_...` | ported | `given_a_span_past_the_data_when_patched_then_refuses`: same text |

Each error is compared as the whole Go text, and as the typed variant with its fields; none is checked only for being an error.

## Other Go tests that name these functions

No Go test outside the three files asserts the behaviour of `SeqRefMarkers`, `RandomSeqRefMarker`, `FindSeqRefMarkers` or `PatchSeqRefMarkers` directly. Every other use is through a store or `PrepareBatchEvent`, and belongs to a later slice:

| Go file | Use | Status |
|---|---|---|
| `internal/store/prepare_batch_event_test.go` | `PrepareBatchEvent` with `NewSeqRefMarkers(source)`; asserts the markers a prepared payload carries | out of scope: `PrepareBatchEvent` and `EventSeqRef` resolution come with payload typing (MAPPING, `EventSeqRef` row) |
| `internal/testutil/seq_ref_encoding_contract.go`, `memorystore/seq_ref_encoding_test.go`, `postgresstore/seq_ref_encoding_test.go` | a store built with a chosen marker source; asserts what an append stores or refuses | out of scope: the stores' batch paths |
| `internal/testutil/seq_ref_random.go` | a seeded source over the same range, for the contract's random payloads; reads `MinSeqRefMarker` and `MaxSeqRefMarker` and asserts nothing about them | out of scope: store contract |
| `postgresstore/append_statement_sql_test.go`, `append_statement_as_written_test.go` | `SeqRefMarker` values fed to the append statement and `SeqRefsAsWritten` | out of scope: PostgreSQL store; `SeqRefsAsWritten` is "not yet mapped" in MAPPING |
| `postgresstore/health_hole_internal_test.go`, `at_least_sequence_internal_test.go`, `memorystore/export_test.go`, `postgresstore/export_test.go` | pass `RandomSeqRefMarker` or a source to a store constructor | out of scope: store construction |

## Rust tests beyond the Go tests

Each was checked against the Go source or against Go's own output; none asserts behaviour Go does not have, other than the differences MAPPING records.

- `table_tests.rs` (6 tests): 82 find cases, 79 patch cases, 54 of them refused (9dda01d and b46fdbc add the five tie rows above; a0bb7cf added one reference or one located marker given twice, alone and with another between: Go locates both and refuses the patch for the overlapping span), each of the 256 byte values before and after a positive marker and a negative one, and each inside a span, against `golden/seq_ref.json`, which is Go's output and was regenerated identically. The bytes refused beside a marker are `+-.0123456789Ee`, as `continuesNumber` has them.
- `markers_tests.rs`: the range constants (Go source); out-of-range cases zero, negative and `i64::MAX` (same branch of `Next`); the eighth draw used after seven repeats, a new value handed out after a refusal, a source failing after a repeat, both ends of the range accepted (all follow from `Next` as written, `maxSeqRefMarkerDraws = 8`); the tests of `marker_from_random_bits` check the rejection sampling Go leaves to `crypto/rand.Int` (MAPPING row for `RandomSeqRefMarker`); the refusal carried in the source's error type (MAPPING row for `SeqRefMarkerSource`).
- `markers_tests.rs`, added in 55919d5: a repeat of the marker before the last is drawn again, and a source stuck on it is refused after eight draws (Go's `used` map holds every marker handed out); a source stuck outside the range is refused after one draw each time; after each kind of refusal an earlier marker is still a repeat (`Next` removes nothing from `used`); `draw_marker` gives Go's `"draw a sequence reference marker: %w"` text; 10,000 real draws are spread over the range (a property of `crypto/rand.Int`, uniform over the span).
- `markers_tests.rs`, added in a0bb7cf: the first marker and the 151st, returned again after 301 markers, are passed over (Go's `used` map holds every marker handed out); fifty offsets past the range in a row are each thrown away (`crypto/rand.Int` puts no bound on its draws; MAPPING row for `RandomSeqRefMarker`).
- `find_tests.rs::given_markers_already_located_elsewhere_...`: Go overwrites `Start` and `End` the same way.
- `patch_tests.rs::given_a_marker_when_patched_then_the_result_is_new_bytes`: Go returns a new buffer whenever there is a marker.
- `error_tests.rs`: each text is Go's format string. The `Draw` text is Go's `"draw a sequence reference marker: %w"`. The earlier reviews ran Go's `%q` on the two byte strings these tests quote (`a"b\\\n\xff` and `café € 😀 U+FFFD`): Go's output is what the tests expect. `given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is`, added in 55919d5, asserts text that is not Go's: for U+0085, U+00A0, U+00AD, U+2028, U+200B, U+FEFF, U+E0001 and, since a0bb7cf, U+0378 and U+E000, Go's `%q` writes `\u0085`, `\u00a0`, `\u00ad`, `\u2028`, `\u200b`, `\ufeff`, `\U000e0001`, `\u0378` and `\ue000` (run for each in the earlier reviews; `error_tests.rs` is unchanged since a0bb7cf; the test's comment now names these escapes correctly), and the test expects the characters as they are. This is the difference the "proposed" MAPPING row for the errors records, and the row names the test file; it is the only assertion in the slice that differs from Go.
- `tests/public_api.rs` (6 added tests; the sixth patches a marker of 0 with markers and sequences local to a function, and gets borrowed data when there is no marker, both as Go's source and the MAPPING row for `PatchSeqRefMarkers` have it): the same behaviour through public items only, and the error variants' fields and trait bounds, which are Rust form (MAPPING row for the errors).

## Not applicable

- A negative `BatchIndex`, `Start` or `End`: the Rust fields are `usize` (MAPPING row for `store.SeqRefMarker`). No Go test gives one.
