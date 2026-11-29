Commit: a0bb7cf77a3920506cb37ab5f0da069993064575
Verdict: pass

# Fidelity review, slice A6: sequence reference markers

Base e7ad7e3a28f7edd39f064c71494706256e2d004f. Go reference: gotoes `main` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514, own clone.

This is the third review. The first passed 0677654a2fe0bcb3533b7d26b0659e21cdaf2c2b and the second 55919d5523aa6194b596fc001594f2499e0460ac; `git diff 0677654 55919d5` and `git diff 55919d5 HEAD` were each read in full. Both only add to the test files: no ported test was removed or changed, apart from the counts of golden cases (find 75, then 80, now 82; patch 66, then 72, now 74) and the form of the field text in `tests/public_api.rs`, which asserts the same fields. Since 55919d5 no library code changed; a0bb7cf adds two tests, two cases to a third, four golden rows and corrects a comment.

Nothing is missing and nothing is weakened. Every Go test function and every table case has a Rust test with the same inputs and the same expected value or error text.

## What was run

- Go: `go test ./internal/store -run SeqRefMarker -count=1` passes (16 test functions, 12 subtests).
- Rust: `cargo test -p gotoes` passes whole: 148 unit tests, 53 of them in `seq_ref`, and 15 in `tests/public_api.rs`.
- Golden files, regenerated again for this commit: `golden/gen/main.go` copied into the Go clone as `internal/zz_goldengen`, run into an empty directory, then removed. `events.json`, `filter_contract.json`, `query_options.json`, `seq_ref.json` and `times.json` are each byte for byte the committed file.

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

- `table_tests.rs` (6 tests): 82 find cases, 74 patch cases (a0bb7cf adds one reference or one located marker given twice, alone and with another between: Go locates both and refuses the patch for the overlapping span), each of the 256 byte values before and after a positive marker and a negative one, and each inside a span, against `golden/seq_ref.json`, which is Go's output and was regenerated identically. The bytes refused beside a marker are `+-.0123456789Ee`, as `continuesNumber` has them.
- `markers_tests.rs`: the range constants (Go source); out-of-range cases zero, negative and `i64::MAX` (same branch of `Next`); the eighth draw used after seven repeats, a new value handed out after a refusal, a source failing after a repeat, both ends of the range accepted (all follow from `Next` as written, `maxSeqRefMarkerDraws = 8`); the tests of `marker_from_random_bits` check the rejection sampling Go leaves to `crypto/rand.Int` (MAPPING row for `RandomSeqRefMarker`); the refusal carried in the source's error type (MAPPING row for `SeqRefMarkerSource`).
- `markers_tests.rs`, added in 55919d5: a repeat of the marker before the last is drawn again, and a source stuck on it is refused after eight draws (Go's `used` map holds every marker handed out); a source stuck outside the range is refused after one draw each time; after each kind of refusal an earlier marker is still a repeat (`Next` removes nothing from `used`); `draw_marker` gives Go's `"draw a sequence reference marker: %w"` text; 10,000 real draws are spread over the range (a property of `crypto/rand.Int`, uniform over the span).
- `markers_tests.rs`, added in a0bb7cf: the first marker and the 151st, returned again after 301 markers, are passed over (Go's `used` map holds every marker handed out); fifty offsets past the range in a row are each thrown away (`crypto/rand.Int` puts no bound on its draws; MAPPING row for `RandomSeqRefMarker`).
- `find_tests.rs::given_markers_already_located_elsewhere_...`: Go overwrites `Start` and `End` the same way.
- `patch_tests.rs::given_a_marker_when_patched_then_the_result_is_new_bytes`: Go returns a new buffer whenever there is a marker.
- `error_tests.rs`: each text is Go's format string. The `Draw` text is Go's `"draw a sequence reference marker: %w"`. I ran Go's `%q` on the two byte strings these tests quote (`a"b\\\n\xff` and `café € 😀 U+FFFD`): Go's output is what the tests expect. `given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is`, added in 55919d5, asserts text that is not Go's: for U+0085, U+00A0, U+00AD, U+2028, U+200B, U+FEFF, U+E0001 and, since a0bb7cf, U+0378 and U+E000, Go's `%q` writes `\u0085`, `\u00a0`, `\u00ad`, `\u2028`, `\u200b`, `\ufeff`, `\U000e0001`, `\u0378` and `\ue000` (I ran it for each; the test's comment now names these escapes correctly), and the test expects the characters as they are. This is the difference the "proposed" MAPPING row for the errors records, and the row names the test file; it is the only assertion in the slice that differs from Go.
- `tests/public_api.rs` (6 added tests; the sixth patches a marker of 0 with markers and sequences local to a function, and gets borrowed data when there is no marker, both as Go's source and the MAPPING row for `PatchSeqRefMarkers` have it): the same behaviour through public items only, and the error variants' fields and trait bounds, which are Rust form (MAPPING row for the errors).

## Not applicable

- A negative `BatchIndex`, `Start` or `End`: the Rust fields are `usize` (MAPPING row for `store.SeqRefMarker`). No Go test gives one.
