Commit: 6596e54aa3764df15ec1239d73a9d1e384d948a1
Verdict: capped

# Slice A8: test adversary, confirming pass on the merge commit

Reviewed commit: 6596e54aa3764df15ec1239d73a9d1e384d948a1. b2bef91
renames `EventStore::get_event_by_seq` to `event_by_seq`. 6596e54 then
merges origin/main 9dfc22e (tidy-T6 in `gotoes-protocol` and
`gotoes-authorise`, and a factory commit). I read
`git diff 7f39cd6 6596e54 -- crates/gotoes` line by line:
- `src/store.rs`, `src/store/tests.rs`, `tests/public_api_store.rs` and
  `public-surface.txt` change only by the rename;
- in the erasure test, one call that rustfmt had split over four lines
  now fits on one;
- no assertion, test or behaviour changes, and none of the code the
  variants below edit (`batch.rs`, `prepare.rs`, `backoff/`) is touched.

`scripts/check` gains a stage (clippy on `gotoes-postgres` without
default features) and relaxes nothing. The findings below stand
unchanged for 6596e54. I did not rerun them in a worktree.

Previous confirm: 7f39cd634d8989fba3724a1a8c860e554a430c97. It merges
origin/main ea462d8 (the sixth factoring review, and slice M1, the new
`gotoes-memorystore` crate) into slice-A8.
`git diff 0cf83dd 7f39cd6 -- crates/gotoes` is empty. Of the shared
build files (`Cargo.toml`, `Cargo.lock`, `clippy.toml`, `scripts/`),
only `Cargo.lock` changed, and only by the new `gotoes-memorystore`
package entry. No version or entry that `gotoes` resolves changes. No A8
code or test changed, so the findings below stand unchanged for
7f39cd6. I did not rerun them in a worktree.

Previous confirm: 0cf83ddab552b5b0293bbb1dc4def1996ab98697. It merges
origin/main 7c6238d (slice C2, `gotoes-authorise` only) into slice-A8.
`git diff fba54fa 0cf83dd -- crates/gotoes` is empty. Outside the
review files, the only other change to a shared file is one line in
`Cargo.lock`, which adds `time` to another workspace crate's
dependencies. No version that `gotoes` resolves changes. No A8 code or
test changed, so the findings below for fba54fa stand unchanged for
0cf83dd. I did not rerun them in a worktree.

## Findings carried over from fba54fa

This pass stays within the two-round cap. It reviews the merge commit
fba54fa1a7ea205d27a68cd4c154be4d048eba34 (origin/main 2b013f6, with slices
E2b and I7, merged into slice-A8). Round 2 was capped on
6d59a5426236f6efcbcce7f0141cafffe6124869; that report was committed at
789a3a1, with d5 entered in TIDY.md. A8's change in the merge
(`git diff 6d59a54 fba54fa -- crates/gotoes`):
- `EventBatch::prepare` and `PreparedEvent::prepare` take E2b's
  `&mut BatchContext` in place of `default_owner`, `now` and `markers`;
- `prepare_at` reads the owner, time and markers from the context, and
  keeps A8's `EncodePayload` encoding;
- the batch tests build a `BatchContext` in place of `SeqRefMarkers`;
- the back-off code and tests did not change.

Each attempt was applied to a scratch worktree at the merge commit and
run with `timeout 580 cargo nextest run -p gotoes --no-fail-fast` (426
tests; all pass at the commit). Paths are under `crates/gotoes/`.

## Summary

The merge weakened nothing the earlier variants depended on. Every
variant caught in rounds 1 and 2 that touches the merged code is still
caught. Two new variants check how `prepare_at` was resolved (the
batch's time and the batch's default owner), and both are caught. The
round-2 class (b) survivor d5 still passes, so the verdict stays
`capped`.

## Earlier variants, rerun on the merge commit

| # | Wrong implementation | Caught by |
|---|---|---|
| P1 | `push` rebuilds the params with `EventParams::new` and copies only owner, namespace and id | `batch::tests::given_events_with_every_optional_value_when_prepared_in_a_batch_then_each_value_is_kept` |
| P2 | `push` sets `erasure: None` | the same test |
| P3 | `push` sets `origin: Default::default()` | the same test |
| P4 | `push` sets `owner: None` | the same test |
| i1 | the iterator does not end after a refusal (`refused` never set) | `batch::tests::given_a_refusal_when_the_iterator_is_advanced_past_it_then_it_has_ended` |
| i2 | every event prepared on the first advance (eager loop into a `Vec`, stopping at the first refusal, through `&mut *batch`) | `batch::tests::given_a_batch_when_prepared_then_each_event_is_prepared_only_when_the_iterator_reaches_it` |
| i3 | the refusal is not yielded (`prepared.is_ok().then_some(prepared)`) | `batch::tests::given_a_refusal_when_the_iterator_...`, `given_a_reference_to_its_own_position_...`, `given_a_batch_from_one_event_an_iterator_or_an_extension_...`, `given_a_refusal_at_one_position_...` |
| d5 | `wait *= 2` in place of `wait.saturating_mul(2)` in `BackoffOptions::backoff` | none: passes (see below) |

The diffs are the ones in the round-1 and round-2 reports. For i1, i2
and i3, the round-2 diffs were reapplied by hand, because
`prepare_at(position, params, batch)` changed the context lines. The
round-1 variants that ran through the eager `collect` (m7, m8) and the
back-off variants (b1 to b4, d1, d2) run through code the merge did not
change, apart from the signature, so I did not run them again.

## Resolution of `prepare_at`

### r1. The ULID time is read from the wall clock, not from the batch

```diff
--- a/crates/gotoes/src/prepare.rs
+++ b/crates/gotoes/src/prepare.rs
-    let key = event_key(&params, batch.default_owner(), batch.now())?;
+    let key = event_key(&params, batch.default_owner(), OffsetDateTime::now_utc())?;
```

Caught by `prepare::tests::given_no_id_when_prepared_then_a_ulid_is_made_from_the_time_given`,
`given_a_time_outside_a_ulids_range_when_prepared_without_an_id_then_it_is_refused`,
`given_times_at_the_ends_of_a_ulids_range_when_prepared_then_each_is_its_time_part`
and `public_api_payload::given_refused_parameters_when_prepared_then_each_refusal_is_a_store_error_with_its_position`.

### r2. The batch's default owner is not applied

```diff
-    let key = event_key(&params, batch.default_owner(), batch.now())?;
+    let key = event_key(&params, "", batch.now())?;
```

Caught by six tests, among them
`batch::tests::given_events_of_two_payload_types_when_prepared_then_each_is_prepared_at_its_position_in_order`
(which asserts `prepared[0].key.owner == "shipper-1"`),
`prepare::context_tests::given_one_context_for_a_batch_when_two_events_are_prepared_then_a_marker_is_not_handed_out_twice`
and `prepare::tests::given_parameters_with_only_the_required_values_when_prepared_then_the_defaults_are_applied`.

The markers cannot be resolved wrongly in the same way: `BatchContext`
owns its `SeqRefMarkers`, and the marker source is not `Clone`, so
`EventBatch::prepare` cannot make a fresh context for each event. A
marker handed out twice in one batch is caught by
`prepare::context_tests::given_one_context_for_a_batch_when_two_events_are_prepared_then_a_marker_is_not_handed_out_twice`
and by the `batch_draws == 1` assertion in
`batch::tests::given_events_of_two_payload_types_...`.

## Attempts that passed

### d5. The doubling overflows and panics in place of saturating (class b)

```diff
--- a/crates/gotoes/src/backoff/options.rs
+++ b/crates/gotoes/src/backoff/options.rs
             if wait >= self.max_backoff {
                 break;
             }
-            wait = wait.saturating_mul(2);
+            wait *= 2;
```

Caught by: none (426 passed). The finding has not changed since round 2.
`Duration`'s `*=` panics on overflow. The early stop keeps `wait` below
`max_backoff` before each doubling, so the panic needs `max_backoff`
above `Duration::MAX / 2` and a wait above `Duration::MAX / 2` (for
example `initial_backoff` of `Duration::MAX / 2 + 1 ns` with
`max_backoff` of `Duration::MAX`, at the second consecutive error).
Under the system clock the panic comes only after a wait longer than
2^62 s, so no application reaches it. It is a plain mistake, made
without intent, on inputs outside any realistic use: class (b).

Test needed: in `src/backoff/tests.rs`, options with `max_backoff` of
`Duration::MAX` and `initial_backoff` of `Duration::MAX / 2` plus one
nanosecond, asserting `backoff(2) == Duration::MAX`.

## Class (c) variants that passed

None.

## Entries for TIDY.md

- `reviews/A8/adversary.md`, variant d5, class (b): `BackoffOptions::backoff`
  doubling with `wait *= 2` in place of `wait.saturating_mul(2)` passes;
  it panics when `max_backoff` is above `Duration::MAX / 2` and the wait
  passes `Duration::MAX / 2`. Test that would refuse it: in
  `crates/gotoes/src/backoff/tests.rs`, options with `max_backoff` of
  `Duration::MAX` and `initial_backoff` of `Duration::MAX / 2 + 1 ns`,
  asserting `backoff(2) == Duration::MAX`. (Already entered in TIDY.md
  at 789a3a1.)
