Commit: 72e1969e4233f67e985570841e1b3734cdfa3b19
Verdict: capped

# Test adversary, slice TK1, round 2, re-checked at 7de5239, confirmed at a2bc2b6, 4aa7abc, 14c086e, d1b7248, 8930a3e and 72e1969

## Confirmed at 72e1969 (not a third round)

A confirm-only pass over `git diff fc3293a 72e1969`: the merge of origin/main bdbbf5f (slice E3). `git diff fc3293a 72e1969 -- crates/gotoes-testkit crates/gotoes-memorystore crates/gotoes` is empty. The merge changes `gotoes-postgres` (code, tests and its `Cargo.toml`, which adds `futures-core`, `getrandom` and `ulid`), `Cargo.lock` for `gotoes-postgres` only, `.github/workflows/ci.yml`, `FACTORY.md`, `MAPPING.md`, `TIDY.md` and review files. `gotoes-postgres` does not depend on the kit, and no dependency of the kit or the memory store changes.

**No survivor becomes worse.** No survivor touches a changed file, and the kit's code, its tests and the tests that refuse its variants are byte-for-byte the same, so each survivor has the same reach and class as at 8930a3e. No variant was run again: the diff does not touch the kit or the memory store.

The verdict stays `capped`: 25 variants of class (a) or (b) pass (14 of class (a), 11 of class (b)).

## Confirmed at 8930a3e (not a third round)

A confirm-only pass over `git diff d1b7248 8930a3e`: the merge of origin/main ee439ff (slice B4, which changes `gotoes-server`, `MAPPING.md` and `TIDY.md` only), the `test:` commit 56bf66c, and RT8 added to `TIDY.md` item 14. No file of the kit's library code changes. The one change in the kit's tests is `Unmade::store` in `tests/memory_store.rs`, which now panics with `unreachable!("a store was made before the runtime was checked")` in place of an assert on a constant that always failed. The message still lacks `the suites need a runtime of more than one thread`, so `should_panic(expected = ...)` still refuses a run in which a store is made first.

Own worktree and target directory under the scratch directory, removed afterwards. Every run was `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast -p gotoes-testkit -p gotoes-memorystore`; the unchanged commit passes all 330 tests. RT1 to RT6 and RT8 were written again on 8930a3e as described in the d1b7248 table below:

| Variant | Result at 8930a3e |
|---|---|
| RT1 | caught: `given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store` (panic message: `contract case failed: Given authorised events when queried without a selector ...: internal error: entered unreachable code: a store was made before the runtime was checked`; expected substring not found) |
| RT2 | caught: `..._makes_no_store`, `..._fails_at_once` |
| RT3 | caught: `..._makes_no_store` |
| RT4 | caught: `..._makes_no_store` |
| RT5 | caught: `..._makes_no_store` |
| RT6 | caught: `..._makes_no_store` |
| RT8 | **passes** (330 passed), class (b), as at d1b7248 |

**No survivor becomes worse.** No survivor edits `tests/memory_store.rs` or any file the merge or 56bf66c changes, and the kit's library code and `fault_tests.rs` are unchanged, so each survivor has the same reach and class as at d1b7248. RT8 is now listed in `TIDY.md` item 14; its entry below is unchanged.

The verdict stays `capped`: 25 variants of class (a) or (b) pass (14 of class (a), 11 of class (b)), as at d1b7248.

## Confirmed at d1b7248 (not a third round)

A confirm-only pass over `git diff 14c086e d1b7248`. In the kit's library code only `contract/start_position.rs` changes: `assert_start_position` asserts that the runtime is the multi-thread flavour before its first case, where at 14c086e `live_from_now_racing_appends` asserted it inside its `named` block (that block is only re-indented). `tests/memory_store.rs` adds `given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store`: on a `current_thread` runtime it runs the suite with a factory (`Unmade`) whose `store` panics with another message, and wants the runtime message.

Own worktree and target directory under the scratch directory, removed afterwards. Every run was `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast -p gotoes-testkit -p gotoes-memorystore`; the unchanged commit passes all 330 tests. Only the changed lines were weakened.

| Variant | Edit (against d1b7248) | Result |
|---|---|---|
| RT1 | the check moved back into the race case, inside `named`, before its store (the 14c086e form) | caught: `given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store` |
| RT2 | the check deleted | caught: `..._makes_no_store`, `given_a_runtime_of_one_thread_then_the_start_position_suite_fails_at_once` ("test did not panic") |
| RT3 | the check after `historical_cases` | caught: `..._makes_no_store` |
| RT4 | the check after `live_cases`, before the time cases | caught: `..._makes_no_store` |
| RT5 | the check at the end, after the time cases | caught: `..._makes_no_store` |
| RT6 | the check at the top of `live_cases`, before `live_from_now` | caught: `..._makes_no_store` |
| RT7 | `flavor != RuntimeFlavor::CurrentThread` in place of `== MultiThread` | passes; equivalent: `RuntimeFlavor` in the locked Tokio (1.54.1) has the two variants only |
| RT8 | `debug_assert!` in place of `assert!` | **passes**, class (b) |

**RT1 to RT6 are refused.** Each lets a store be made on a one-thread runtime before the check, and `Unmade` panics with its own message at the first store, which `should_panic(expected = ...)` refuses. RT1 shows the new test is needed: `..._fails_at_once` alone does not refuse the 14c086e placement. RT2 also shows what the check guards: without it the whole suite passes on a one-thread runtime, the race case included, without a writer running beside its reader.

**RT8, class (b).** The check is a precondition, and `debug_assert!` is a form an author can choose for one without intent. In a build without debug assertions (`cargo test --release`, or a profile that sets `debug-assertions = false`) the check is gone, and, as RT2 shows, the suite then passes on a one-thread runtime without racing a writer against the open; `#[tokio::test]` gives a one-thread runtime by default, so the application that writes the plain attribute is the one the check is for. It is (b) and not (a) because it changes the result only for test runs built without debug assertions, which are unusual. No test in the debug profile can refuse it. Test needed: the two one-thread tests run in a profile without debug assertions as well (for example `scripts/check deep` running `cargo nextest run --cargo-profile release -p gotoes-testkit -E 'test(/one_thread/)'`).

**No existing survivor becomes worse.** Two survivors touch the race case. R3 (two iterations, not twenty) no longer applies as written, because its diff context holds the old check; written again on the new code (`0..20` to `0..2` in `live_from_now_racing_appends`) it still passes (330 passed), with the same reach and class (b). R1 (`start_race.rs`, unchanged) applies as written and still passes (330 passed), class (a) as before. No other survivor edits `start_position.rs` or `tests/memory_store.rs`, and `fault_tests.rs` is unchanged, so every fault that refused a variant still breaks the store in the same way. The `refused!` tests that call `live_from_now_racing_appends` directly no longer pass through the runtime check; the function is `pub(super)`, so no application reaches it without `assert_start_position`.

The verdict stays `capped`: 25 variants of class (a) or (b) pass (14 of class (a), 11 of class (b)), the 24 of 14c086e and RT8. RT8 is added to "Entries for TIDY.md".

## Confirmed at 14c086e (not a third round)

A confirm-only pass over `git diff 4aa7abc 14c086e`. In the kit's library code only `seq_ref::repeated` (`contract/seq_ref.rs`) changes: it matches `(refusal.detail(), repeat.reason)`, takes `EventAlreadyExists` only when the case wants no reason and `IdempotencyConflict` only when it wants one, and compares `(seq, reason)` with `(None, repeat.reason)`. On the test side, `FaultyError` gains three faults that replace the memory store's detail (`DetailOfAnotherType`: a duplicate's detail becomes a conflict, a conflict's a duplicate, a not-found's a duplicate at the sequence not found; `DetailNamesASequence`: a duplicate's or conflict's detail at no sequence names sequence 1; `DetailOtherReason`: a conflict's detail gives the other reason), with four `refused!` tests (`time_erasure_refuses_a_detail_of_another_type`, `repeats_refuse_a_detail_of_another_type`, `repeats_refuse_a_detail_naming_a_sequence`, `repeats_refuse_a_detail_with_another_reason`).

Own worktree and target directory under the scratch directory, removed afterwards. Every run was `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast -p gotoes-testkit -p gotoes-memorystore`; the unchanged commit passes all 329 tests.

| Variant | Edit (against 14c086e) | Result |
|---|---|---|
| DR2 | both arms give `None` for the sequence (sequence dropped) | caught: `repeats_refuse_a_detail_naming_a_sequence` |
| DR7 | the match and comparison replaced by `assert!(refusal.detail().is_some())` (any detail) | caught: `repeats_refuse_a_detail_naming_a_sequence`, `repeats_refuse_a_detail_of_another_type`, `repeats_refuse_a_detail_with_another_reason` |
| DR5 | `_ => None` becomes `(Some(_), _) => Some((None, repeat.reason)), (None, _) => None` | caught: `repeats_refuse_a_detail_of_another_type` |
| TE3 | `assert_time_erasure`: `_ => None` becomes `Some(_) => Some(seq), None => None` (unchanged code, as at 4aa7abc) | caught: `time_erasure_refuses_a_detail_of_another_type` |
| DR6 | `_ => Some((None, repeat.reason))` (no detail accepted too) | caught: `repeats_refuse_no_detail`, `repeats_refuse_a_detail_of_another_type` |
| DQ1 | conflict arm gives `repeat.reason` for `error.reason` (reason dropped) | caught: `repeats_refuse_a_detail_with_another_reason` |
| DQ3 | the 4aa7abc form: either type, sequence only (reason and type tie dropped) | caught: `repeats_refuse_a_detail_of_another_type`, `repeats_refuse_a_detail_with_another_reason` |
| DQ5 | `assert!(carried.is_some())` in place of the comparison (type tie kept, nothing compared) | caught: `repeats_refuse_a_detail_naming_a_sequence`, `repeats_refuse_a_detail_with_another_reason` |
| DQ6 | compares the sequence only (`carried.map(\|(seq, _)\| seq)` with `Some(None)`) | caught: `repeats_refuse_a_detail_with_another_reason` |
| DQ7 | matches `refusal.detail()` alone; duplicate gives `(seq, None)`, conflict `(seq, Some(reason))` | passes; equivalent: a duplicate's `None` reason and a conflict's `Some` reason make the comparison with `(None, repeat.reason)` tie type to the case as the original does |
| DQ2 | matches `refusal.detail()` alone; duplicate gives `(seq, repeat.reason)` | **passes**, class (c) |
| DQ4 | as DQ2 with `(detail, _)` patterns | **passes**, class (c) (same as DQ2) |

**DR2, DR7, TE3 and DR5 are refused.** DR2 by `DetailNamesASequence`; DR7, the lazy "any detail", by all three new faults; DR5 and TE3, which accept any other variant with the wanted value, by `DetailOfAnotherType` (for TE3 through its not-found-as-duplicate branch, so the unchanged `assert_time_erasure` is now covered as well).

**The type tie.** Dropping the type tie alone (DQ7) is equivalent, because a duplicate's detail has no reason and the comparison is with the case's reason. Dropping it in a way that still passes needs the duplicate arm to give the reason the case wants (DQ2, DQ4): it accepts an `EventAlreadyExists` detail on a refusal of kind `IdempotencyConflict`. That fills in the very value under test, the same ground on which TE3 and DR5 were class (c) at 4aa7abc, so it is class (c). `repeats_refuse_a_detail_of_another_type` does not refuse it because its fault turns both ways at once and the duplicate-to-conflict half alone keeps the case failing. Listed under "Class (c) variants that passed".

**No existing survivor becomes worse.** SR10, the one survivor in `seq_ref::repeat_kinds`, applies as written and still passes (329 passed); the literal repeats it skips now skip the reason and type check as well, which SR10 already drops, so its reach and class (a) are unchanged. No other survivor touches `repeated` or the new fault code; `FaultyError` keeps `kind`, `existing_seq` and `conflict_reason` as before, so every fault that refused a variant still breaks the store in the same way.

The verdict stays `capped`: 24 variants of class (a) or (b) pass (14 of class (a), 10 of class (b)), the 24 of a2bc2b6. DR2 and DR7 are removed from "Entries for TIDY.md".

## Confirmed at 4aa7abc (not a third round)

A confirm-only pass over `git diff a2bc2b6 4aa7abc`, which answers the fidelity review. The kit's library code changes in two places: `assert_time_erasure` (`contract/appends.rs`) now requires `detail()` to be `StoreErrorDetail::EventNotFound` carrying the expired event's sequence, in place of the text check `names_seq` (removed); and `seq_ref::repeated` (`contract/seq_ref.rs`) requires `detail()` to be `EventAlreadyExists` or `IdempotencyConflict` with `seq == None`. On the test side, `FaultyError::detail` passes the memory store's detail through and drops it under `ErrorsAsOther` and the new fault `NoDetail`, and two `refused!` tests use `NoDetail` (`time_erasure_refuses_no_detail`, `repeats_refuse_no_detail`).

Worktree under the scratch directory at 4aa7abc, own target directory, removed afterwards. Every run was `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast -p gotoes-testkit -p gotoes-memorystore`; the unchanged commit passes all 325 tests. Only the changed lines were weakened.

| Variant | Edit | Result |
|---|---|---|
| TE1 | `assert_time_erasure`: detail check deleted | caught: `time_erasure_refuses_no_detail`, `time_erasure_refuses_another_sequence_named` |
| TE2 | `Some(EventNotFound(_)) => Some(seq)` (sequence not compared) | caught: `time_erasure_refuses_another_sequence_named` |
| TE3 | `_ => None` becomes `Some(_) => Some(seq), None => None` (any other variant accepted) | **passes**, class (c) |
| TE4 | `_ => Some(seq)` (no detail accepted) | caught: `time_erasure_refuses_no_detail` |
| TE5 | `assert!(error.detail().is_some())` | caught: `time_erasure_refuses_another_sequence_named` |
| DR1 | `repeated`: detail check deleted | caught: `repeats_refuse_no_detail` |
| DR2 | `Some(EventAlreadyExists(_)) => Some(None)`, same for `IdempotencyConflict` (sequence not compared) | **passes**, class (b) |
| DR3 | `EventAlreadyExists` arm dropped | caught: `memory_store::the_memory_store_keeps_the_seq_ref_encoding_contract`, memory store `contracts::given_the_seq_ref_encoding_contract_then_the_store_keeps_it` |
| DR4 | `IdempotencyConflict` arm dropped | caught: the same two |
| DR5 | `_ => None` becomes `Some(_) => Some(None), None => None` (any other variant accepted) | **passes**, class (c) |
| DR6 | `_ => Some(None)` (no detail accepted) | caught: `repeats_refuse_no_detail` |
| DR7 | `assert!(refusal.detail().is_some())` | **passes**, class (b) |

**DR2 and DR7, class (b).** No fault gives an in-batch repeat a detail whose `seq` is `Some` (`InventedExistingSeq` changes `existing_seq()` only and passes the detail through with `seq: None`), so the new sequence comparison in `repeated` is reached by no test. The store it would show is one whose detail names a sequence for an event repeated in its batch while its `existing_seq()` says `None`. The provided `existing_seq` reads the held error's or the detail's sequence, so the two disagree only in a store that overrides `existing_seq` on its own: an unusual store, hence (b) and not (a). DR7 is the natural lazy form of the check (it also accepts a detail of another variant). One test refuses both: a fault whose in-batch repeats carry a detail with `seq: Some(..)` while kind, `existing_seq()` (`None`) and `conflict_reason()` stay as the memory store gives them, refused by `seq_ref::repeat_kinds`.

**TE3 and DR5, class (c).** Each keeps the wanted arm and adds a catch-all arm that returns the very value the test wants (`Some(seq)`, `Some(None)`) for any other variant: it defeats the check by knowing its value, and an author does not write it by accident. The lazy forms of "accept any detail" (TE4, TE5, DR6) are caught, and DR7 is listed above. Listed under "Class (c) variants that passed" with the tests that would refuse them.

**No existing survivor becomes worse.** `names_seq` is gone, but no survivor edited it (A1, the only earlier variant in `assert_time_erasure`, edits the expiry and stays caught by `time_erasure_writes_its_expiry_away_from_utc`; it is not affected by the change). SR10, the one survivor in `seq_ref::repeat_kinds`, applies as written and still passes (325 passed); with it the two literal repeats skip the new detail check along with the others, which is what SR10 already drops, so its reach and class (a) are unchanged. No other survivor touches the changed lines, and `FaultyError` overrides `kind`, `existing_seq` and `conflict_reason` as before, so every fault that refused a variant still breaks the store in the same way.

The verdict stays `capped`: 26 variants of class (a) or (b) pass (14 of class (a), 12 of class (b)): the 24 of a2bc2b6, and DR2 and DR7. Both are added to "Entries for TIDY.md".

## Confirmed at a2bc2b6 (not a third round)

A confirm-only pass over two changes since 7de5239: the merge 06c0bc7 of main 9eca694 (slice B2, shared error types), and a2bc2b6, which makes `Fault::LiveFromNow` keep its query live (`options.with_start(Start::Now)`), as D6's entry asked. Worktree under the scratch directory at a2bc2b6, removed afterwards; every run was `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast`.

**D6 is now refused.** With D6 applied (the stream opened before "first" is stored in `delivered_while_started`), `-p gotoes-testkit` fails `contract::fault_tests::delivered_while_started_reads_what_was_stored_before_the_open` (157 passed, 1 failed). With the file checked out again, the unchanged commit passes `-p gotoes-testkit -p gotoes-memorystore` (323 tests). D6 moves to the caught attempts below; 24 survivors remain.

**The merge widens no survivor and lets no caught variant through.** `git diff 7de5239 a2bc2b6 -- crates/gotoes-testkit crates/gotoes-memorystore`:

- The kit's library code changes in one comment only (`append_on_its_own_task` in `appends.rs`). No case's lines changed, so each survivor's diff applies as written and no wider form of it becomes possible.
- The memory store's `Error` variants now hold `gotoes::EventAlreadyExists`, `IdempotencyConflict`, `EventNotFound`, `SequenceNotCommitted` and `NotSupported`, and its text, kind, source, `existing_seq`, `conflict_reason` and `batch_position` come from the held error. The kit's cases read only the kind, the text (`names_seq`, `already started`, `closed`, `reserved`), `existing_seq` and `conflict_reason`. The texts are Go's, as before (`gotoes` `go_types_tests.rs` and `read_types`, memory store `error/tests.rs`), and the kinds and sequences are as before, so the memory store answers every case as it did at 7de5239.
- `FaultyError` still overrides `kind`, `existing_seq` and `conflict_reason`, so the faults that drop or change them (`ErrorsAsOther`, `NoExistingSeq`, `InventedExistingSeq`, `NoConflictReason`) break the store as before. `NotFoundBySeq` and `OtherSeqNotFound` build the same error in the new form.
- The one changed fault, `LiveFromNow`, is used by one test only, `delivered_while_started_reads_what_was_stored_before_the_open`. Under the old fault the stream ended at once; under the new one it stays live and skips what was stored before it opened. The variant this could let through is one that drops the read of "first" (D10 below): under the new fault the second event still arrives. D10 is caught, by that test and by `memory_store::the_memory_store_keeps_the_store_lifecycle_contract`, because the read that follows then gets "first" where it wants "second".

Spot runs on `-p gotoes-testkit` at a2bc2b6: N3b caught (as before, by `delivered_while_started_reads_a_second_event` and `delivered_while_started_refuses_a_historical_read`); D10 caught (above); SR10 and N1 still pass, in the same form, with the same class.

The verdict stays `capped`: 24 variants of class (a) or (b) pass (14 of class (a), 10 of class (b)).

### D10 (confirm pass): `delivered_while_started` drops its read of the first event

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -119,7 +119,7 @@ pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
             let first = append(&store, ordering("first", "a")).await;
             let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
-            next_is::<F::Store>(&mut events, "first", first).await;
+            let _ = first;
 
             append_and_read::<F::Store>(&store, &mut events, "second").await;
```

Caught by `contract::fault_tests::delivered_while_started_reads_what_was_stored_before_the_open` and `memory_store::the_memory_store_keeps_the_store_lifecycle_contract`.

Round 2 of 2; the cap applies. Base: c4c2ae5 (main). Worktree under the scratch directory at 7de5239. Every attempt was run with `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run --no-fail-fast`: the clock attempts on `-p gotoes-testkit -p gotoes-memorystore -p gotoes` (774 tests), the contract attempts on `-p gotoes-testkit` (158 tests). The unchanged commit passes all of them.

## Rounds 1 and 2, in short

Round 1 (912c5d9, verdict fail): 46 attempts, 10 caught, 35 passed (31 of class (a), 4 of class (b)), 1 equivalent. The faults of `fault_tests.rs` were coarse, so a check that comes late in a case, or that only another kind of break reaches, could be deleted. Commit bc9ebc6 answered it.

Round 2 (3dfe0b8, verdict capped): 105 attempts, 59 caught, 45 passed (33 of class (a), 12 of class (b)), 1 equivalent (C26: `seen_until` stops at the first `after` event, so its count is always 1). The 45 were round 1's C13, C17, C18, C19a, C19b and C40; seven clock variants (K50 to K56, K61); and 32 contract variants that keep every check but weaken what a case sets up.

Since 3dfe0b8: a055c1d and a11355c change the kit's library (the snapshot case reports why the append made during the build failed; `delivered_while_started` stores the first event before the stream opens, Go's order; the behind-consumer checks read the buffer that `buffered_to` returned), and 7de5239 adds four clock tests and fifteen `refused!` tests aimed at the round-2 survivors.

## Summary

**The 45 round-2 survivors, run again.** 23 are caught, 22 still pass (14 of class (a), 8 of class (b)). N3 and A6 no longer apply as written, because a055c1d changed the lines they edit; I wrote them again on the new code (N3b, A6b), and both are caught. Every clock survivor is caught, as are C13 and the four random seq-ref checks (C17 to C19b), whose faults now change one field and leave the rest of the stored text as it was. Of the 32 setup variants, 11 are caught (N3, N8, O3, O4, T1, T4, A1, A6, A7, B7, B8); the other 21, and C40, still pass, with the same cause as in round 2: no fault in `fault_tests.rs` breaks a store in the way the weakened setup was there to show.

**The changed library code.** 9 attempts on the lines a055c1d and a11355c changed: 6 caught, 3 passed (D6 class (a), D2 and D8 class (b)). D6 is the order `delivered_while_started` had before a055c1d; the test added for it does not refuse it, because its fault (`LiveFromNow`) also ends the stream, so the case fails on the second event whatever the order.

At 7de5239, 25 variants of class (a) or (b) passed, so the verdict was `capped`; at a2bc2b6, D6 is caught and 24 pass. Each is listed under "Entries for TIDY.md".

## Classification

As in round 2. For the clock, the inputs are an application's tests that use `ManualClock`. For the suites, they are the stores a store's tests run them on: a weakened case is class (a) when a store an author could plausibly write passes the case's whole public suite on the variant and fails it at the commit, and class (b) when only an unusual store shows it.

## Variants that pass, class (a)

### N5 (round 2): `historical_read` reads as many events as appended, without comparing their sequences

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -146,11 +146,7 @@ async fn next_is<S: EventStore>(events: &mut Events<S>, id: &str, seq: Seq) {
 
 /// Reads the next event of `events`, which must be the one at `seq`.
 async fn next_at<S: EventStore>(events: &mut Events<S>, seq: Seq) {
-    same(
-        &next_event::<S>(events, DEADLINE).await.metadata.seq,
-        &seq,
-        "the event delivered",
-    );
+    let _ = (next_event::<S>(events, DEADLINE).await, seq);
 }
 
 /// Go's `requireHistoricalRead`: a historical read returns exactly the
```

Result: no test failed. Class (a).

A store whose historical read before a start or after a close gives the right number of events, but the wrong ones or in another order (for example, newest first), passes `assert_store_lifecycle`. `SwapFirstTwo` would be refused by `delivered_while_started` first (it holds a live stream's first event back until a second comes), so the fault has to be historical only.

Test needed: a fault that yields a historical query's events newest first, refused by `lifecycle::historical_without_start` and `historical_after_close`.

### N6 (round 2): `historical_after_close` appends both events before the close

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -193,9 +193,8 @@ pub(super) async fn historical_after_close<F: LifecycleFactory>(factory: &F) {
             let store = factory.unstarted(ManualClock::default()).await;
             started(factory, &store).await;
             let first = append(&store, ordering("first", "a")).await;
-            factory.close(&store).await;
-
             let second = append(&store, ordering("second", "a")).await;
+            factory.close(&store).await;
 
             historical_read(&store, &[first, second]).await;
         },
```

Result: no test failed. Class (a).

A store that refuses appends once it is closed passes `assert_store_lifecycle`: no other lifecycle case appends after a close. Closing the writer with the store is a mistake a store's author makes.

Test needed: a fault under which `add_event` is refused after a close, refused by `lifecycle::historical_after_close`.

### N7 (round 2): `historical_without_start` starts the store first

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -176,6 +176,7 @@ pub(super) async fn historical_without_start<F: LifecycleFactory>(factory: &F) {
         "Given an unstarted store, when events are appended and read historically, then both work",
         async {
             let store = factory.unstarted(ManualClock::default()).await;
+            started(factory, &store).await;
 
             let first = append(&store, ordering("first", "a")).await;
             let second = append(&store, ordering("second", "a")).await;
```

Result: no test failed. Class (a).

A store that refuses historical queries before a start passes `assert_store_lifecycle` (appends before a start are still exercised by `refused_before_start`, historical reads are not).

Test needed: a fault under which a historical query of an unstarted store yields `StoreNotStarted`, refused by `lifecycle::historical_without_start`.

### N11 (round 2): `every_stream_ended` checks the first stream kept, not each

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -93,7 +93,7 @@ pub(super) async fn every_stream_ended<F: LifecycleFactory>(factory: &F) {
 
         factory.close(&store).await;
 
-        for (index, events) in streams.iter_mut().enumerate() {
+        for (index, events) in streams.iter_mut().enumerate().take(1) {
             let kind = refusal::<F::Store>(events, DEADLINE).await;
             same(
                 &kind,
```

Result: no test failed. Class (a).

A store whose close ends its live streams in order and stops at the first it cannot reach (the one the reader dropped, whose channel is closed: a `?` on the send) ends stream 0 and leaves stream 2 open. It passes `assert_store_lifecycle` on this variant. `DroppedStreamBlocksClose` blocks the whole close, so stream 0 fails too.

Test needed: a fault whose close ends only the streams opened before the first dropped one, refused by `lifecycle_close::every_stream_ended`.

### N12 (round 2): `idle_stream_ended` appends no unread event before the close

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -67,7 +67,6 @@ pub(super) async fn idle_stream_ended<F: LifecycleFactory>(factory: &F) {
         let store = factory.unstarted(ManualClock::default()).await;
         started(factory, &store).await;
         let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
-        append(&store, ordering("unread", "a")).await;
 
         factory.close(&store).await;
 
```

Result: no test failed. Class (a).

A store whose closed stream first delivers the events it holds and then reports `StreamClosed` passes `assert_store_lifecycle`: no other close case has an event in the stream when it closes. Draining a channel before reporting its end is a common shape.

Test needed: a fault under which a stream yields the events it holds before its `StreamClosed` error, refused by `lifecycle_close::idle_stream_ended`.

### O2 (round 2): `filtered_over_many` waits 5 s (`DEADLINE`) for each event, not 1 s

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -92,7 +92,7 @@ pub(super) async fn latest_then_burst<F: StoreFactory>(factory: &F) {
 /// Reads the next event of `events` within one second; it must be `id`
 /// at `seq`.
 async fn next_within_a_second<S: EventStore>(events: &mut Events<S>, id: &str, seq: Seq) {
-    let event = next_event::<S>(events, FILTERED_DELIVERY_BOUND).await;
+    let event = next_event::<S>(events, DEADLINE).await;
     same(
         &(event.metadata.id.as_str(), event.metadata.seq),
         &(id, seq),
```

Result: no test failed. Class (a).

A store whose filtered stream takes two or three seconds to step over 250 events it does not select (a PostgreSQL stream that polls every 100 ms and reads a short page each time) passes `assert_stream_ordering`. The 1 s bound is the case's point; nothing shows it is kept.

Test needed: a fault that delays each event a filtered live stream yields by 1.5 s when it follows more than 100 skipped sequences, refused by `ordering::filtered_over_many`.

### R1 (round 2): The race case drops its check that the event before is delivered at most once

```diff
--- a/crates/gotoes-testkit/src/contract/start_race.rs
+++ b/crates/gotoes-testkit/src/contract/start_race.rs
@@ -86,7 +86,7 @@ pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &
         );
     }
     assert!(
-        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
+        count(&ids[1]) <= 1 && count(&ids[2]) == 1,
         "{seen:?}"
     );
     assert!(
```

Result: no test failed. Class (a).

On a store that starts from its reader's position (`NowStart::AfterReaderPosition`, the PostgreSQL store), the event before the open may come once; a store that delivers it twice (the duplicate at the reader-position boundary that the case is named for) passes `assert_start_position`. On a store that starts after its newest event the earlier check (count 0) still holds.

Test needed: a `Reader` fault under which a live stream from now delivers the newest event before it twice, refused by `start_position::live_from_now_racing_appends`.

### T6 (round 2): `live_within_an_interval` does not move the clock after the open

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -112,7 +112,6 @@ pub(super) async fn live_within_an_interval<F: StoreFactory>(factory: &F) {
         let store = factory.store(clock.clone()).await;
         append(&store, tail("in-window-at-query-start")).await;
         let mut events = open(&store, Vec::new(), live(Start::Interval(INTERVAL_WINDOW))).await;
-        clock.advance(INTERVAL_WAIT);
 
         let first = next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await;
         same_ids(
```

Result: no test failed. Class (a).

A store whose live interval query works out its cut-off again from the clock at each poll (the cut-off slides) passes `assert_start_position`. The move is what the case is named for.

Test needed: a fault under which a live `Start::Interval` query yields nothing older than the interval before the clock's time at each poll, refused by `start_time::live_within_an_interval`.

### LS3 (round 2): `boundary_type_not_in_the_filter` filters by owner only

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -199,7 +199,7 @@ pub(super) async fn boundary_type_not_in_the_filter<F: StoreFactory>(factory: &F
             Step::Boundary("boundary", "scope-a", "rollup"),
             Step::Tail("tail", "scope-a", "domain"),
         ];
-        let tails_of_a = owned_by("scope-a").with_schema_types([Tail::SCHEMA_TYPE]);
+        let tails_of_a = owned_by("scope-a");
 
         let read = rewound(factory, &steps, vec![tails_of_a]).await;
 
```

Result: no test failed. Class (a).

A store that applies the query's schema types to the boundary too (so the boundary is left out when its type is not in the filter) passes `assert_latest_schema_type`: no other case has a schema-type filter.

Test needed: a fault under which the boundary event must match a filter's schema types, refused by `latest_schema::boundary_type_not_in_the_filter`.

### LS4 (round 2): `overlapping_branches` queries with one filter

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -179,10 +179,8 @@ pub(super) async fn overlapping_branches<F: StoreFactory>(factory: &F) {
             Step::Boundary("boundary", "scope-a", "shared"),
             Step::Tail("tail", "scope-a", "shared"),
         ];
-        let filters = vec![
-            owned_by("scope-a"),
-            Filter::default().with_namespace("shared"),
-        ];
+        let filters = vec![owned_by("scope-a")];
+        let _ = Filter::default();
 
         let read = rewound(factory, &steps, filters).await;
 
```

Result: no test failed. Class (a).

A store that reads each filter's branch and joins them without removing an event two branches share passes `assert_latest_schema_type`: the other case of two filters has branches with no event in common. `DuplicateFirst` fails the case whether the branches overlap or not.

Test needed: a fault under which an event that matches two filters is yielded once for each, refused by `latest_schema::overlapping_branches`.

### LS6 (round 2): `live_rewind` appends the tail before the stream is opened

```diff
--- a/crates/gotoes-testkit/src/contract/latest_schema.rs
+++ b/crates/gotoes-testkit/src/contract/latest_schema.rs
@@ -212,9 +212,9 @@ pub(super) async fn live_rewind<F: StoreFactory>(factory: &F) {
     let name = "Given a live rewind query when an event is appended after boundary resolution then it is delivered exactly once";
     named(name, async {
         let store = store_with(factory, &[Step::Boundary("boundary", "scope-a", "rollup")]).await;
-        let mut events = open(&store, vec![owned_by("scope-a")], live(rewind())).await;
         let tail = contract_event("tail", "scope-a", "domain", "a", Tail::default());
         append(&store, tail).await;
+        let mut events = open(&store, vec![owned_by("scope-a")], live(rewind())).await;
 
         same_ids(
             &next_ids::<F::Store>(&mut events, 2, START_DEADLINE).await,
```

Result: no test failed. Class (a).

The case is about an event appended after the boundary is resolved. On this variant the tail is history, so a store that delivers an event appended between the open and its first read twice (once from the table and once live) passes `assert_latest_schema_type`. `DuplicateSecond` duplicates the tail wherever it comes from.

Test needed: a fault under which a live stream yields twice each event appended after its open and before its first read, refused by `latest_schema::live_rewind`.

### A8 (round 2): The reserved-key batch holds the reserved event alone

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -159,7 +159,7 @@ where
             .map(|_| ())
             .map_err(|e| (e.kind(), e.to_string())),
         AppendPath::Batch => {
-            let batch: EventBatch = [ordering("ordinary", "a"), params()].into_iter().collect();
+            let batch: EventBatch = [params()].into_iter().collect();
             store
                 .add_event_batch(batch)
                 .await
```

Result: no test failed. Class (a).

A store that checks the reserved key of a batch's first event only passes `assert_reserved_keys` on this variant: Go's batch puts an ordinary event first for that reason.

Test needed: a fault under which a batch checks the reserved key of its first event only (and writes the rest), refused by `assert_reserved_keys`.

### B5 (round 2): `since_at_the_boundary` opens from two and zero below the buffer's oldest entry, not from one

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -221,7 +221,7 @@ pub(super) async fn since_at_the_boundary<F: StoreFactory>(factory: &F) {
         let (store, seqs, held) = behind_store(factory).await;
         let oldest = boundary(&held, &seqs);
         let mut streams = Vec::new();
-        for offset in [2, 1, 0] {
+        for offset in [2, 0] {
             let since = Seq::try_from(oldest.get() - offset).expect("a sequence above the third");
             streams.push((
                 since,
```

Result: no test failed. Class (a).

Offset 1, one below the oldest entry, is the boundary itself: the stream's next event is the buffer's first. A store with an off-by-one there (it serves `since = oldest - 1` from the buffer and drops or repeats the event at `oldest`) passes `assert_behind_consumer`. `BelowBufferTwice` fires for offset 2 as well, so it refuses this variant through offset 2.

Test needed: a `Buffered` fault under which only a stream from exactly one below the buffer's oldest entry yields its first event twice, refused by `behind::since_at_the_boundary`.

### SR10 (round 2): `repeat_kinds` tries the first two repeats only, not the literal ones

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -231,7 +231,7 @@ pub(super) async fn repeat_kinds<F: StoreFactory>(factory: &F) {
             reason: Some(IdempotencyConflictReason::PayloadDiffers),
         },
     ];
-    for repeat in repeats {
+    for repeat in repeats.into_iter().take(2) {
         repeated(factory, repeat).await;
     }
 }
```

Result: no test failed. Class (a).

A store that compares an event repeated in its batch after it has replaced its references, not as written, passes `assert_seq_ref_encoding`: the literal `{"batch_index": 0}` then differs from the replaced reference and is refused as a conflict, which only the third repeat checks. `ErrorsAsOther`, `NoConflictReason` and the other faults fail at the first or second repeat.

Test needed: a fault under which a batch's repeated event is compared with its references replaced by sequences, refused by `seq_ref::repeat_kinds`.

## Variants that pass, class (b)

### C40 (round 2): `boundary` drops its check that the buffer has evicted past the third event

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -247,9 +247,5 @@ fn boundary(held: &Buffer, seqs: &[Seq]) -> Seq {
         Buffer::Holding(held) => *held.start(),
         Buffer::Empty => panic!("the buffer holds nothing"),
     };
-    assert!(
-        oldest > seqs[2],
-        "the bound did not evict: the buffer starts at {oldest}"
-    );
     oldest
 }
```

Result: no test failed. Class (b).

Still passes. No test runs `since_at_the_boundary` on a buffer that evicts too little: `BelowBufferTwice` evicts as the fake buffer always does, and `IgnoreStart` fails on the sequences delivered. A store whose buffer evicts only the first two of the 300 events passes `since_at_the_boundary` on this variant, which then checks nothing about a boundary.

Test needed: a `Buffered` fault whose buffer starts at sequence 3, refused by `behind::since_at_the_boundary`.

### N1 (round 2): `live_refused` checks the kind of the second refusal only

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -73,7 +73,7 @@ pub(crate) async fn refusal<S: EventStore>(
 pub(crate) async fn live_refused<S: EventStore>(store: &S, start: Start, kind: StoreErrorKind) {
     let what = format!("a live read from {start:?}");
     let mut events = open(store, Vec::new(), live(start)).await;
-    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
+    let _ = refusal::<S>(&mut events, DEADLINE).await;
     same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
 }
 
```

Result: no test failed. Class (b).

The first read must still be an error, but of any kind. A store whose first live read is refused as `Other` (or `StoreClosed` before a start) and whose second is refused as it should be passes `assert_store_lifecycle`; every case that checks a refusal goes through `live_refused`. Few stores change the kind of a refusal between two reads.

Test needed: a fault whose stream's first error is of kind `Other` and whose later errors keep their kind, refused by `lifecycle::refused_before_start`.

### N4 (round 2): `append_and_read` (lifecycle) compares the ID delivered, not the sequence

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -137,11 +137,8 @@ async fn append_and_read<S: EventStore>(store: &S, events: &mut Events<S>, id: &
 /// `requireNext`.
 async fn next_is<S: EventStore>(events: &mut Events<S>, id: &str, seq: Seq) {
     let event = next_event::<S>(events, DEADLINE).await;
-    same(
-        &(event.metadata.id.as_str(), event.metadata.seq),
-        &(id, seq),
-        "the event delivered",
-    );
+    let _ = seq;
+    same(&event.metadata.id.as_str(), &id, "the event delivered");
 }
 
 /// Reads the next event of `events`, which must be the one at `seq`.
```

Result: no test failed. Class (b).

A store whose live stream gives an event a sequence other than the one `add_event` returned passes `delivered_while_started`. A store whose `add_event` returns the wrong sequence for every read is still refused by `historical_without_start`; only a store whose live path alone carries the wrong sequence passes the suite.

Test needed: a fault that adds one to the sequence of each event a live stream yields, refused by `lifecycle::delivered_while_started`.

### N10 (round 2): `started_twice` accepts a refusal that says `started`, not `already started`

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -121,7 +121,7 @@ pub(super) async fn started_twice<F: LifecycleFactory>(factory: &F) {
 
         let refused = start_refused(factory, &store).await;
 
-        assert!(refused.contains("already started"), "{refused}");
+        assert!(refused.contains("started"), "{refused}");
         factory.close(&store).await;
     })
     .await;
```

Result: no test failed. Class (b).

A second start refused with the text of a first-start failure (`store not started`) passes. `StartRefusalText` (`refused`) fails both forms.

Test needed: a fault whose second start is refused as `store not started`, refused by `lifecycle_close::started_twice`.

### O5 (round 2): `filtered_over_many` puts 25 events, not 250, before the second match

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -110,7 +110,7 @@ pub(super) async fn filtered_over_many<F: StoreFactory>(factory: &F) {
                 .with_aggregate_ids(["match"]),
         ];
         let first = append(&store, ordering("match-1", "match")).await;
-        let second = after_others(&store, 250, "match-2").await;
+        let second = after_others(&store, 25, "match-2").await;
         let mut events = open(&store, matching, live(Start::Beginning)).await;
 
         next_within_a_second::<F::Store>(&mut events, "match-1", first).await;
```

Result: no test failed. Class (b).

The third match still follows 150 others. A store that stops looking for a match after one page of 200 events it does not select (and so misses the second match) passes. Only a page size between 150 and 250 shows it.

Test needed: a fault under which a filtered live stream skips at most 200 sequences per poll and stops polling when a poll finds none, refused by `ordering::filtered_over_many`.

### R3 (round 2): The race case runs two iterations, not twenty

```diff
--- a/crates/gotoes-testkit/src/contract/start_position.rs
+++ b/crates/gotoes-testkit/src/contract/start_position.rs
@@ -133,7 +133,7 @@ pub(super) async fn live_from_now_racing_appends<F: StoreFactory>(factory: &F) {
         "the suites need a runtime of more than one thread, so that a writer races the open: run them on the multi-thread flavour of the Tokio runtime"
     );
     let store = Arc::new(factory.store(ManualClock::default()).await);
-    for iteration in 0..20 {
+    for iteration in 0..2 {
         start_race::race_once::<F>(&store, iteration).await;
     }
     })
```

Result: no test failed. Class (b).

`racing_appends_refuse_an_earlier_iterations_event` now refuses one iteration (C27), but every fault is deterministic, so two iterations refuse them all. A race that shows in one stream from now in ten passes this variant most of the time.

Test needed: a fault that breaks only the tenth or a later stream from now (for example, `FirstNowFromBeginning` applied to the tenth), refused by `live_from_now_racing_appends`.

### SR3 (round 2): The random case reads back the first 20 events of 200

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -188,7 +188,7 @@ pub(crate) async fn random_batch<F: StoreFactory>(factory: &F) {
             .unwrap_or_else(|error| panic!("seed {seed}: {error}"));
 
         same(&seqs.len(), &BATCH_SIZE, &format!("seed {seed}"));
-        for (position, written) in contents.iter().enumerate() {
+        for (position, written) in contents.iter().enumerate().take(20) {
             let stored = gotoes::EventStore::event_by_seq(&store, seqs[position])
                 .await
                 .unwrap_or_else(|error| panic!("seed {seed}, event {position}: {error}"));
```

Result: no test failed. Class (b).

A store whose reference replacement breaks after the twentieth event of a batch (a fixed-size table of positions, or two-digit positions) passes `assert_seq_ref_encoding`. Every `Changed` fault changes every event, so the first event that has the field fails.

Test needed: a fault that changes the stored data of the 150th event of a batch only, refused by `seq_ref_random::random_batch`.

### SR4 (round 2): The random case's batch holds 20 events, not 200

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -18,7 +18,7 @@ use crate::{ManualClock, StoreFactory};
 
 /// Go's `randomSeqRefBatchSize`: long enough to hold hundreds of
 /// references and thousands of random integers.
-const BATCH_SIZE: usize = 200;
+const BATCH_SIZE: usize = 20;
 
 /// Go's `SeqRefRandom`: integers across the marker range, strings of
 /// digits, and references in a list and in a map.
```

Result: no test failed. Class (b).

As SR3: a store that breaks only in long batches passes.

Test needed: the test of SR3.

### D2 (changed library code): The snapshot case counts an appending task that panicked as an append that finished

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -197,7 +197,7 @@ async fn within_the_bound(
 ) -> Result<(), String> {
     match tokio::time::timeout(SNAPSHOT_WAIT_BOUND, during).await {
         Ok(Ok(appended)) => appended,
-        Ok(Err(failed)) => Err(format!("the appending task failed: {failed}")),
+        Ok(Err(_)) => Ok(()),
         Err(_) => Err(format!("did not return within {SNAPSHOT_WAIT_BOUND:?}")),
     }
 }
```

Result: no test failed. Class (b).

A store whose `add_event` panics while a snapshot builder runs (a re-entrant lock taken with `try_lock().expect(..)`, a `RefCell` borrowed twice) passes `assert_snapshot_append`: the panic ends the spawned task, `within_the_bound` reads the `JoinError` as success, and the case passes. Only a store that panics on that one path shows it.

Test needed: a fault whose `add_event` panics for the event `during`, refused by `assert_snapshot_append` (for example `refused!(snapshot_append_refuses_a_panicking_append: Plain(Fault::PanicOn("during")), super::assert_snapshot_append)`).

### D8 (changed library code): The snapshot case passes when the builder was never called

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -248,7 +248,7 @@ where
         match appended {
             Some(Ok(())) => {}
             Some(Err(why)) => panic!("an ordinary append made while the builder ran: {why}"),
-            None => panic!("the builder was not called"),
+            None => {}
         }
     })
     .await;
```

Result: no test failed. Class (b).

A store whose `append_event_from_snapshot` reports success without calling the builder (a stub, or a store that skips the build when it thinks the snapshot is current) passes `assert_snapshot_append`. Writing `if let Some(Err(why)) = appended { panic!(..) }` for the `match` is a natural shape that makes this mistake.

Test needed: a fault whose `append_event_from_snapshot` returns a sequence without calling the builder, refused by `assert_snapshot_append`.

### DR2 (confirm at 4aa7abc; refused at 14c086e by `repeats_refuse_a_detail_naming_a_sequence`): `repeated` does not compare the sequence its refusal's detail carries

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -257,8 +257,8 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
         let carried = match refusal.detail() {
-            Some(StoreErrorDetail::EventAlreadyExists(error)) => Some(error.seq),
-            Some(StoreErrorDetail::IdempotencyConflict(error)) => Some(error.seq),
+            Some(StoreErrorDetail::EventAlreadyExists(_)) => Some(None::<gotoes::Seq>),
+            Some(StoreErrorDetail::IdempotencyConflict(_)) => Some(None),
             _ => None,
         };
```

Result: no test failed. Class (b).

A store whose detail names a sequence for an event repeated within its batch (Go's `Sequence` is 0 there) passes `assert_seq_ref_encoding`, provided its `existing_seq()` still says `None`, which the case checks separately. With the provided `existing_seq` the two agree, so only a store that overrides `existing_seq` apart from its detail shows it. No fault sets the detail's sequence: `InventedExistingSeq` changes `existing_seq()` only.

Test needed: a fault whose in-batch repeats carry a detail with `seq: Some(..)` while kind, `existing_seq()` and `conflict_reason()` stay as the memory store gives them, refused by `seq_ref::repeat_kinds`.

### DR7 (confirm at 4aa7abc; refused at 14c086e by the three new `repeats_refuse_a_detail_*` tests): `repeated` checks only that a detail is present

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -256,12 +256,7 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
-        let carried = match refusal.detail() {
-            Some(StoreErrorDetail::EventAlreadyExists(error)) => Some(error.seq),
-            Some(StoreErrorDetail::IdempotencyConflict(error)) => Some(error.seq),
-            _ => None,
-        };
-        same(&carried, &Some(None), "the sequence the refusal carries");
+        assert!(refusal.detail().is_some());
```

Result: no test failed. Class (b). The natural lazy form of the check; it lets through DR2's store and also one whose detail is of a variant that disagrees with its kind. The test named under DR2 refuses it (as does the one named under DR5 for the second store).

## Class (c) variants that passed

Rounds 1 and 2: none. Each variant there is one deleted, loosened or moved line, or a smaller number, that an author could write without meaning to.

Confirm at 4aa7abc: two (TE3, DR5), both refused at 14c086e.

Confirm at 14c086e: one (DQ2, with DQ4 its other spelling), below TE3 and DR5.

### TE3 (confirm at 4aa7abc; refused at 14c086e by `time_erasure_refuses_a_detail_of_another_type`): `assert_time_erasure` accepts a detail of any other variant

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -55,7 +55,8 @@ pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
                 let found = match error.detail() {
                     Some(StoreErrorDetail::EventNotFound(found)) => Some(found.seq),
-                    _ => None,
+                    Some(_) => Some(seq),
+                    None => None,
                 };
```

Result: no test failed. Class (c): the catch-all returns the value the test wants. It lets through a store whose refusal has kind `EventNotFound` and a detail of another variant (for example `SequenceNotCommitted`). Test that would refuse it: a fault whose not-found read keeps kind `EventNotFound` and carries a `SequenceNotCommitted` detail for the same sequence, refused by `assert_time_erasure`.

### DR5 (confirm at 4aa7abc; refused at 14c086e, in its form against the new code, by `repeats_refuse_a_detail_of_another_type`): `repeated` accepts a detail of any other variant

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -259,7 +259,8 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
             Some(StoreErrorDetail::EventAlreadyExists(error)) => Some(error.seq),
             Some(StoreErrorDetail::IdempotencyConflict(error)) => Some(error.seq),
-            _ => None,
+            Some(_) => Some(None),
+            None => None,
         };
```

Result: no test failed. Class (c), for the same reason as TE3. Test that would refuse it: a fault whose in-batch repeat keeps its kind, `existing_seq()` and `conflict_reason()` and carries a detail of another variant (for example `EventNotFound`), refused by `seq_ref::repeat_kinds`. The same test refuses DR7's acceptance of another variant; DR7's and DR2's acceptance of a sequence needs the test named under DR2.

### DQ2 (confirm at 14c086e): `repeated` accepts a duplicate's detail on a conflict

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref.rs
@@ -259,8 +259,8 @@ async fn repeated<F: StoreFactory>(factory: &F, repeat: Repeat) {
-        let carried = match (refusal.detail(), repeat.reason) {
-            (Some(StoreErrorDetail::EventAlreadyExists(error)), None) => Some((error.seq, None)),
-            (Some(StoreErrorDetail::IdempotencyConflict(error)), Some(_)) => {
+        let carried = match refusal.detail() {
+            Some(StoreErrorDetail::EventAlreadyExists(error)) => Some((error.seq, repeat.reason)),
+            Some(StoreErrorDetail::IdempotencyConflict(error)) => {
                 Some((error.seq, Some(error.reason)))
             }
             _ => None,
```

DQ4 is the same with the tuple match kept and its second element `_` in both arms.

Result: no test failed. Class (c): the duplicate arm returns the reason the case wants, so the comparison cannot fail on it; the plain form of dropping the type tie (`(error.seq, None)`, DQ7) is equivalent to the original. It lets through a store whose refusal has kind `IdempotencyConflict` and the right `conflict_reason()` but an `EventAlreadyExists` detail. Test that would refuse it: a fault that turns only a conflict's detail into an `EventAlreadyExists` at the same sequence (leaving a duplicate's detail as the memory store gives it), refused by `seq_ref::repeat_kinds`.

## Round-2 survivors now caught

### K50: `advance` ends only the first of the sleeps whose end it reaches

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -113,6 +113,7 @@ impl ManualClock {
                 .collect();
             ended
                 .into_iter()
+                .take(1)
                 .filter_map(|number| shared.pending.remove(&number))
                 .filter_map(|pending| pending.waker)
                 .collect()
```

Caught by `clock::tests::given_two_sleeps_ending_together_and_a_shorter_one_when_the_clock_passes_them_then_each_is_woken_and_ready`.

### K52: `advance_to` moves the clock by whole seconds only

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -125,8 +125,8 @@ impl ManualClock {
     /// `Mock.Set`.
     pub fn advance_to(&self, time: OffsetDateTime) {
         let ahead = time - self.now();
-        if let Ok(duration) = Duration::try_from(ahead) {
-            self.advance(duration);
+        if let Ok(seconds) = u64::try_from(ahead.whole_seconds()) {
+            self.advance(Duration::from_secs(seconds));
         }
     }
 
```

Caught by `clock::tests::given_a_time_part_of_a_second_ahead_when_advanced_to_then_both_readings_move_by_it`.

### K53: `advance` adds without saturating

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -103,7 +103,7 @@ impl ManualClock {
     pub fn advance(&self, duration: Duration) {
         let woken: Vec<Waker> = {
             let mut shared = self.lock();
-            shared.elapsed = shared.elapsed.saturating_add(duration);
+            shared.elapsed += duration;
             let elapsed = shared.elapsed;
             let ended: Vec<u64> = shared
                 .pending
```

Caught by `clock::tests::given_a_move_past_the_longest_duration_then_the_clock_stays_at_its_latest_time_and_wakes_its_sleeps`.

### K54: `now()` adds without saturating

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -180,8 +180,7 @@ impl Clock for ManualClock {
     type Sleep = ManualSleep;
 
     fn now(&self) -> OffsetDateTime {
-        let elapsed = time::Duration::try_from(self.elapsed()).unwrap_or(time::Duration::MAX);
-        self.start.saturating_add(elapsed)
+        self.start + self.elapsed()
     }
 
     fn instant(&self) -> Instant {
```

Caught by `clock::tests::given_a_move_past_the_longest_duration_then_the_clock_stays_at_its_latest_time_and_wakes_its_sleeps`.

### K55: The clock's Debug form counts the sleeps asked for, not those pending

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -171,7 +171,7 @@ impl fmt::Debug for ManualClock {
         formatter
             .debug_struct("ManualClock")
             .field("now", &self.now())
-            .field("pending_sleeps", &self.pending_sleeps())
+            .field("pending_sleeps", &self.requested_sleeps().len())
             .finish()
     }
 }
```

Caught by `clock::tests::given_a_moved_clock_with_a_dropped_sleep_then_its_debug_form_shows_its_time_and_what_is_pending`.

### K56: The clock's Debug form shows its start, not its time

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -170,7 +170,7 @@ impl fmt::Debug for ManualClock {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
         formatter
             .debug_struct("ManualClock")
-            .field("now", &self.now())
+            .field("now", &self.start)
             .field("pending_sleeps", &self.pending_sleeps())
             .finish()
     }
```

Caught by `clock::tests::given_a_moved_clock_with_a_dropped_sleep_then_its_debug_form_shows_its_time_and_what_is_pending`.

### K61: `advance` wakes only the first of the ended sleeps (it removes them all)

```diff
--- a/crates/gotoes-testkit/src/clock.rs
+++ b/crates/gotoes-testkit/src/clock.rs
@@ -117,7 +117,7 @@ impl ManualClock {
                 .filter_map(|pending| pending.waker)
                 .collect()
         };
-        woken.into_iter().for_each(Waker::wake);
+        woken.into_iter().take(1).for_each(Waker::wake);
     }
 
     /// Moves the clock on to `time`; a `time` at or before the clock's
```

Caught by `clock::tests::given_two_sleeps_ending_together_and_a_shorter_one_when_the_clock_passes_them_then_each_is_woken_and_ready`.

### C13: The reserved-key cases drop their check that the refusal names the key

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -135,7 +135,7 @@ where
     same(&refusal.0, &StoreErrorKind::ReservedKey, &what);
     let key = format!(r#"namespace "system", aggregate type "{aggregate_type}""#);
     assert!(
-        refusal.1.contains("reserved") && refusal.1.contains(&key),
+        refusal.1.contains("reserved") && !key.is_empty(),
         "{what}: {}",
         refusal.1
     );
```

Caught by `contract::fault_tests::reserved_keys_refuse_a_text_that_names_no_key`.

### C17: The random seq-ref case drops its check of the references in the list

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -140,7 +140,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
         .iter()
         .map(|reference| Some(named(reference)))
         .collect();
-    same(&refs, &wanted, context);
+    let _ = (&refs, &wanted);
     let nested: BTreeMap<&String, Option<Seq>> = read
         .nested
         .iter()
```

Caught by `contract::fault_tests::random_batch_reads_the_list_of_references`.

### C18: The random seq-ref case drops its check of the reference in the map

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -151,7 +151,7 @@ fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context:
         .iter()
         .map(|(key, reference)| (key, Some(named(reference))))
         .collect();
-    same(&nested, &wanted, context);
+    let _ = (&nested, &wanted);
 }
 
 /// A seed from the system clock, as Go's `seededRandom`.
```

Caught by `contract::fault_tests::random_batch_reads_the_map_of_references`.

### C19a: The random seq-ref case drops its check of the integers

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -124,7 +124,6 @@ pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomCo
 /// sequence of the position it named. Go: `requireRandomReferencesReadBack`.
 fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context: &str) {
     let read: RandomRead = serde_json::from_str(stored).expect("random content");
-    same(&read.ints, &written.ints, context);
     same(&read.strings, &written.strings, context);
     let floats: Vec<f64> = read
         .floats
```

Caught by `contract::fault_tests::random_batch_reads_the_integers`.

### C19b: The random seq-ref case drops its check of the strings

```diff
--- a/crates/gotoes-testkit/src/contract/seq_ref_random.rs
+++ b/crates/gotoes-testkit/src/contract/seq_ref_random.rs
@@ -125,7 +125,6 @@ pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomCo
 fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context: &str) {
     let read: RandomRead = serde_json::from_str(stored).expect("random content");
     same(&read.ints, &written.ints, context);
-    same(&read.strings, &written.strings, context);
     let floats: Vec<f64> = read
         .floats
         .iter()
```

Caught by `contract::fault_tests::random_batch_reads_the_strings`.

### N3: `delivered_while_started` appends and reads one event, not two

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -119,8 +119,6 @@ pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
             let first = append(&store, ordering("first", "a")).await;
             let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
             next_is::<F::Store>(&mut events, "first", first).await;
-
-            append_and_read::<F::Store>(&store, &mut events, "second").await;
             factory.close(&store).await;
         },
     )
```

Caught by `contract::fault_tests::delivered_while_started_reads_a_second_event`, `contract::fault_tests::delivered_while_started_refuses_a_historical_read`. Written again as N3b on the code a055c1d changed.

### N8: `closed_twice` closes once

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ -149,8 +149,6 @@ pub(super) async fn closed_twice<F: LifecycleFactory>(factory: &F) {
             started(factory, &store).await;
             factory.close(&store).await;
 
-            factory.close(&store).await;
-
             live_refused(&store, Start::Beginning, StoreErrorKind::StoreClosed).await;
         },
     )
```

Caught by `contract::fault_tests::closed_twice_closes_twice`.

### O3: `more_than_a_page` appends 50 events, not 250

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -131,7 +131,7 @@ pub(super) async fn more_than_a_page<F: StoreFactory>(factory: &F) {
     let name = "Given more events than one page, when queried historically, then every event is returned once in sequence order";
     named(name, async {
         let store = factory.store(ManualClock::default()).await;
-        let want = append_many(&store, "page", 250).await;
+        let want = append_many(&store, "page", 50).await;
 
         same(
             &read_ids(&store, Vec::new(), QueryOptions::default()).await,
```

Caught by `contract::fault_tests::more_than_a_page_reads_past_the_first_page`.

### O4: `latest_then_burst` no longer waits for the reader

```diff
--- a/crates/gotoes-testkit/src/contract/ordering.rs
+++ b/crates/gotoes-testkit/src/contract/ordering.rs
@@ -69,7 +69,6 @@ pub(super) async fn latest_then_burst<F: StoreFactory>(factory: &F) {
     named(name, async {
         let store = factory.store(ManualClock::default()).await;
         let window = old_then_window(&store).await;
-        caught_up(factory, &store).await;
         let two = NonZeroU32::new(2).expect("not zero");
         let mut events = open(&store, Vec::new(), live(Start::LatestN(two))).await;
         same(
```

Caught by `contract::fault_tests::latest_then_burst_waits_for_the_reader`.

### T1: The time cases write their boundary at UTC, not at +09:00 and -07:00

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -45,7 +45,8 @@ async fn earlier_and_boundary<F: StoreFactory>(
     clock.advance(BETWEEN_APPENDS);
     let boundary = append(&store, tail("boundary")).await;
     let created = created(&store, boundary).await;
-    (store, created.to_offset(offset))
+    let _ = offset;
+    (store, created)
 }
 
 async fn created<S: EventStore>(store: &S, seq: Seq) -> OffsetDateTime {
```

Caught by `contract::fault_tests::from_a_time_writes_its_boundary_away_from_utc`, `contract::fault_tests::live_from_a_time_writes_its_boundary_away_from_utc`.

### T4: `live_from_a_time` reads the event from history and not the live one

```diff
--- a/crates/gotoes-testkit/src/contract/start_time.rs
+++ b/crates/gotoes-testkit/src/contract/start_time.rs
@@ -79,12 +79,6 @@ pub(super) async fn live_from_a_time<F: StoreFactory>(factory: &F) {
             &["boundary"],
             "the event read from history",
         );
-        append(&store, tail("live")).await;
-        same_ids(
-            &next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await,
-            &["live"],
-            "the event read live",
-        );
     })
     .await;
 }
```

Caught by `contract::fault_tests::live_from_a_time_hands_off_to_live`.

### A1: Time erasure writes its expiry at UTC, not at +09:00

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -37,7 +37,8 @@ pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
         let clock = ManualClock::default();
         let store = factory.store(clock.clone()).await;
         let in_tokyo = UtcOffset::from_hms(9, 0, 0).expect("an offset");
-        let expires_at = (clock.now() - Duration::from_mins(1)).to_offset(in_tokyo);
+        let _ = in_tokyo;
+        let expires_at = clock.now() - Duration::from_mins(1);
         let seq = append(
             &store,
             tail("expired-non-UTC").with_erasure(ErasureConfig::at(expires_at)),
```

Caught by `contract::fault_tests::time_erasure_writes_its_expiry_away_from_utc`.

### A6: The snapshot case accepts an ordinary append that is refused

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -196,7 +196,7 @@ async fn within_the_bound(
     during: tokio::task::JoinHandle<Result<(), String>>,
 ) -> Result<(), String> {
     match tokio::time::timeout(SNAPSHOT_WAIT_BOUND, during).await {
-        Ok(Ok(appended)) => appended,
+        Ok(Ok(_)) => Ok(()),
         Ok(Err(failed)) => Err(format!("the appending task failed: {failed}")),
         Err(_) => Err(format!("did not return within {SNAPSHOT_WAIT_BOUND:?}")),
     }
```

Caught by `contract::fault_tests::snapshot_append_refuses_a_refused_append`. Written again as A6b on the code a055c1d changed.

### A7: The snapshot case does not check that the snapshot append succeeded

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -237,11 +237,7 @@ where
             })
             .await;
 
-        assert!(
-            built.is_ok(),
-            "the snapshot append failed: {:?}",
-            built.err().map(|e| e.to_string())
-        );
+        let _ = built;
         let appended = appended
             .into_inner()
             .unwrap_or_else(std::sync::PoisonError::into_inner);
```

Caught by `contract::fault_tests::snapshot_append_refuses_a_failed_snapshot_append`.

### B7: `since_below_the_buffer` does not append and read after catching up

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -210,7 +210,6 @@ pub(super) async fn since_below_the_buffer<F: StoreFactory>(factory: &F) {
         let mut events = open(&store, Vec::new(), live(Start::AfterSeq(seqs[9]))).await;
 
         expect_seqs::<F::Store>(&mut events, &seqs[10..]).await;
-        append_and_read(&store, &mut events, "after").await;
     })
     .await;
 }
```

Caught by `contract::fault_tests::since_below_the_buffer_reads_the_append_after`.

### B8: `since_at_the_boundary` does not want the event appended after the open

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -232,7 +232,7 @@ pub(super) async fn since_at_the_boundary<F: StoreFactory>(factory: &F) {
 
         for (since, events) in &mut streams {
             let mut want: Vec<Seq> = seqs.iter().copied().filter(|seq| seq > since).collect();
-            want.extend(&after);
+            let _ = &after;
             expect_seqs::<F::Store>(events, &want).await;
         }
     })
```

Caught by `contract::fault_tests::since_at_the_boundary_reads_the_append_after`.

## Changed library code, attempts that were caught

### D6 (changed library code): `delivered_while_started` opens the stream before it stores the first event (the order before a055c1d)

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle.rs
@@ -116,8 +116,8 @@ pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
             let store = factory.unstarted(ManualClock::default()).await;
             started(factory, &store).await;
             // Go's order: the first event is stored before the stream opens.
-            let first = append(&store, ordering("first", "a")).await;
             let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
+            let first = append(&store, ordering("first", "a")).await;
             next_is::<F::Store>(&mut events, "first", first).await;
 
             append_and_read::<F::Store>(&store, &mut events, "second").await;
```

Result at 7de5239: no test failed. Class (a).

This is the order a055c1d put right, and an author can put it back without seeing a difference. A store whose live stream from `Start::Beginning` skips what was stored before it opened then passes `delivered_while_started` and, as I checked, the whole of `assert_store_lifecycle`. The test added for it, `delivered_while_started_reads_what_was_stored_before_the_open`, does not refuse this variant: `Fault::LiveFromNow` replaces the query by `QueryOptions::default().with_start(Start::Now)`, a historical query that ends at once, so the case fails on the second event whatever the order. With the fault changed to keep the query live (`options.with_start(Start::Now)`) the test refuses D6, and the unchanged commit still passes all 158 tests of `gotoes-testkit`.

At a2bc2b6 caught by `contract::fault_tests::delivered_while_started_reads_what_was_stored_before_the_open`, after a2bc2b6 made the change this entry asked for: in `faulty_store_tests.rs`, make `Fault::LiveFromNow` read the live query from now and keep it live (`options.with_start(Start::Now)`).

### D1: `buffered_to` returns the first buffer it reads that holds anything, without checking it reaches the last event

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -95,7 +95,7 @@ async fn buffered_to<F: StoreFactory>(factory: &F, store: &F::Store, last: Seq)
     let waited = tokio::time::timeout(DEADLINE, async {
         loop {
             match buffer(factory, store).await {
-                Buffer::Holding(held) if *held.end() >= last => return Buffer::Holding(held),
+                Buffer::Holding(held) => return Buffer::Holding(held),
                 Buffer::Empty | Buffer::Holding(_) => tokio::time::sleep(BUFFER_POLL).await,
                 Buffer::Unbuffered => return Buffer::Unbuffered,
             }
```

Caught by `contract::fault_tests::behind_consumer_keeps_a_buffered_store`.

### D3: The snapshot case counts an append that did not finish within the bound as finished

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ -198,7 +198,7 @@ async fn within_the_bound(
     match tokio::time::timeout(SNAPSHOT_WAIT_BOUND, during).await {
         Ok(Ok(appended)) => appended,
         Ok(Err(failed)) => Err(format!("the appending task failed: {failed}")),
-        Err(_) => Err(format!("did not return within {SNAPSHOT_WAIT_BOUND:?}")),
+        Err(_) => Ok(()),
     }
 }
 
```

Caught by `contract::fault_tests::snapshot_append_refuses_a_lock`.

### D5: `fallen_behind` accepts a buffer whose oldest entry is the sequence itself

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -111,7 +111,7 @@ async fn buffered_to<F: StoreFactory>(factory: &F, store: &F::Store, last: Seq)
 fn fallen_behind(held: &Buffer, seq: Seq) {
     match held {
         Buffer::Unbuffered => {}
-        Buffer::Holding(held) if *held.start() > seq => {}
+        Buffer::Holding(held) if *held.start() >= seq => {}
         held => panic!("the buffer still holds {seq}: {held:?}"),
     }
 }
```

Caught by `contract::fault_tests::stopped_reading_refuses_a_buffer_holding_the_first_behind`.

### D7: `buffered_to` reads an empty buffer as no buffer

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -96,8 +96,8 @@ async fn buffered_to<F: StoreFactory>(factory: &F, store: &F::Store, last: Seq)
         loop {
             match buffer(factory, store).await {
                 Buffer::Holding(held) if *held.end() >= last => return Buffer::Holding(held),
-                Buffer::Empty | Buffer::Holding(_) => tokio::time::sleep(BUFFER_POLL).await,
-                Buffer::Unbuffered => return Buffer::Unbuffered,
+                Buffer::Holding(_) => tokio::time::sleep(BUFFER_POLL).await,
+                Buffer::Empty | Buffer::Unbuffered => return Buffer::Unbuffered,
             }
         }
     });
```

Caught by `contract::fault_tests::stopped_reading_refuses_a_buffer_holding_the_first_behind`.

### D9: `fall_behind` waits for the buffer to reach the first event, not the last

```diff
--- a/crates/gotoes-testkit/src/contract/behind.rs
+++ b/crates/gotoes-testkit/src/contract/behind.rs
@@ -128,7 +128,7 @@ async fn behind_store<F: StoreFactory>(factory: &F) -> (F::Store, Vec<Seq>, Buff
 /// first has been evicted.
 async fn fall_behind<F: StoreFactory>(factory: &F, store: &F::Store) -> Vec<Seq> {
     let seqs = append_behind(store, "behind", APPENDS).await;
-    let held = buffered_to(factory, store, seqs[seqs.len() - 1]).await;
+    let held = buffered_to(factory, store, seqs[0]).await;
     fallen_behind(&held, seqs[0]);
     seqs
 }
```

Caught by `contract::fault_tests::behind_consumer_keeps_a_buffered_store`.

A sixth, D4 (the snapshot case ignores a refused append), is A6b above, caught by `snapshot_append_refuses_a_refused_append`.

## Entries for TIDY.md

One entry per variant of class (a) or (b) that still passes at 8930a3e (round 2, re-checked at 7de5239, confirmed at a2bc2b6, 4aa7abc, 14c086e, d1b7248 and 8930a3e), all from `reviews/TK1/adversary.md`. D6 is refused at a2bc2b6, and DR2 and DR7 (added at 4aa7abc) are refused at 14c086e; their entries are removed. 24 are as at 7de5239; RT8 is added at d1b7248:

- `reviews/TK1/adversary.md`, N5, class (a): `historical_read` reads as many events as appended, without comparing their sequences. Test needed: a fault that yields a historical query's events newest first, refused by `lifecycle::historical_without_start` and `historical_after_close`.
- `reviews/TK1/adversary.md`, N6, class (a): `historical_after_close` appends both events before the close. Test needed: a fault under which `add_event` is refused after a close, refused by `lifecycle::historical_after_close`.
- `reviews/TK1/adversary.md`, N7, class (a): `historical_without_start` starts the store first. Test needed: a fault under which a historical query of an unstarted store yields `StoreNotStarted`, refused by `lifecycle::historical_without_start`.
- `reviews/TK1/adversary.md`, N11, class (a): `every_stream_ended` checks the first stream kept, not each. Test needed: a fault whose close ends only the streams opened before the first dropped one, refused by `lifecycle_close::every_stream_ended`.
- `reviews/TK1/adversary.md`, N12, class (a): `idle_stream_ended` appends no unread event before the close. Test needed: a fault under which a stream yields the events it holds before its `StreamClosed` error, refused by `lifecycle_close::idle_stream_ended`.
- `reviews/TK1/adversary.md`, O2, class (a): `filtered_over_many` waits 5 s (`DEADLINE`) for each event, not 1 s. Test needed: a fault that delays each event a filtered live stream yields by 1.5 s when it follows more than 100 skipped sequences, refused by `ordering::filtered_over_many`.
- `reviews/TK1/adversary.md`, R1, class (a): the race case drops its check that the event before is delivered at most once. Test needed: a `Reader` fault under which a live stream from now delivers the newest event before it twice, refused by `start_position::live_from_now_racing_appends`.
- `reviews/TK1/adversary.md`, T6, class (a): `live_within_an_interval` does not move the clock after the open. Test needed: a fault under which a live `Start::Interval` query yields nothing older than the interval before the clock's time at each poll, refused by `start_time::live_within_an_interval`.
- `reviews/TK1/adversary.md`, LS3, class (a): `boundary_type_not_in_the_filter` filters by owner only. Test needed: a fault under which the boundary event must match a filter's schema types, refused by `latest_schema::boundary_type_not_in_the_filter`.
- `reviews/TK1/adversary.md`, LS4, class (a): `overlapping_branches` queries with one filter. Test needed: a fault under which an event that matches two filters is yielded once for each, refused by `latest_schema::overlapping_branches`.
- `reviews/TK1/adversary.md`, LS6, class (a): `live_rewind` appends the tail before the stream is opened. Test needed: a fault under which a live stream yields twice each event appended after its open and before its first read, refused by `latest_schema::live_rewind`.
- `reviews/TK1/adversary.md`, A8, class (a): the reserved-key batch holds the reserved event alone. Test needed: a fault under which a batch checks the reserved key of its first event only (and writes the rest), refused by `assert_reserved_keys`.
- `reviews/TK1/adversary.md`, B5, class (a): `since_at_the_boundary` opens from two and zero below the buffer's oldest entry, not from one. Test needed: a `Buffered` fault under which only a stream from exactly one below the buffer's oldest entry yields its first event twice, refused by `behind::since_at_the_boundary`.
- `reviews/TK1/adversary.md`, SR10, class (a): `repeat_kinds` tries the first two repeats only, not the literal ones. Test needed: a fault under which a batch's repeated event is compared with its references replaced by sequences, refused by `seq_ref::repeat_kinds`.
- `reviews/TK1/adversary.md`, C40, class (b): `boundary` drops its check that the buffer has evicted past the third event. Test needed: a `Buffered` fault whose buffer starts at sequence 3, refused by `behind::since_at_the_boundary`.
- `reviews/TK1/adversary.md`, N1, class (b): `live_refused` checks the kind of the second refusal only. Test needed: a fault whose stream's first error is of kind `Other` and whose later errors keep their kind, refused by `lifecycle::refused_before_start`.
- `reviews/TK1/adversary.md`, N4, class (b): `append_and_read` (lifecycle) compares the ID delivered, not the sequence. Test needed: a fault that adds one to the sequence of each event a live stream yields, refused by `lifecycle::delivered_while_started`.
- `reviews/TK1/adversary.md`, N10, class (b): `started_twice` accepts a refusal that says `started`, not `already started`. Test needed: a fault whose second start is refused as `store not started`, refused by `lifecycle_close::started_twice`.
- `reviews/TK1/adversary.md`, O5, class (b): `filtered_over_many` puts 25 events, not 250, before the second match. Test needed: a fault under which a filtered live stream skips at most 200 sequences per poll and stops polling when a poll finds none, refused by `ordering::filtered_over_many`.
- `reviews/TK1/adversary.md`, R3, class (b): the race case runs two iterations, not twenty. Test needed: a fault that breaks only the tenth or a later stream from now (for example, `FirstNowFromBeginning` applied to the tenth), refused by `live_from_now_racing_appends`.
- `reviews/TK1/adversary.md`, SR3, class (b): the random case reads back the first 20 events of 200. Test needed: a fault that changes the stored data of the 150th event of a batch only, refused by `seq_ref_random::random_batch`.
- `reviews/TK1/adversary.md`, SR4, class (b): the random case's batch holds 20 events, not 200. Test needed: the test of SR3.
- `reviews/TK1/adversary.md`, D2, class (b): the snapshot case counts an appending task that panicked as an append that finished. Test needed: a fault whose `add_event` panics for the event `during`, refused by `assert_snapshot_append` (for example `refused!(snapshot_append_refuses_a_panicking_append: Plain(Fault::PanicOn("during")), super::assert_snapshot_append)`).
- `reviews/TK1/adversary.md`, D8, class (b): the snapshot case passes when the builder was never called. Test needed: a fault whose `append_event_from_snapshot` returns a sequence without calling the builder, refused by `assert_snapshot_append`.
- `reviews/TK1/adversary.md`, RT8, class (b): `assert_start_position` checks the runtime with `debug_assert!`, so a build without debug assertions runs the suite on a one-thread runtime and passes it without racing. Test needed: the two one-thread tests in `tests/memory_store.rs` (`given_a_runtime_of_one_thread_then_the_start_position_suite_fails_at_once`, `..._makes_no_store`) run in a profile without debug assertions as well, for example from `scripts/check deep`.
