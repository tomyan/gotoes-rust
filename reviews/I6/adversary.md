Commit: 1c47b1f5b3c605f4e5882a05a7786fb5e46a025d
Verdict: pass

# Test adversary, slice I6, confirmation on 1c47b1f

1c47b1f5b3c605f4e5882a05a7786fb5e46a025d follows the merge
64c0d22ceee2228b22c7fa30af8cf8f57d3ed463, which this report passed (next
section), through cc2415b and 1c47b1f. `git diff --stat 64c0d22 1c47b1f`
lists four files: `MAPPING.md`, `TIDY.md`, `reviews/I6/cold.md` and
`reviews/I6/fidelity.md`. Outside `reviews`, the diff changes one line in
each of two files:

- `MAPPING.md`, row `ErasureConfig`: the reason given for leaving the type
  exhaustive now says slice I6's brief kept its change to `gotoes-protocol`
  to one list (slice I3 was changing the crate at the time). The interface
  column and status do not change.
- `TIDY.md`, "2026-12-05, slice I6", item 4: the same reason is reworded,
  and the line numbers of the struct literals are corrected
  (`src/append.rs:117,136`, `src/time_text.rs:66`).

No source file, test or golden file changes, so no wrong implementation can
pass at 1c47b1f that did not pass at 64c0d22. The attempts and their
results from the rounds below stand. No tests were run for this
confirmation (another reviewer is running the gate in the tree); none is
needed, as the code and tests are byte for byte those at 64c0d22.


# Test adversary, slice I6, confirmation on the merge 64c0d22

64c0d22ceee2228b22c7fa30af8cf8f57d3ed463 merges origin/main at e2e18a6
(slices I3 and tidy T5) into `slice-I6` (dd367a7). The conflicts were
`TIDY.md` and `crates/gotoes-postgres/src/append/prepared.rs`.

## What the merge changes for this slice's tests

`git diff dd367a7 64c0d22` leaves `crates/gotoes` and
`crates/gotoes-authorise` unchanged. It reorganises `gotoes-postgres`
(`reader_error` becomes `reader_failure` and `reader_problem`; the
`append` module's imports and several test files are edited; in
`append/prepared.rs` the `pub(crate) use gotoes::{EventKey, PreparedEvent}`
re-export becomes a private import) and `gotoes-protocol` (the error body
and its tests move from `error` to `error_body`, `crate_error` is folded
into `error`). Round 2 named a `gotoes-protocol` test as
`error::tests::given_each_kind_when_decoded_...`; at the merge that test is
`error_body::tests::given_each_kind_when_decoded_...`.

## The unmodified suite

`cargo nextest run --workspace --all-targets --no-fail-fast`,
CARGO_BUILD_JOBS=4, under `timeout`, PostgreSQL set-up included: 1069
tests run, 1069 passed (18.9 s). (1055 at dd367a7; the 14 more come from
I3 and T5.)

## Earlier attempts rerun at the merge

Each was applied to a clean checkout of 64c0d22, run as above, and the
file restored with `git checkout --` afterwards; the worktree was clean at
the end. All nine were refused.

| Attempt (round) | Diff (in short) | Refused by at 64c0d22 |
|---|---|---|
| Empty `Only` gives no SQL owner condition (1) | `filter_sql.rs`: `owners.and_then(\|owners\| is_one_of("owner", owners, args))` | `filter_sql::tests::given_an_empty_list_of_owners_then_the_owner_condition_is_false_with_no_parameter` |
| Namespace `Some("")` dropped from SQL (1) | `filter_sql.rs`: `filter.namespace.as_deref().filter(\|n\| !n.is_empty())` | `filter_sql::tests::given_an_empty_namespace_value_then_it_is_a_namespace_condition_with_an_empty_parameter` |
| Wildcard list sent as `owner IN (...)` (1) | `filter_sql.rs`: `let owners = match &filter.owners { Only(o) => Some(o.as_slice()), Any => None };` | `filter_sql::tests::given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter` +3 |
| No agent sent as NULL (1) | `append/parameters.rs`: `event.origin.agent.clone(),` | `append::tests::parameter_tests::given_a_batch_then_each_value_is_the_one_its_parameter_describes` and 39 database tests |
| `FromStr` knows only the first reason (2) | `idempotency.rs`: `const ALL: [Self; 1] = [Self::SchemaTypeDiffers];` | `idempotency::reason_tests::given_each_reason_then_its_text_is_gos_and_reads_back`, `public_api_idempotency::given_only_public_items_then_a_reason_is_read_from_its_text`, `gotoes-protocol` `error_body::tests::given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status` +6 |
| Protocol knows only `payload differs` (1) | `wire_name.rs`: `(name == "payload differs").then_some(Self::PayloadDiffers)` | `wire_name::tests::given_each_reason_go_defines_then_it_is_read_as_known`, `error_body::tests::given_the_reasons_then_they_are_go_s_text` +1 |
| Protocol trims a reason before reading it (variant of round 1's case-and-blanks attempt) | `wire_name.rs`: `name.trim().parse().ok()` | `error_body::tests::given_a_reason_go_does_not_define_then_it_is_kept_as_the_text_sent` |
| Own position given a value (1) | `patch.rs`: `(0..=position)` | `seq_ref::patch_tests::given_a_marker_naming_the_event_itself_or_later_when_written_then_it_has_no_sequence`, `append::tests::prepare_tests::given_a_marker_naming_its_own_position_when_prepared_then_it_is_refused_naming_the_event`, `database_tests::append_tests::failure_tests::given_a_marker_that_cannot_be_written_as_a_position_when_appended_then_it_is_refused_before_anything_runs` +1 |
| New, at the conflict file: `prepared.rs` passes one position too many | `append/prepared.rs`: `seq_refs_as_written(.., &event.markers, position + 1)` | `append::tests::prepare_tests::given_a_marker_naming_its_own_position_when_prepared_then_it_is_refused_naming_the_event`, `database_tests::append_tests::failure_tests::given_a_marker_that_cannot_be_written_as_a_position_when_appended_then_it_is_refused_before_anything_runs` |

The round-1 and round-2 conclusions hold at the merge: no class (a), (b)
or (c) survivor, so the verdict stays `pass` and there are no entries for
`TIDY.md`.

## Class (c) variants that passed (merge)

None.

---

# Round 2 report (at dd367a71cb905a682e12074e5eb43e6ca8a9ee83, verdict pass), kept as written

# Test adversary, slice I6, round 2 of 2 (confirm pass)

Reviewed dd367a71cb905a682e12074e5eb43e6ca8a9ee83 (branch `slice-I6`).
Base a2189b5cd3c24ec212f88ced9d5c78c834421989. Go reference
`/home/user/gotoes` at d9c89c7. Round 1 was at
a0e5fe76a69dc1e45c2b22d133bf5a82f1f2d2bf; its report is kept in full below.

## Round-1 conclusions at dd367a7

`git diff a0e5fe7 dd367a7 -- . ':!reviews'` changes the doc comment of
`PrepareCause::MarkerSource` (`crates/gotoes/src/prepare/error.rs`) and the
reason column of two `MAPPING.md` rows (`DrawMarkerError` /
`RandomSourceError`, and `ParseConflictReasonError`: why neither is
`#[non_exhaustive]`). No code and no test changed, so every round-1 attempt
meets the same code and the same tests: the 65 refusals, the 3 equivalent
attempts and the absence of any class (a), (b) or (c) survivor still hold.
The unmutated commit passes all 1055 tests
(`cargo nextest run --workspace --all-targets --no-fail-fast`,
CARGO_BUILD_JOBS=4, PostgreSQL set-up included).

## Further attempts in round 2

Ten wrong implementations that round 1 did not list, each applied to a
clean checkout of dd367a7, run as above, and the file restored afterwards.
All ten were refused.

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| `seq_refs_as_written` gives one position too few | `patch.rs`: `(0..position)` to `(0..position.saturating_sub(1))` | `seq_ref::patch_tests::given_each_earlier_position_of_batches_up_to_twelve_when_written_then_it_is_that_position`, `public_api_seq_ref::given_only_public_items_then_markers_are_written_as_batch_positions` +14 |
| `EventMetadata::new` swaps owner and ID | `event.rs`: `id: owner, owner: id` | `event::builder_tests::given_the_required_parts_when_built_then_each_field_holds_its_part_and_there_is_no_erasure`, `public_api::given_metadata_built_from_its_parts_then_every_field_holds_its_part` +5 |
| SQL namespace condition before the owner condition (parameter order changes) | `filter_sql.rs`: the first two array elements swapped | `filter_sql::tests::given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos` +4 |
| Intersection takes the requested filter's owners | `intersection.rs`: `with_owners(requested.owners.clone())` | `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction` +21 |
| `FromStr` knows only the first reason | `idempotency.rs`: `const ALL: [Self; 1] = [Self::SchemaTypeDiffers];` | `idempotency::reason_tests::given_each_reason_then_its_text_is_gos_and_reads_back`, `public_api_idempotency::given_only_public_items_then_a_reason_is_read_from_its_text`, `gotoes-protocol` `error::tests::given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status` +6 |
| Absent `origin.agent` refused on decode | `event.rs`: `default` removed from the `agent` field's `#[serde(...)]` | `event::tests::given_an_empty_agent_or_none_when_decoded_then_there_is_no_agent` +20 |
| `Filter::matches` compares the aggregate type with the namespace | `filter.rs`: `matches_optional(self.aggregate_type.as_ref(), &metadata.namespace)` | `filter::tests::given_an_aggregate_type_when_matched_then_it_must_equal_the_events` +8 |
| Empty `Only` gives no SQL owner condition (by a filter on emptiness) | `filter_sql.rs`: `owners.and_then(\|o\| Some(..).filter(\|_\| !o.is_empty()))` | `filter_sql::tests::given_an_empty_list_of_owners_then_the_owner_condition_is_false_with_no_parameter` |
| `with_owners(Owners::Any)` keeps the earlier owners | `filter.rs`: `if owners != Owners::Any { self.owners = owners; }` | `filter::owners_tests::given_a_setter_called_twice_then_the_second_value_replaces_the_first` |
| `Owners::matches` accepts an owner the list names a prefix of | `filter.rs`: `owner.starts_with(listed.as_str())` | `filter::tests::given_a_value_that_is_a_prefix_of_the_events_then_it_does_not_match` +1 |

## Class (c) variants that passed (round 2)

None.

## Survivors of class (a) or (b)

None, in either round, so the verdict is `pass` and there are no entries
for `TIDY.md`.

---

# Round 1 report (at a0e5fe76a69dc1e45c2b22d133bf5a82f1f2d2bf, verdict pass), kept as written

# Test adversary, slice I6, round 1 of 2

Base a2189b5cd3c24ec212f88ced9d5c78c834421989. Go reference
`/home/user/gotoes` at d9c89c7. Each attempt was applied to a clean
checkout of the commit and run with
`cargo nextest run --workspace --all-targets --no-fail-fast`
(CARGO_BUILD_JOBS=4, PostgreSQL set-up included, 1055 tests). The
unmutated commit passes all 1055. Every file was restored after each run.

68 wrong implementations were tried. 65 were refused. The other 3 passed,
and none of them changes behaviour: each is equivalent to the code
under review (see "Equivalent attempts" below). No attempt of class (a),
(b) or (c) passed.

## Attempts that were refused

The tests named are some of the failing tests; "+N" is how many more
failed.

### `gotoes::Owners`, `Filter` and the setters (`crates/gotoes/src/filter.rs`)

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| An empty `Only` matches every owner | `listed`: guard `if !owners.is_empty() && !owners.iter().any(..WILDCARD)` | `filter::owners_tests::given_an_empty_list_then_no_owner_matches_and_the_empty_list_is_listed`, `public_api::given_only_public_items_then_owners_are_matched`, `filter_sql::tests::given_an_empty_list_of_owners_then_the_owner_condition_is_false_with_no_parameter` |
| Wildcard noticed only in first place | guard `owners.first().is_none_or(\|o\| o != WILDCARD)` | `filter::owners_tests::given_a_list_holding_the_wildcard_anywhere_then_every_owner_matches_and_none_is_listed` +9 |
| Wildcard noticed only when alone | guard `owners.as_slice() != [WILDCARD]` | same test +9 |
| Any owner containing `*` is the wildcard | guard `owner.contains('*')` | `filter::owners_tests::given_a_wildcard_that_is_part_of_an_owner_then_it_is_not_the_wildcard` +4 |
| `matches` ignores the wildcard | `match self { Any => true, Only(l) => l.iter().any(..) }` | `filter::owners_tests::given_a_list_holding_the_wildcard_anywhere_...` +7 |
| Owner compared without case | `listed.eq_ignore_ascii_case(owner)` | `filter::tests::given_a_value_that_differs_only_in_case_then_it_does_not_match` |
| `Filter::matches` ignores the namespace | line `&& matches_optional(self.namespace..)` removed | `filter::owners_tests::given_an_empty_namespace_written_in_the_field_then_only_the_empty_namespace_matches` +14 |
| `Some("")` namespace matches every namespace | `self.namespace.as_ref().filter(\|n\| !n.is_empty())` | `filter::owners_tests::given_an_empty_namespace_written_in_the_field_then_only_the_empty_namespace_matches` |
| `with_namespace("")` gives `Some("")` | `self.namespace = Some(namespace.into());` | `filter::owners_tests::given_an_empty_namespace_to_the_setter_then_every_namespace_matches` +8 |
| `with_aggregate_type("")` gives `None` | `.filter(\|a\| !a.is_empty())` added | `read_filters::value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent` +1 |
| `with_schema_types` sorts | `self.schema_types.sort();` added | `filter::owners_tests::given_each_setter_then_it_sets_its_field_and_leaves_the_others` +3 |
| `with_aggregate_ids` sorts and removes repeats | `sort(); dedup();` added | `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused` +4 |
| `with_owners(Only([]))` stores `Any` | `match owners { Only(o) if o.is_empty() => Any, other => other }` | `filter::owners_tests::given_an_empty_list_then_no_owner_matches_and_the_empty_list_is_listed` +2 |
| `Filter::matches` passes an empty `Only` | `(self.owners == Owners::Only(Vec::new()) \|\| self.owners.matches(..))` | `filter::owners_tests::given_an_empty_list_then_no_owner_matches_and_the_empty_list_is_listed` |

### `Origin`, `EventMetadata` (`crates/gotoes/src/event.rs`)

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| Decoded `"agent":""` kept as `Some("")` | `agent()`: `String::deserialize(d).map(Some)` | `event::tests::given_an_empty_agent_or_none_when_decoded_then_there_is_no_agent` |
| `"agent":null` accepted | `Option::<String>::deserialize(d).map(\|a\| a.filter(..))` | `event::tests::given_null_for_each_metadata_field_when_decoded_then_it_is_refused` +2 |
| `Some("")` written as `"agent":""` | `no_agent`: `agent.is_none()` | `event::tests::given_no_agent_or_an_empty_one_when_encoded_then_the_agent_field_is_absent` |
| `with_agent("")` gives `Some("")` | `self.agent = Some(agent.into());` | `event::tests::given_an_origin_built_with_an_agent_then_an_empty_agent_is_none` |
| `Origin::new` gives `Some("")` | `agent: Some(String::new())` | `public_api::given_metadata_built_without_an_erasure_then_it_has_none` +1 |
| `EventMetadata::new` swaps namespace and aggregate type | `aggregate_type: namespace, namespace: aggregate_type` | `event::builder_tests::given_the_required_parts_when_built_then_each_field_holds_its_part_and_there_is_no_erasure` +6 |
| `EventMetadata::new` puts the aggregate ID in `id` | `id: aggregate_id.clone()` | same test, `public_api::given_metadata_built_from_its_parts_then_every_field_holds_its_part` |
| `with_erasure` does nothing | `let _ = erasure;` | `event::builder_tests::given_an_erasure_when_set_then_it_is_held_and_nothing_else_changes` +1 |
| `with_erasure` drops `ErasureConfig { expires_at: None }` | `Some(erasure).filter(\|e\| e.expires_at.is_some())` | same test |

### `SeqRefMarkers::draw`, `DrawMarkerError`, `RandomSourceError` (`crates/gotoes/src/seq_ref/`)

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| Upper bound exclusive | `(MIN..MAX).contains` | `seq_ref::markers_tests::given_a_source_at_each_end_of_the_range_when_taken_then_both_are_handed_out` +3 |
| Lower bound exclusive | `(MIN + 1..=MAX).contains` | same test +9 |
| No range check (negative only) | `if marker < 0` | `seq_ref::markers_tests::given_a_source_outside_the_range_when_taken_then_refuses` +4 |
| Lower bound checked only | `if marker < MIN_SEQ_REF_MARKER` | same test +1 |
| Seven draws | `for _ in 1..MAX_SEQ_REF_MARKER_DRAWS` | `seq_ref::markers_tests::given_a_source_that_repeats_seven_times_when_a_second_is_taken_then_the_eighth_draw_is_used` +3 |
| Nine draws | `for _ in 0..=MAX_SEQ_REF_MARKER_DRAWS` | `seq_ref::markers_tests::given_a_source_stuck_on_one_value_when_a_second_is_taken_then_refuses_after_the_bounded_draws` +3 |
| Draws effectively unbounded | `0..MAX_SEQ_REF_MARKER_DRAWS * 1000` | same test +3 |
| Only the last marker remembered | `used.clear(); used.insert(marker)` | `seq_ref::markers_tests::given_the_first_marker_again_after_three_hundred_others_when_taken_then_it_is_drawn_again` +2 |
| `RandomSource` text without the cause | `"draw a sequence reference marker"` | `seq_ref::error_tests::given_each_failure_of_a_marker_source_then_its_text_is_gos` +1 |
| Out-of-range text with `)` | `"... outside [{min}, {max})"` | same test +2 |
| `source()` always `None` | `_ => None` | `error::tests::given_a_wrapped_draw_failure_then_its_text_and_source_are_the_draw_failures` +1 |
| `RandomSourceError` writes `Debug` | `write!(f, "{:?}", self.0)` | `seq_ref::error_tests::given_each_failure_of_a_marker_source_then_its_text_is_gos` +1 |
| `RandomSourceError::source` is the `getrandom` error | `fn source(..) { Some(&self.0) }` | same test |
| `DrawMarkerError` kind `InvalidSeqRef` | `StoreErrorKind::InvalidSeqRef` | `error::tests::given_a_failure_of_the_marker_source_then_its_kind_is_other` +4 |

### `seq_refs_as_written` (`crates/gotoes/src/seq_ref/patch.rs`)

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| Own position given a value | `(0..=position)` | `seq_ref::patch_tests::given_a_marker_naming_the_event_itself_or_later_when_written_then_it_has_no_sequence`, `database_tests::append_tests::failure_tests::given_a_marker_that_cannot_be_written_as_a_position_when_appended_then_it_is_refused_before_anything_runs` +2 |
| Positions counted from 1 | `(1..=position)` | `seq_ref::patch_tests::given_each_earlier_position_of_batches_up_to_twelve_when_written_then_it_is_that_position` +4 |

### Idempotency reason (`crates/gotoes/src/idempotency.rs`) and `gotoes::Error`

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| Payload compared before schema type | the two `if` blocks swapped | `idempotency::tests::given_a_schema_type_and_a_payload_that_both_differ_then_the_schema_type_is_the_reason` +1 |
| `Display` ignores width, fill, precision | `formatter.write_str(self.as_str())` | `idempotency::reason_tests::given_a_width_then_the_reason_is_padded_as_a_string_is` +1 |
| `FromStr` trims | `text.trim()` | `idempotency::reason_tests::given_text_that_is_not_a_reason_then_it_is_refused_naming_the_text` +1 |
| `FromStr` ignores case | `eq_ignore_ascii_case(text)` | same test +2 |
| `FromStr` accepts a prefix | `reason.as_str().starts_with(text)` | same test +1 |
| Refusal text unquoted | `"... reason {}"` | same test +3 |
| `ParseConflictReasonError` kind `IdempotencyConflict` | kind changed | `error::tests::given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own` +3 |
| `Error::DrawMarker` kind fixed to `InvalidSeqRef` | `(error, StoreErrorKind::InvalidSeqRef)` | `error::tests::given_a_failure_of_the_marker_source_then_its_kind_is_other` +3 |
| `Error::ParseConflictReason` kind fixed to `IdempotencyConflict` | `(error, StoreErrorKind::IdempotencyConflict)` | `error::tests::given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own` +2 |

### `gotoes-authorise`

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| Grant accepts `Only([])` | `Owners::Only(owners) => owners, Owners::Any => Err(..)` | `read_filters::owners_tests::given_a_grant_with_any_owner_or_an_empty_list_then_it_is_refused_as_having_no_owner` |
| Grant `Any` refused as non-concrete | `Owners::Any => GrantFilterNonConcreteOwner` | same test, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` +4 |
| Grant owner checks before the cardinality check | `validate_selector_cardinality` moved after the owner checks | `read_filters::attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first` +1 |
| Client `Only([])` accepted | `if filter.owners.listed().is_some_and(\|l\| !l.is_empty())` | `read_filters::owners_tests::given_a_client_filter_with_any_list_of_owners_then_it_is_refused_as_naming_owners` +3 |
| Client wildcard list accepted | `if filter.owners.listed().is_some()` | same test +3 |
| `owner_count` of `Only` is 0 | `Owners::Only(_) => 0` | `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused` +6 |
| Empty owner counted as concrete | `owner != Owners::WILDCARD` | `read_filters::owners_tests::given_a_grant_listing_an_empty_or_wildcard_owner_then_it_is_refused_as_non_concrete` +4 |
| Namespace: requested wins | `requested.namespace.clone().or_else(\|\| granted.namespace.clone())` | `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction` +11 |
| Namespace: granted wins | `granted.namespace.clone().or_else(..)` | same tests +11 |
| Namespace `Some("")` read as absent | `.filter(\|n\| !n.is_empty())` on both sides | `read_filters::owners_tests::given_an_empty_namespace_value_then_it_intersects_as_a_value` |

### `gotoes-postgres` and `gotoes-protocol`

| Attempt | Diff (in short) | Refused by |
|---|---|---|
| Empty `Only` gives no owner condition | `owners.and_then(\|o\| is_one_of("owner", o, args))` | `filter_sql::tests::given_an_empty_list_of_owners_then_the_owner_condition_is_false_with_no_parameter` |
| Empty `Only` gives `TRUE` | `"TRUE".to_owned()` | same test |
| Namespace `Some("")` dropped | `filter.namespace.as_deref().filter(\|n\| !n.is_empty())` | `filter_sql::tests::given_an_empty_namespace_value_then_it_is_a_namespace_condition_with_an_empty_parameter` |
| Wildcard list sent as `owner IN (...)` | `Only(o) => Some(o.as_slice())` | `filter_sql::tests::given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter` +3 |
| No agent sent as NULL | `event.origin.agent.clone(),` | `append::tests::parameter_tests::given_a_batch_then_each_value_is_the_one_its_parameter_describes` and 39 database tests |
| Protocol reads a reason ignoring case and blanks | `find(\|r\| r.as_str().eq_ignore_ascii_case(name.trim()))` | `wire_name::tests::given_any_other_text_then_it_is_kept_as_other` +1 |
| Protocol knows only `payload differs` | `(name == "payload differs").then_some(Self::PayloadDiffers)` | `wire_name::tests::given_each_reason_go_defines_then_it_is_read_as_known` +2 |

## Equivalent attempts (passed, no change in behaviour)

These passed because they compute the same result as the code under
review for every input. They are not wrong implementations and are not
classed.

1. Range check after the repeat check in `SeqRefMarkers::draw`
   (`crates/gotoes/src/seq_ref/markers.rs`):

   ```diff
   -            if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
   -                return Err(DrawMarkerError::MarkerOutOfRange(marker).into());
   -            }
   -            if self.used.insert(marker) {
   -                return Ok(marker);
   -            }
   +            if self.used.contains(&marker) { continue; }
   +            if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
   +                return Err(DrawMarkerError::MarkerOutOfRange(marker).into());
   +            }
   +            self.used.insert(marker);
   +            return Ok(marker);
   ```

   `used` only ever holds markers inside the range, so a value outside it
   is never found there and is refused on the same draw either way.

2. The count in the `MarkerSourceRepeats` text written as the literal `8`
   in place of `{draws}` (`draw_error.rs`). `MAX_SEQ_REF_MARKER_DRAWS` is
   8, so the text is the same.

3. `owner_count(Owners::Any)` returning 1 in place of 0
   (`gotoes-authorise/src/read_filters.rs`). The count is only compared
   against `MAX_SELECTOR_VALUES` (100), and 1 is not over it, so no
   result changes.

## Class (c) variants that passed

None.
