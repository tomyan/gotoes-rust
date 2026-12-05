Commit: 48b999dc15c681b47ac8533778363836be213fd5
Verdict: capped

# Test adversary, slice I2, round 2

Re-stamped on 48b999dc15c681b47ac8533778363836be213fd5, the merge of origin/main f77c894: `git diff --stat 2699202 48b999d` shows only `PLAN.md` (one line), and since 54c85bf only `PLAN.md` and `reviews/I2/` changed.

Re-stamped on 54c85bf020f20c7d666022aefa7dc6c0747c78ba, the merge of origin/main (458d056, slice I5b): `git diff d20d1be 54c85bf` is empty for `crates/gotoes-protocol`, `crates/gotoes`, `Cargo.toml` and `Cargo.lock`, and item 6 of "2026-12-04, slice I2" in `TIDY.md` is unchanged.

Re-stamped again on d20d1be49fe804d9d1fe414d5720042cb372240e: it differs from 1f23ccc only in `TIDY.md` and `reviews/`; item 6 still states wn7 (class (b)) and ek4 (class (c)) correctly, now saying their tests are not written and the wn7 test would pin the mismatch.

Re-stamp: this is round 2 confirmed again on 1f23ccc84790f2be3f144a0c8f78bd8b1e4a8622, a commit
with no code change. `git diff --stat d8e4044 1f23ccc` shows only `TIDY.md` and `reviews/`. Item 6 of
"2026-12-04, slice I2" in `TIDY.md` states the wn7 survivor correctly (class (b), the cause
in `IdempotencyConflictReason`'s `Display`, both possible fixes) and names this report. The
findings below were made at d8e40445b2947b7361947d008db6b71240ea8d0e and still hold.

Changes since 57f94e3: `ErrorKind` implements `Display` (`formatter.pad(self.name())`,
src/error.rs), `WireName` pads text it does not know (`formatter.pad(text)`,
src/wire_name.rs), and tests for the round-1 notes (ek1, wn5, hr3). Each
attempt was applied to a scratch worktree at d8e4044 and run with
`timeout 300 cargo nextest run -p gotoes-protocol --no-fail-fast` (127
tests). I re-ran all 30 round-1 attempts and 6 new ones aimed at the new code.

## Round-1 attempts re-run

- Every attempt caught in round 1 is still caught.
- hr2 and hr3 (times converted to UTC in `From<&Health>`) are now caught by
  `health::tests::given_a_store_s_health_with_offsets_then_the_response_keeps_them`.
- ek1 (an unknown kind with a 2xx status given as 500) is now caught by
  `error::tests::given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_with_status_kind_and_message`.
- wn5 (`-` read as `_` in condition names) is now caught by
  `wire_name::tests::given_any_other_text_then_it_is_kept_as_other`.
- wn4 (`write!(formatter, "{value}")` for a known name) used to pass because
  it gave the same result. It now loses padding, and
  `wire_name::tests::given_a_width_then_known_and_other_names_are_padded_alike`
  catches it.
- sr2 and sr10 still pass. They give the same result for every input (see
  round 1).
- br2 still does not compile.

## New attempts

| # | File | Wrong implementation | Result |
|---|------|----------------------|--------|
| wn6 | wire_name.rs | `-Name::Other(text) => formatter.pad(text),` / `+Name::Other(text) => formatter.write_str(text),` | caught: `given_a_width_then_known_and_other_names_are_padded_alike` |
| ek2 | error.rs | `-formatter.pad(self.name())` / `+formatter.write_str(self.name())` | caught: `error::tests::given_a_width_then_the_kind_s_name_is_padded` |
| ek3 | error.rs | applies width and alignment by `write!`, ignores precision | caught: `given_a_width_then_the_kind_s_name_is_padded` |
| wn7 | wire_name.rs | `-Name::Known(value) => fmt::Display::fmt(value, formatter),` / `+Name::Known(value) => formatter.pad(&value.to_string()),` | **passed** |
| ek4 | error.rs | `+match self { ErrorKind::Unknown { status, kind } if formatter.width().is_none() => write!(formatter, "{kind} ({status})"), _ => formatter.pad(self.name()) }` | **passed** |

## Class (a) and (b) variants that passed

- **wn7, class (b).** A known name is padded through `to_string()` and does
  not go through its own `Display`. For `HealthState` and `HealthCondition`,
  whose `Display` already pads, this gives the same result. For
  `WireName<IdempotencyConflictReason>` it does not: `IdempotencyConflictReason`'s
  `Display` (crates/gotoes/src/idempotency.rs) uses `write_str` and ignores
  width and precision. So at the commit, `format!("{:>20}", known_reason)`
  is `payload differs` with no padding, while an unknown reason gets padded;
  under wn7 both get padded. An author could write this edit without meaning
  to. It changes results only when an application formats a conflict reason
  with a width or precision, which is rare. The test that would refuse it:
  in `wire_name/tests.rs`,
  `assert_eq!(format!("[{:>17}]", WireName::from(IdempotencyConflictReason::PayloadDiffers)), "[payload differs]")`.
  Note for the founder: that test would pin the mismatch where known and
  unknown reasons are formatted differently. The other fix is to make
  `IdempotencyConflictReason`'s `Display` use `formatter.pad`, as
  `HealthState` does (a change in the `gotoes` crate). wn7 would then give
  the same result as the commit and need no test. Either way, the founder
  should decide which formatting is intended.

## Class (c) variants that passed

- **ek4.** `ErrorKind::Unknown` writes `rate_limited (429 Too Many Requests)`
  when no width is given. It hides behind a format the new test does not use:
  the table test's `to_string()` check covers only the 20 known kinds, and the
  test of `Unknown` always passes a width. The test that would refuse it: in
  `given_a_width_then_the_kind_s_name_is_padded`, also
  `assert_eq!(unknown.to_string(), "rate_limited")`.

## Entries for TIDY.md

- `reviews/I2/adversary.md`, wn7, class (b): `WireName<IdempotencyConflictReason>`
  formats a known reason with `Display`, which ignores width and precision,
  but pads an unknown one. Needed: either a test
  `format!("[{:>17}]", WireName::from(IdempotencyConflictReason::PayloadDiffers)) == "[payload differs]"`
  in `crates/gotoes-protocol/src/wire_name/tests.rs`, or (founder's choice)
  `IdempotencyConflictReason`'s `Display` changed to `formatter.pad` with a
  width test in `gotoes`.

---

# Round 1 (commit 57f94e3c8dc8c69d2268bbbb13f3f3ffbd0aec4f, verdict pass)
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
