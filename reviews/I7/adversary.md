Commit: 0273e81ae0397df4fa4bb0b561546f6c3454a9e0
Verdict: pass

# Slice I7: test adversary, round 2

Since round 1 (1164bd3), fe954e9 adds the assertions proposed for m12 to
crates/gotoes-protocol/src/append/tests.rs, and 0273e81 changes
MAPPING.md only. Each attempt was applied alone in a fresh worktree of
0273e81 and run with `cargo nextest run -p <crate>`. No class (a), (b)
or (c) variant passed.

## m12 re-checked

| # | Wrong implementation | Caught by |
|---|---|---|
| m12 | decode: `ErasureConfig::at(time_text::in_utc(time)?)` | `append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc`, `append::tests::given_an_erasure_time_past_year_9999_in_utc_then_encoding_fails` |
| m12b | decode: `ErasureConfig::at(time_text::in_utc(time).unwrap_or(time))` | `append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc` |

## New attempts, and round-1 attempts re-run

| # | Wrong implementation | Caught by |
|---|---|---|
| m13 | encode: `ErasureConfig::at(time)` (no conversion to UTC) | both `append::tests` erasure tests above |
| m13b | encode: `ErasureConfig::at(time_text::in_utc(time).unwrap_or(time))` | `append::tests::given_an_erasure_time_past_year_9999_in_utc_then_encoding_fails` |
| m14 | `Some(ErasureConfig::default())` encoded as absent | `append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc` |
| m20 | `ErrorKind::Unknown` without a width writes `kind (status)` | `error_body::tests::given_a_width_then_the_kind_s_name_is_padded` |
| m21 | `idempotency_conflict` `position` read as `f64` and cast | `decode_tests::given_a_position_written_7_0_1e0_or_minus_0_then_the_body_is_refused` |
| m22 | server `Error::source` returns `Some(held)` for `ZeroDuration` | `error::tests::given_each_variant_then_its_text_and_source_are_the_held_error_s` |
| m23 | `Last-Event-ID` with spaces trimmed before parsing | `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`, `table_tests::given_each_configuration_and_last_event_id_then_the_stream_options_are_gos` |

m1 and m5 (see round 1) still pass. Both are equivalent to the commit:
the held errors ignore width and precision, so dropping the formatter
changes no output. The code of m7 is unchanged, and it stays equivalent
for the same reason as in round 1.

## Class (c) survivors

None.

# Round 1 (commit 1164bd36e536a52887311f314c8175f12144b730, verdict fail)


Base 795ec5c03b9c89651b2e5645548dd2ab9f100f1a. Each attempt was applied
alone in a worktree of the commit and run with `cargo nextest run -p
<crate>` for the crate it touches (gotoes-protocol has no dependants in
the workspace, so its own suite is the whole of what could catch it).
Baseline: gotoes-authorise 75, gotoes-server 64, gotoes-protocol 131,
gotoes 365, all passed.

### Survivor of class (a)

#### m12: decoding converts the erasure time to UTC

```diff
--- a/crates/gotoes-protocol/src/append.rs
+++ b/crates/gotoes-protocol/src/append.rs
@@ -115,7 +115,7 @@ fn erasure(fields: &mut Fields) -> Result<Option<ErasureConfig>, String> {
     Ok(Some(match expires_at {
-        Some(time) => ErasureConfig::at(time),
+        Some(time) => ErasureConfig::at(time_text::in_utc(time)?),
         None => ErasureConfig::default(),
     }))
```

All 131 gotoes-protocol tests pass. It is the encoder's line
(`erasure_in_utc`) copied into the decoder, a plausible slip now that both
sides are written with `ErasureConfig::at`. It changes two results:

- A request whose `erasure.expires_at` has an offset (`+01:30`) decodes
  to a time at UTC, not at the offset sent. `OffsetDateTime`'s `==`
  compares instants, so
  `given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc`
  does not see it. The `gotoes` crate keeps the offset sent, as Go's
  `time.Time` does, and the health response's tests check this with
  `.offset()` (health/tests.rs:306). For erasure, nothing checks it.
- A request with `"expires_at":"9999-12-31T23:59:59-01:00"` is refused
  on decoding, where the commit accepts it and fails only on encoding.

I confirmed both with a probe test. It passes on the commit and fails
under m12 (`left: +00:00:00, right: +01:30:00`).

Test needed: in
`append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc`,
assert
`request.erasure.and_then(|e| e.expires_at).map(OffsetDateTime::offset) == Some(offset!(+1:30))`.
Also assert that a request whose time has no UTC form
(`9999-12-31T23:59:59-01:00`) decodes, and is refused only on encoding.

### Class (c) survivors

None.

### Equivalent: they passed, but no output differs today

These pass and change nothing an application can observe with the
commit's types. Each test that compares with the held error formatted the
same way would catch them as soon as a held error used the formatter or
gained a source. I list them for the founder, and none of them fails the
slice.

- m1, gotoes-authorise `Error::fmt`:
  `Self::ReadFilter(refusal) => write!(formatter, "{refusal}")`. It drops
  the formatter, but `ReadFilterError` writes with `write!` and ignores
  width and precision, so the output is the same. Caught once a refusal
  pads, by
  `error::tests::given_a_width_and_a_precision_then_the_error_is_written_as_the_refusal_is`.
- m5, gotoes-server `Error::fmt`: `write!(formatter, "{}", self.held().0)`.
  Same reasoning, since `StreamRequestError` and `ZeroDurationError` use
  `write_str`. Would be caught by
  `error::tests::given_a_width_then_the_error_is_written_as_the_held_error_is`.
- m7, gotoes-server `Error::source`:
  `match self { Self::StreamRequest(StreamRequestError::InvalidLastEventId(r)) => Some(r), _ => None }`.
  Only that variant has a source today.

### Caught

| # | Wrong implementation | Caught by |
|---|---|---|
| m2 | authorise `Error::source` returns `Some(refusal)` | `error::tests::given_a_read_filter_refusal_then_its_text_and_source_are_the_refusal_s`, `public_api::given_a_refusal_then_the_crate_error_holds_it_and_writes_its_text` |
| m3 | `Selector::fmt` uses `write_str` | `refusal::tests::given_a_width_then_each_selector_is_padded` |
| m4 | `FilterSource::fmt` uses `write_str` | `refusal::tests::given_a_width_then_each_filter_source_is_padded` |
| m6 | server `Error::source` returns `Some(held)` | `error::tests::given_each_variant_then_its_text_and_source_are_the_held_error_s`, `..._the_source_is_the_held_error_s_own` |
| m8 | server `ZeroDuration` kind `StoreClosed` | `error::tests::given_each_variant_then_its_text_and_source_are_the_held_error_s` |
| m9 | `Last-Event-ID` trimmed before parsing | `resume::tests::given_a_last_event_id_holding_a_tab_then_it_is_refused_as_not_a_sequence_with_a_source` and 2 others |
| m10 | whitespace in `Last-Event-ID` refused as `LastEventIdNotText` | `resume::tests::given_a_last_event_id_holding_a_tab_then_it_is_refused_as_not_a_sequence_with_a_source` |
| m11 | `ErasureConfig::at` converts to UTC | `event::builder_tests::given_a_time_then_at_makes_an_erasure_at_that_time_and_default_has_none` |
| m13 | encoding drops the conversion to UTC | `append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc`, `..._past_year_9999_in_utc_then_encoding_fails` |
| m14 | `Some(ErasureConfig::default())` encoded as absent | `append::tests::given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc` |
| m15 | `time_text::format` drops the conversion to UTC | 5 tests in `time_text::tests` and `health::tests` |
| m16 | `marker` read as `f64` and cast | `batch::tests::given_a_marker_or_batch_index_written_7_0_1e0_or_minus_0_then_it_is_refused` |
| m17 | `batch_index` read as `f64` and cast | the same test |
| m18 | `invalid_seq_ref` `position` read as `f64` and cast | `decode_tests::given_a_position_written_7_0_1e0_or_minus_0_then_the_body_is_refused` |
| m19 | `event_already_exists` `position` read as `f64` and cast | the same test |
| m20 | `ErrorKind::Unknown` without a width writes `kind (status)` | `error_body::tests::given_a_width_then_the_kind_s_name_is_padded` |
