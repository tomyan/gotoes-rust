Commit: d7c532f5d0f996d488a4e46b17903b71a8bf1060
Verdict: pass

The results at 5a5e240 below still hold at d7c532f. `git diff 5a5e240 d7c532f -- . ':!reviews'` changes only two things: the doc comment on `ReadFilterError` in `crates/gotoes-authorise/src/read_filters/refusal.rs` (prose that is not a doc test) and one row of `MAPPING.md`. No code and no test changed. I ran the suite once at d7c532f: 70 tests and 8 doc tests (6 examples and 2 `compile_fail`) all passed, the same as at 5a5e240. I wrote no new variants and did not re-apply the attempts.

# Test adversary, slice I4: confirm-only re-run after the merge

This is a confirm-only re-run at the lead's request. I wrote no new
variants. Since f3a049a, main (f3bf678, slice I1) has been merged in, and
`gotoes::StoreError` has been implemented for `ReadFilterError` (kind
`Other`) and for `Error` (the kind of its variant). The round 2 report
below covers what I looked at.

I re-ran the round 2 attempts in a fresh worktree at 5a5e240 with
`timeout 120 cargo nextest run -p gotoes-authorise --all-targets` and
`timeout 120 cargo test -p gotoes-authorise --doc`. These were the 19
behavioural attempts (1 to 19) and the two `ReadGrant` surface attempts (21
and 22). On the unchanged head, 70 tests and 8 doc tests pass; the two new
tests are the `StoreError` kind tests. Every attempt applied unchanged, and
every attempt is still refused:

- Attempts 1 to 19 each fail the same tests as in round 2. The number that
  fails is the same for each, and attempts 6, 7, 8 and 12 also fail the same
  doc test as before. The line numbers of the doc tests have moved because
  of the new doc text.
- Attempt 21, `#[derive(Default)]` on `ReadGrant`, fails the doc test
  `read_filters::ReadGrant (line 58) - compile fail`.
- Attempt 22, `pub` on `ReadGrant`'s field, fails
  `read_filters::ReadGrant (line 62) - compile fail`.

No class (a), (b) or (c) survivor. Attempt 23 (`ClientFilters`' field made
public) was not part of this re-run. As round 2 records, it is a change to
the public surface that `scripts/structure-check` refuses, and it is not
given a class.

---


# Round 2 report (at f3a049a), kept for reference

Round 1 reviewed 291bd5d and passed it. This round reviews f3a049a, which
adds three things:

- `ReadGrant` has two `compile_fail` doc examples. One refuses
  `ReadGrant::default()` and the other refuses `ReadGrant(Vec::new())`.
- `effective_scope` in `read_filters/tests.rs` checks every `narrow` result
  against the grant rules.
- The golden-table helper `narrowed` in `read_filters/table_tests.rs` does
  the same.

The library code is unchanged apart from the doc examples. I ran each attempt
in a fresh worktree with
`timeout 120 cargo nextest run -p gotoes-authorise --all-targets` and
`timeout 120 cargo test -p gotoes-authorise --doc`. On the commit as it is,
68 tests and 8 doc tests pass: 6 examples and 2 `compile_fail`.

No wrong implementation of class (a), (b) or (c) passed. Both public-surface
changes that passed in round 1 are now refused by a test.

## Round 1 attempts re-run

Round 1's report gives each diff in full (`reviews/I4/adversary.md` at
f3a049a). They are given here in short form, and all apply unchanged to
f3a049a.

| # | Wrong implementation | Caught by (one or more) |
|---|---|---|
| 1 | `ClientFilters::try_from` drops `Filter::default()` entries | `public_api::given_each_refusal_of_a_narrowing_then_its_variant_and_fields_can_be_matched`, `table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`, property test |
| 2 | `ReadGrant::try_from` calls `dedup()` on the filters | 13 tests, e.g. `intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request` |
| 3 | Client owners checked before the client branch count | `attack_tests::given_a_client_list_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `attack_tests::given_two_faulty_client_filters_then_the_earlier_one_is_reported` |
| 4 | Grant's missing-owner check made before its selector limits | `attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first`, grant table test |
| 5 | `(Selector::AggregateIds, ..)` removed from the selector limits | 8 tests, e.g. `attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused` |
| 6 | Schema types counted as a `HashSet` (distinct values) | `tests::given_a_grant_over_a_limit_then_it_is_refused`, `tests::given_a_narrowing_over_a_limit_then_it_is_refused`, `ReadFilterError` doc test |
| 7 | `Error` Display `"read filters refused: {r}"` | `error::tests::given_a_read_filter_refusal_then_it_is_the_source_and_its_text_is_not_repeated`, `public_api::given_a_refusal_then_the_crate_error_holds_it_as_its_source`, `Error` doc test |
| 8 | `Error::source()` returns `None` | the same two tests and the doc test |
| 9 | `Error` Display uses `out.pad` | `error::tests::given_a_width_and_a_precision_then_the_error_is_written_whole_and_unpadded` |
| 10 | `Selector` Display uses `out.pad` | `refusal::tests::given_a_width_and_a_precision_then_each_word_is_written_whole_and_unpadded` |
| 11 | `BranchLimit` for a client writes `"client"` instead of `"client read"` | `tests::given_more_branches_than_the_limit_then_the_refusal_reports_the_limit`, two `refusal::tests`, table tests |
| 12 | `narrow` intersects even with no client filter (early return removed) | `public_api::given_only_public_items_then_a_grant_and_a_client_list_are_made_and_narrowed`, `tests::given_a_single_branch_grant_and_no_client_filter_then_the_grant_is_the_scope`, `narrow` doc test |
| 13 | A list copied from one side is deduplicated when the other side is empty | `table_tests::given_every_case_of_the_table_with_a_valid_grant_when_narrowed_then_the_result_is_gos` |
| 14 | Owners of a conjunction deduplicated | property test, table narrowing test |
| 15 | Wildcard owner matched without regard to case or surrounding blanks | `attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`, table tests |
| 16 | Client filter with only empty owners accepted | `attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, table tests |
| 17 | Aggregate type dropped when only the grant sets it | `value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent` and three others |
| 18 | List intersection in the client's order | `value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each` and two others |
| 19 | Namespaces compared without regard to case | `value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`, property and table tests |

The equivalent changes from round 1 are still equivalent and are not counted:
- the intersection limit checked after the loop;
- the client limit taken from `ReadGrant`'s constant;
- the client's owners selector check skipped.

## The two public-surface changes from round 1

### 21. `ReadGrant` derives `Default`
```diff
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
 pub struct ReadGrant(Vec<Filter>);
```
Caught: the doc test `read_filters::ReadGrant (line 58) - compile fail`.

### 22. `ReadGrant`'s field made public
```diff
-pub struct ReadGrant(Vec<Filter>);
+pub struct ReadGrant(pub Vec<Filter>);
```
Caught: the doc test `read_filters::ReadGrant (line 62) - compile fail`.
Before this change, both 21 and 22 failed the doc test, so neither
`compile_fail` example passes for some other reason.

## What the change opens up

The change adds nothing to library code other than the doc examples. The new
grant-rule checks in `effective_scope` and `narrowed` only add assertions. A
`narrow` that now produced a result breaking a grant rule would also produce
a result unequal to the expected one, which those tests already compare.
Attempt 14 and an attempt keeping the client's (empty) owners both fail.

### 23. `ClientFilters`' field made public (not given a class; listed for the founder)
```diff
-pub struct ClientFilters(Vec<Filter>);
+pub struct ClientFilters(pub Vec<Filter>);
```
No test caught it. It would let an application build a client list that was
never checked and pass it to `narrow`. `scripts/structure-check` refuses it
because `public-surface.txt` no longer matches; I confirmed this. As in round
1, it is a change to the approved public surface rather than a wrong
implementation of a behaviour. The structure check and the cold reviewer
reading against `MAPPING.md` cover it. A `compile_fail` doc example,
`gotoes_authorise::ClientFilters(Vec::new())`, on `ClientFilters` would
refuse it in the tests, as the new examples do for `ReadGrant`.

## Class (c) variants that passed

None.
