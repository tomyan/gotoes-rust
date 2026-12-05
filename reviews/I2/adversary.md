Commit: 57f94e3c8dc8c69d2268bbbb13f3f3ffbd0aec4f
Verdict: pass

# Test adversary, slice I2, round 1

Base ba372f0dd2378da7ec338eddfee3d8a3195bb373. Each attempt was applied to a
scratch worktree at the commit and run with
`timeout 300 cargo nextest run -p gotoes-protocol --no-fail-fast` (124
tests; no other crate depends on `gotoes-protocol`). Doc tests are not run by
nextest and were not counted.

## Attempts caught

| # | File | Wrong implementation | Caught by |
|---|------|----------------------|-----------|
| sr1 | seq_ref.rs | `-if index < position` / `+if index <= position` | `seq_ref::tests::given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused`, `public_api::given_only_public_items_then_a_refused_reference_is_read` |
| sr3 | seq_ref.rs | `batch_index` check moved before the repeat check: `+if usize::try_from(batch_index).map_or(true, \|i\| i >= position) { return Err(NotEarlier { batch_index }); }` | `given_a_negative_batch_index_then_the_marker_is_checked_first`, `given_one_reference_with_several_faults_then_range_comes_before_repeat_before_position` |
| sr4 | seq_ref.rs | `-(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER)` / `+(MIN_SEQ_REF_MARKER..MAX_SEQ_REF_MARKER)` | `given_references_that_meet_every_rule_then_the_batch_passes` |
| sr9 | seq_ref.rs | `+(MIN_SEQ_REF_MARKER+1..=MAX_SEQ_REF_MARKER)` | `given_references_that_meet_every_rule_then_the_batch_passes` and two more |
| sr5 | seq_ref.rs | `seen` made per event: `+let mut local = BTreeSet::new(); let seen = &mut local;` in `checked_event` | `given_a_marker_repeated_in_the_request_then_the_batch_is_refused_at_the_second_use` |
| sr6 | seq_ref.rs | `-batch_index: index,` / `+batch_index: position - 1,` in the built `SeqRefMarker` | `given_references_that_meet_every_rule_then_the_batch_passes` |
| sr7 | seq_ref.rs | `-usize::try_from(batch_index)` / `+batch_index as u32 as usize` | `given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier` |
| sr8 | seq_ref.rs | error position off by one for event 0 | `given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused` |
| wn1 | wire_name.rs | `-[Self::SchemaTypeDiffers, Self::PayloadDiffers]` / `+[Self::PayloadDiffers]` | `wire_name::tests::given_each_reason_go_defines_then_it_is_read_as_known`, `error::tests::given_the_reasons_then_they_are_go_s_text` |
| wn2 | wire_name.rs | `+name.trim().to_lowercase().parse().ok()` for `HealthState` | `given_any_other_text_then_it_is_kept_as_other` |
| wn3 | wire_name.rs | reason matched by `starts_with(name)` | `given_any_other_text_then_it_is_kept_as_other` |
| hr1 | health.rs | `+health.reasons.iter().take(1)` | `health::tests::given_a_store_s_health_then_the_response_holds_its_state_time_and_reasons` |
| st1 | error/kind.rs | `-WaitTimeout => REQUEST_TIMEOUT` / `+GATEWAY_TIMEOUT` | `given_the_table_of_section_10_then_each_kind_has_its_name_and_status` |
| st2 | error/kind.rs | `-Unknown { status, .. } => *status` / `+Unknown { .. } => INTERNAL_SERVER_ERROR` | `given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_with_status_kind_and_message` |
| st3 | error/kind.rs | reason encoded with `{reason:?}` | `given_the_reasons_then_they_are_go_s_text` and two more |
| is1 | fields.rs | `-seq.get() <= crate::MAX_SEQUENCE` / `+seq.get() < crate::MAX_SEQUENCE` | `append::response_tests::given_a_response_then_seq_decodes`, `batch::tests::given_a_response_then_seqs_decode_and_encode_in_order` |
| br1 | batch.rs | only `seqs[0]` range-checked, the rest only `Seq::try_from` | `given_a_sequence_out_of_range_at_any_position_then_the_response_is_refused_naming_it`, `given_two_sequences_out_of_range_then_the_first_is_named` |
| br2 | batch.rs | `seqs` read as `Vec<f64>` (accepts `7.0`, `1e0`, `-0`) | does not compile (`issued_sequence` takes `i64`); the `-0`/`7.0`/`1e0` rows of `RESPONSE_REFUSALS` and the `seqs` refusal table cover the read |
| wt1 | limits.rs | `+.clamp(Duration::from_millis(1), MAX_WAIT_TIMEOUT)` | `limits::tests::given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped` |
| wt2 | limits.rs | requested truncated to whole milliseconds | same test |
| ce1 | crate_error.rs | `-Self::SeqRef(error) => (error, error.kind())` / `+(error, StoreErrorKind::Other)` | `crate_error::tests::given_a_refused_reference_then_the_error_holds_it_with_its_text_and_kind` |
| ce2 | crate_error.rs | `source()` returns the held error | both `crate_error` tests |
| ce3 | crate_error.rs | Display prefixed with `gotoes-protocol: ` | both `crate_error` tests, `public_api::given_only_public_items_then_a_refused_error_body_is_read` |

## Attempts that passed and are not wrong

These pass, and give the same result as the commit for every input; they
are listed so that the founder can see them.

- sr2 (seq_ref.rs): repeat check before range check.
  ```diff
  -    if !(MIN..=MAX).contains(&marker) { return Err(MarkerOutOfRange { marker }); }
  -    if !seen.insert(marker) { return Err(MarkerRepeated { marker }); }
  +    if !seen.insert(marker) { return Err(MarkerRepeated { marker }); }
  +    if !(MIN..=MAX).contains(&marker) { return Err(MarkerOutOfRange { marker }); }
  ```
  Equivalent: a marker is only in `seen` if its earlier use passed the range
  check (any failure ends the check), so a repeated marker is always in
  range.
- sr10 (seq_ref.rs): insert a marker into `seen` only after its
  `batch_index` passes. Equivalent for the same reason.
- wn4 (wire_name.rs): `-fmt::Display::fmt(value, formatter)` /
  `+write!(formatter, "{value}")`. Same text; it differs only in passing on
  width and fill flags.
- hr3 (health.rs): both times converted to UTC in `From<&Health>`.
  ```diff
  -            since: health.since,
  +            since: health.since.to_offset(time::UtcOffset::UTC),
  ...
  -            since: reason.since,
  +            since: reason.since.to_offset(time::UtcOffset::UTC),
  ```
  The result is equal to the commit's under `OffsetDateTime`'s `==` (it
  compares instants) and encodes to the same JSON; only `.offset()` on the
  response differs. I judge it not a wrong implementation, since the row
  says the response holds the store's time and the instant is unchanged. If
  the founder wants the offset kept as given, the test needed is: in
  `given_a_store_s_health_then_the_response_holds_its_state_time_and_reasons`,
  assert `response.reasons[0].since.offset() == began.offset()` (began is
  `+01:00`), and the same for a non-UTC `health.since`.

## Class (c) variants that passed

- ek1 (error/kind.rs): unknown kind with a 2xx status given as 500.
  ```diff
  -            _ => Self::Unknown { status,
  +            _ => Self::Unknown { status: if status.is_success() { StatusCode::INTERNAL_SERVER_ERROR } else { status },
  ```
  Hides behind a status no test sends (`decode` is for 400 and above).
  Refused by adding 200 to the statuses of
  `given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_with_status_kind_and_message`.
- wn5 (wire_name.rs): `HealthCondition` names read after
  `name.replace('-', "_")`, so `hole-open` is known. Picked as a
  normalisation the list of `given_any_other_text_then_it_is_kept_as_other`
  does not hold, after the case and space normalisations were refused.
  Refused by adding `"hole-open"` to that list.

## Class (a) and (b) variants that passed

None.
