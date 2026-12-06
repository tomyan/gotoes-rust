Commit: 72e1969e4233f67e985570841e1b3734cdfa3b19
Verdict: pass

# Fidelity review, slice TK1 (round ten, re-confirm at 72e1969)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Commits since round nine's 8930a3e: fc3293a (review reports only) and
72e1969 (merge of origin/main bdbbf5f, slice E3: `gotoes-postgres`,
`FACTORY.md`, CI, `MAPPING.md`, `TIDY.md`, `reviews/E3`; `Cargo.lock` adds
`futures-core` and `ulid` to `gotoes-postgres` only).
`git diff fc3293a 72e1969 -- crates/gotoes-testkit crates/gotoes-memorystore
crates/gotoes` is empty, so no ported test changed.

At 72e1969, `CARGO_BUILD_JOBS=4 cargo test -p gotoes-testkit -p
gotoes-memorystore` passes with a private target directory
(`/tmp/claude-0/s/462971707729/scratchpad/tk1-target`): kit 154 unit, 11
and 4 integration; memory store 155 unit, 9, 1 and 4 integration. The counts
match round nine.

## Round ten: verdict

Pass. No Go test or table case of TK1 is lost or weakened; the table in the
earlier record below stands unchanged. No new Rust test asserts behaviour
without Go support.

---

Earlier record (round nine and before), kept unchanged:


# Fidelity review, slice TK1 (round nine, re-confirm at 8930a3e)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Reviewed commit 8930a3e against round eight's d1b7248 (`git diff d1b7248
8930a3e -- crates/gotoes-testkit crates/gotoes-memorystore crates/gotoes`).
Commits in between: 98143e2 (review reports only), baa0321 (merge of
origin/main ee439ff, slice B4: `crates/gotoes-server`, `MAPPING.md`,
`TIDY.md` and `reviews/B4` only), 56bf66c (`test:`), 8930a3e (`TIDY.md`).

At 8930a3e, `CARGO_BUILD_JOBS=4 cargo test -p gotoes-testkit -p
gotoes-memorystore` passes with a private target directory
(`/tmp/claude-0/s/462971707729/scratchpad/tk1-target`): kit 154 unit, 11
and 4 integration; memory store 155 unit, 9, 1 and 4 integration. The counts
match round eight.

## Round nine: verdict

Pass. No Go-mapped case changed; nothing is missing or weakened.

| Change | Effect on Go cases | Status |
|---|---|---|
| `crates/gotoes-testkit/tests/memory_store.rs` (56bf66c): `Unmade::store` replaces `let made = true; assert!(!made, ...); MemoryStore::with_clock(clock)` with `unreachable!("a store was made before the runtime was checked")`; the parameter becomes `_clock` | The only change under the three crates. `Unmade` serves only `given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store`, the kit-only precondition test recorded in round eight (not Go-mapped; `MAPPING.md` area T). Both forms panic whenever a store is made. The test's `#[should_panic(expected = "the suites need a runtime of more than one thread")]` is unchanged, and the `unreachable!` message does not contain that text, so a store made before the check still fails the test. Its strength is unchanged. | no Go case lost or weakened |
| Merge baa0321 (B4) | Touches no file in `crates/gotoes-testkit`, `crates/gotoes-memorystore` or `crates/gotoes`. Its `MAPPING.md` changes are B4's server rows (the B1 server row and the new "Reads by sequence, the wait and health" section); no area T row or TK1 row changed. | n/a |
| `TIDY.md` (8930a3e) | Documentation only | n/a |

No new Rust test asserts behaviour that no Go test or Go source supports.
The round-seven table of Go tests and their status stands unchanged below.


# Earlier record (round eight, at d1b7248, verdict pass)


# Fidelity review, slice TK1 (round eight, re-confirm at d1b7248)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Reviewed commit d1b7248 against round seven's 14c086e (`git diff 14c086e
d1b7248`; 23a528d committed review reports only). Kit paths are under
`crates/gotoes-testkit/`.

At d1b7248, `CARGO_BUILD_JOBS=4 cargo test -p gotoes-testkit -p
gotoes-memorystore` passes with a private target directory
(`/tmp/claude-0/s/462971707729/scratchpad/tk1-target`): kit 154 unit, 11
(10 + the new one) and 4 integration; memory store 155 unit, 9, 1 and 4
integration.

## Round eight: verdict

Pass. No Go-mapped case changed; nothing is missing or weakened.

| Change | Effect on Go cases | Status |
|---|---|---|
| `src/contract/start_position.rs`, `assert_start_position`: the multi-thread flavour check moves from inside `live_from_now_racing_appends` to the top of the suite, before `historical_cases` | Every case still runs, in the same order, with the same inputs and assertions. The race case (Go's "Given concurrent appends around query setup when live queries start from now ...") still makes one store and runs `start_race::race_once` 20 times; only its body's indentation changed. On a multi-thread runtime the check passes, so the suite's behaviour is unchanged; both callers (`gotoes-memorystore/tests/contracts.rs:44`, `gotoes-testkit/tests/memory_store.rs:40`) use `multi_thread, worker_threads = 2`. | no Go case lost or weakened |
| `tests/memory_store.rs`, new `given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store` (with factory `Unmade`, whose `store` panics) | Kit-only test of the kit's runtime precondition. Not Go-mapped: Go's goroutines have no runtime flavour; the precondition is the Rust form recorded in `MAPPING.md` (area T, "A suite is an async function") and `TIDY.md` TK1 items 5 and 17. It asserts nothing about store behaviour. | supported by MAPPING.md row; not unsupported behaviour |
| `MAPPING.md`, `TIDY.md`: text says the suite fails before it makes a store; TIDY item 17 records why | Documentation only | n/a |

The round-seven table of Go tests and their status stands unchanged below.


# Fidelity review, slice TK1 (round seven, re-confirm at 14c086e)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Reviewed commit 14c086e against round six's 4aa7abc (`git diff 4aa7abc
14c086e`). Kit paths are under `crates/gotoes-testkit/src/`.

At 14c086e, `CARGO_BUILD_JOBS=4 cargo test -p gotoes-testkit -p
gotoes-memorystore` passes with a private target directory
(`/tmp/claude-0/s/462971707729/scratchpad/tk1-target`): kit 154 unit
(150 + the four new `refused!` tests), 10 and 4 integration; memory store 155
unit, 9, 1 and 4 integration.

## Round seven: verdict

Pass. Round six's one finding (the seq-ref repeats accepted either detail
type) is answered as Go has it, and nothing regressed. Nothing is missing or
weakened.

| Round-six finding | Go asserts (`internal/testutil/seq_ref_encoding_contract.go`) | Kit asserts at 14c086e (`contract/seq_ref.rs`, `repeated`) | Status |
|---|---|---|---|
| repeated key, same payload: duplicate at 0 | `duplicate, ok := gotoes.IsEventAlreadyExists(err); require.True(ok); duplicate.Sequence == 0` (lines 230-232) | `kind() == EventAlreadyExists`; `existing_seq() == None`; `detail()` must be `EventAlreadyExists(e)` (a case with `reason: None` accepts no other variant) and `(e.seq, None) == (None, None)`; `conflict_reason() == None`; nothing stored | **ported**. `IdempotencyConflict` detail now fails the match (`carried` is `None`, compared with `Some((None, None))`) |
| literal equal to the reference as written: duplicate at 0 | as above (lines 256-258) | as above | **ported** |
| different payload: conflict | `require.ErrorAs(err, &conflict)` with `ErrIdempotencyConflict`; `conflict == {Sequence: 0, Reason: "payload differs"}` (lines 242-244) | `kind() == IdempotencyConflict`; `existing_seq() == None`; `detail()` must be `IdempotencyConflict(e)` with `(e.seq, Some(e.reason)) == (None, Some(PayloadDiffers))`; `conflict_reason() == Some(PayloadDiffers)`; nothing stored | **ported**. The detail's reason is now read, which is the field Go's `require.Equal` compares; the whole of Go's struct (sequence and reason) is checked from the detail |
| literal equal to the sequence it would take: conflict | as above (lines 270-272) | as above | **ported** |

Notes on the fix:

- The match keys on `repeat.reason` rather than `repeat.kind`. In all four
  `Repeat` rows the two are paired (`EventAlreadyExists` with `None`,
  `IdempotencyConflict` with `Some(PayloadDiffers)`), and `kind()` is still
  checked against `repeat.kind` above, so the result is the same as keying
  on the kind.
- The three new faults (`DetailOfAnotherType`, `DetailNamesASequence`,
  `DetailOtherReason`, `contract/faulty_tests.rs`) change only `detail()`
  (`contract/faulty_store_tests.rs`, `changed_detail`); `kind`,
  `existing_seq`, `conflict_reason` and the text are the memory store's. So
  each `refused!` test (`repeats_refuse_a_detail_of_another_type`,
  `repeats_refuse_a_detail_naming_a_sequence`,
  `repeats_refuse_a_detail_with_another_reason`,
  `time_erasure_refuses_a_detail_of_another_type`) can fail only on the
  detail check, which is the check round six asked to be tightened. The
  first is exactly round six's suggested fault.
- `time_erasure_refuses_a_detail_of_another_type` adds a refusal for
  `assert_time_erasure` (detail `EventAlreadyExists` at the sequence not
  found); the case's check (`EventNotFound` with `seq`) is unchanged from
  round six, and remains ported.
- MAPPING seq-ref row now says the detail is "the typed error of the case's
  kind, `EventAlreadyExists` or `IdempotencyConflict` with its reason, at no
  sequence", which matches the code. TIDY item 16 likewise matches.

## Round seven: nothing else regressed

- `FaultyError::new` is no longer `const` and computes `changed`; for every
  fault other than the three new ones `changed_detail` returns `None`, so
  `detail()` behaves as at 4aa7abc (inner detail, dropped under
  `ErrorsAsOther` and `NoDetail`). All earlier `refused!`/`kept!` tests pass.
- No other kit case, Go case or MAPPING row changed. Every other Go case
  keeps its round-six status (record below).

### New Rust tests with no Go test (round seven)

The four new `refused!` tests are tests of the kit (fault tests), not of a
store; each checks that a Go-mapped case fails a store that breaks it. Not
unsupported behaviour.

---

# Earlier record (round six, at 4aa7abc, verdict fail)


# Fidelity review, slice TK1 (round six, re-confirm at 4aa7abc)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Reviewed commit 4aa7abc against round five's a2bc2b6 (`git diff a2bc2b6
4aa7abc`). Kit paths are under `crates/gotoes-testkit/src/`.

At 4aa7abc, `CARGO_BUILD_JOBS=4 cargo test -p gotoes-testkit -p
gotoes-memorystore` passes with a private target directory
(`/tmp/claude-0/s/462971707729/scratchpad/tk1-target`): kit 150 unit
(148 + the two new `refused!` tests), 10 and 4 integration; memory store 155
unit, 9, 1 and 4 integration.

## Round six: verdict

Fail, on one narrow point. Two of round five's three findings are answered
as Go has them; the third (the duplicate-at-0 repeats) is answered with a
check looser than the Rust form of Go's `IsEventAlreadyExists`, and the same
looseness now applies to the two conflict repeats.

| Round-five finding | Go asserts | Kit asserts at 4aa7abc | Status |
|---|---|---|---|
| `time_erasure_contract.go`: expired event at +09:00 hidden by sequence and query | `errors.As(err, &notFound)`; `notFound.Sequence == seq` (lines 33-36); empty query | `assert_time_erasure`: `kind() == EventNotFound`; `detail()` is `Some(StoreErrorDetail::EventNotFound(found))` with `found.seq == seq`; empty query | **ported**. This is the MAPPING form of `errors.As` (B2 row). The text check is gone, which Go never made. New fault `NoDetail` (kind, text, `existing_seq`, `conflict_reason` kept, `detail` `None`) is refused (`time_erasure_refuses_no_detail`); `OtherSeqNotFound` and `ErrorsAsOther` still refuse it. MAPPING row `testutil.RunTimeErasureContract` now says the same |
| `seq_ref_encoding_contract.go`: repeated key, same payload: duplicate at 0 | `duplicate, ok := gotoes.IsEventAlreadyExists(err); require.True(ok); duplicate.Sequence == 0` (lines 230-232) | `repeated`: `kind() == EventAlreadyExists`; `existing_seq() == None`; `detail()` is **either** `EventAlreadyExists(e)` **or** `IdempotencyConflict(e)` with `e.seq == None`; `conflict_reason() == None`; nothing stored | **weakened** (narrowly). Go's `ok` is true only for the type `ErrEventAlreadyExists`; its Rust form is `detail()` being the `EventAlreadyExists` variant. The kit accepts the other variant too. A store error with kind `EventAlreadyExists`, `detail()` `IdempotencyConflict { seq: None, .. }` and its own `conflict_reason` giving `None` passes the kit, and Go's check would refuse the equivalent. The trait says the variant "agrees with kind" (`crates/gotoes/src/error/store_error.rs`, doc of `detail`), but the kit is where a store's conformance is checked, and nothing else in the case checks that agreement. Round five's prescribed fix was the `EventAlreadyExists` variant alone |
| same: literal equal to the reference as written: duplicate at 0 | as above (lines 256-258) | as above | **weakened**, same point |
| same: different payload: conflict | `require.ErrorAs(err, &conflict)` with `ErrIdempotencyConflict`; `conflict == {Sequence: 0, Reason: "payload differs"}` (lines 242-244) | kind `IdempotencyConflict`; `existing_seq() == None`; `detail()` either variant with `seq == None`; `conflict_reason() == Some(PayloadDiffers)` | ported in round five, and not made weaker here: the new check only adds. Same gap as above when read as the Rust form of `ErrorAs` (an `EventAlreadyExists { seq: None }` detail passes if `conflict_reason` is overridden), so the one fix covers it |
| same: literal equal to the sequence it would take: conflict | as above (lines 270-272) | as above | as the row above |
| memory store test `given_an_expired_event_written_in_another_zone_...` mislabelled | — | comment now: "Go: RunTimeErasureContract (internal/testutil/time_erasure_contract.go), which the kit's assert_time_erasure also runs: here the memory store's refusal is compared by value." Inputs are Go's (a minute before now, +09:00, id `expired-non-UTC`); it compares `Err(Error::EventNotFound(EventNotFound::new(seq)))` and an empty query | **answered**; names its Go test as CLAUDE.md requires |

Fix for the remaining point, in `contract/seq_ref.rs` `repeated`: pair the
variant with `repeat.kind`, for example

```rust
let carried = match (repeat.kind, refusal.detail()) {
    (StoreErrorKind::EventAlreadyExists, Some(StoreErrorDetail::EventAlreadyExists(error))) => Some(error.seq),
    (StoreErrorKind::IdempotencyConflict, Some(StoreErrorDetail::IdempotencyConflict(error))) => Some(error.seq),
    _ => None,
};
```

(and, for the conflicts, optionally `error.reason == PayloadDiffers` from the
detail, which is the field Go's `require.Equal` reads), with a `refused!`
fault whose `detail` gives the other repeat variant with `seq: None` while
`kind` and `conflict_reason` are the memory store's.

`TIDY.md` item 16 says the kit requires "`EventAlreadyExists` or
`IdempotencyConflict` with no sequence for each repeat", which describes the
code as it is; the MAPPING seq-ref row ("its `detail` Go's typed error with
no sequence, as Go's `IsEventAlreadyExists` and `IsIdempotencyConflict` read
it") describes the fix, not the code.

## Round six: nothing else regressed

- `faulty_store_tests.rs`: `FaultyError::detail` passes the memory store's
  detail through, dropped under `ErrorsAsOther` and `NoDetail`. Before
  4aa7abc it gave the trait's provided `detail` (`held_store_error` is
  `None`), so `None` for every fault; the existing faults that test details
  (`NoExistingSeq`, `InventedExistingSeq`, `NoConflictReason`,
  `NotFoundBySeq`, `OtherSeqNotFound`) override `existing_seq` and
  `conflict_reason` themselves and are unaffected. All `refused!` tests pass.
- `batch_retried` is unchanged (`existing_seq() == Some(seqs[0])`); round
  five's status (ported) stands.
- `names_seq` is removed with its only caller.
- No other kit case, Go case or MAPPING row changed. Every other Go case
  keeps its round-four status (tables in the earlier record below).

### New Rust tests with no Go test (round six)

`time_erasure_refuses_no_detail` and `repeats_refuse_no_detail` are tests
of the kit (fault tests), not of a store; each checks that a Go-mapped case
fails a store that breaks it. Not unsupported behaviour.

---

# Earlier record (round five, at a2bc2b6, verdict fail)


# Fidelity review, slice TK1 (round five, re-confirm after the B2 merge)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Reviewed commit a2bc2b6, against round four's 7de5239. Kit paths are under
`crates/gotoes-testkit/src/`.

At a2bc2b6, `CARGO_BUILD_JOBS=4 cargo test -p gotoes-testkit -p
gotoes-memorystore` passes with a private target directory (kit: 148 unit,
10 and 4 integration; memory store: 155 unit, 9, 1 and 4 integration,
`tests/contracts.rs` among them). The three `delivered_while_started` fault
tests passed five runs in a row. A first run in the shared
`/home/user/gotoes-rust/target` failed two or three kit fault tests, a
different set each time; that binary was built from the worktree
`/tmp/claude-0/s/462971707729/scratchpad/tk1c` (the backtraces name its
paths), which holds an uncommitted mutation of `contract/seq_ref.rs`. Those
failures are not a2bc2b6's.

## Round five: verdict

Fail. Two cases are weakened against Go now that slice B2 gives Go's typed
errors a Rust form (MAPPING row "`IsEventAlreadyExists`, `IsIdempotencyConflict`
(which return the typed error), and `errors.As` with a target of one of the
other five types" -> `StoreError::detail`). The kit still asserts the
pre-B2 stand-ins, which an error that gives `detail() == None` passes.
MAPPING itself names such errors in this repository: `gotoes_postgres::Error`
and `gotoes-projection`'s errors give `None` from `detail` until the
`TIDY.md` "2026-12-05, slice B2" item is done (row
"`errors.As` and `errors.Is` walking `Unwrap`...").

| Go case | Go asserts | Kit asserts at a2bc2b6 | Status |
|---|---|---|---|
| `time_erasure_contract.go`: expired event at a non-UTC offset hidden by sequence and query | `var notFound gotoes.ErrEventNotFound; require.True(t, errors.As(err, &notFound)); require.Equal(t, seq, notFound.Sequence)` (lines 33-36) | `assert_time_erasure` (`contract/appends.rs`): `error.kind() == EventNotFound` and `names_seq(&error.to_string(), seq)`, the sequence as a whole number in the text | **weakened**. Go reads the sequence the typed error carries. Rounds two to four accepted the text because no Rust form of `errors.As` existed and MAPPING row `testutil.RunTimeErasureContract` says "with its sequence in the text". Since B2 the form exists: `detail()` gives `StoreErrorDetail::EventNotFound(&EventNotFound { seq })`. A store whose error has the right kind and text but no detail, or a detail with another sequence, passes the kit and fails Go's case. Fix: require `matches!(error.detail(), Some(StoreErrorDetail::EventNotFound(found)) if found.seq == seq)` (the text check may stay as well), add a `refused!` fault whose error keeps kind and text but gives no detail, and bring the row `testutil.RunTimeErasureContract` in line with the `detail` row |
| `seq_ref_encoding_contract.go`: repeated key, same payload: duplicate at 0 | `duplicate, ok := gotoes.IsEventAlreadyExists(err); require.True(t, ok); require.Equal(t, int64(0), duplicate.Sequence)` (lines 230-232) | `repeated` (`contract/seq_ref.rs`): `kind() == EventAlreadyExists`, `existing_seq() == None`, `conflict_reason() == None`, nothing stored | **weakened**. `existing_seq()` is `None` both for Go's Sequence 0 and for an error with no detail, so the second check holds for any error of that kind. Go's check needs the typed value (`ok`) and its Sequence. Fix: require `detail()` to be `Some(StoreErrorDetail::EventAlreadyExists(e))` with `e.seq == None` |
| `seq_ref_encoding_contract.go`: repeated key, literal equal to the reference as written: duplicate at 0 | same as the row above (lines 256-258) | same as the row above | **weakened**, same fix |
| `seq_ref_encoding_contract.go`: batch appended twice is an identical retry at `seqs[0]` | `IsEventAlreadyExists` `ok`, `duplicate.Sequence == seqs[0]` (lines 217-219) | `batch_retried`: kind and `existing_seq() == Some(seqs[0])` | ported. `existing_seq` is the MAPPING form of `ErrEventAlreadyExists.Sequence` read through the interface (row "`ErrEventAlreadyExists.Sequence`, `ErrIdempotencyConflict.Reason`..."), and a `Some` value cannot come from an error that carries nothing. Checking `detail()` too would match Go more closely; not required for a pass |
| `seq_ref_encoding_contract.go`: repeated key, different payload: conflict | `require.ErrorAs(t, err, &conflict); require.Equal(t, ErrIdempotencyConflict{Sequence: 0, Reason: "payload differs"}, conflict)` (lines 242-244) | kind `IdempotencyConflict`, `existing_seq() == None`, `conflict_reason() == Some(PayloadDiffers)` | ported. `conflict_reason` `Some` needs the typed value (from `detail`, or a store's own override, which MAPPING approves as the form of `.Reason`); the struct has only `seq` and `reason`, and both are checked |
| `seq_ref_encoding_contract.go`: repeated key, literal equal to the sequence it would take: conflict | same as the row above (lines 270-272) | same as the row above | ported |

Every other Go case keeps its round-four status (tables below).

## Round five: what changed between 7de5239 and a2bc2b6

### The merge 06c0bc7 (origin/main 9eca694, slice B2)

- Under `crates/gotoes-testkit` the merge changes only
  `contract/faulty_store_tests.rs`: the faults `NotFoundBySeq` and
  `OtherSeqNotFound` build `Error::EventNotFound(gotoes::EventNotFound::new(..))`
  where they built `Error::EventNotFound { seq }`. The same faults, the same
  sequences. No kit case changes.
- B2 rewrote, in the memory store's own tests, the expected values of five
  seq-ref tests that TK1 had removed as copies of the kit's cases
  (`given_a_batch_with_a_reference_appended_twice_...`,
  `given_a_referencing_events_key_repeated_with_the_same_payload_...`,
  `..._with_another_payload_...`, `given_a_repeat_whose_literal_equals_the_reference_as_written_...`,
  `..._the_sequence_it_would_take_...`), to
  `Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(..))` and
  `Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(.., PayloadDiffers))`.
  The merge keeps TK1's removal. Each of those Go cases is still run on the
  memory store by `assert_seq_ref_encoding` (`tests/contracts.rs` line 70),
  through `batch_retried` and `repeat_kinds`. The copies compared the whole
  error value, so on the memory store they checked the typed value; the
  kit checks kind and the two accessors. For the memory store the accessors
  read `detail()` (its `existing_seq` and `conflict_reason` are the trait's
  provided ones since B2), so the conflict and retry cases still reach the
  typed value; the two duplicate-at-0 cases do not (see the verdict table).
- The non-UTC time-erasure test was not removed:
  `crates/gotoes-memorystore/src/query/tests.rs`
  `given_an_expired_event_written_in_another_zone_when_read_then_it_is_hidden_by_sequence_and_query`
  is kept (moved, and relabelled "Not in Go's contract, which the kit's
  assert_time_erasure runs"). It compares
  `Err(Error::EventNotFound(gotoes::EventNotFound::new(seq)))` exactly, so on
  the memory store Go's `notFound.Sequence` check is still made. The kit's
  `assert_time_erasure` (`tests/contracts.rs` line 52) runs the case for any
  store, and there it is weakened (see above). Its inputs are Go's case's;
  the label "Not in Go's contract" is wrong as written (it is Go's case,
  checked by value), a comment matter only.
- `crates/gotoes-memorystore/tests/public_api.rs` changes only to match the
  new variant shapes.

### a2bc2b6

- `faulty_store_tests.rs`, fault `LiveFromNow`: a live query from the
  beginning is now sent on as `options.with_start(Start::Now)`, keeping its
  delivery (live) and the rest of its options, where before it became
  `QueryOptions::default().with_start(Start::Now)` (historical, and its
  selection lost). The fault now breaks only what its name says. The
  `refused!` test `delivered_while_started_reads_what_was_stored_before_the_open`
  still fails the case on it. No case of the kit changes; no Go-mapped
  behaviour changes.
- `faulty_tests.rs`: the doc comment of `LiveFromNow` says "a live one from
  now", which now matches the code. `appends.rs`: the doc comment of
  `append_on_its_own_task` says what the task gives (`Ok`, or the refusal's
  text), which matches its `Result<(), String>`. Comments only.

### New Rust tests with no Go test (round five)

None. No kit test was added or removed between 7de5239 and a2bc2b6.

---

# Earlier record (round four, at 7de5239, verdict pass)


# Fidelity review, slice TK1 (round four, confirm pass)

Base 760c806; Go reference /home/user/gotoes at d9c89c7 (unchanged).
Reviewed commit 7de5239. Kit paths are under `crates/gotoes-testkit/src/`.
At 7de5239, `CARGO_BUILD_JOBS=2 cargo test -p gotoes-testkit` passes (148
unit, 10 and 4 integration). Only that command was run this round. Between
3dfe0b8 and 7de5239 nothing under `crates/gotoes-memorystore` or
`crates/gotoes` changed (`git diff --stat 3dfe0b8 7de5239 -- crates/gotoes-memorystore
crates/gotoes` is empty), so their round-two results stand.

No Go case is missing or weakened. Every Go case keeps the status it had at
3dfe0b8; the tables further down give each one, updated for 7de5239.

## Earlier rounds

- Round one (cba1aa8): fail. The time-erasure case looked for the sequence's
  digits anywhere in the error text, where Go compares `notFound.Sequence`.
- Round two (912c5d9): pass. Time erasure was fixed in 387d85a.
- Round three (3dfe0b8): pass. Changes to seq-ref, snapshot, lifecycle,
  start-race and behind-consumer cases; none weakened. Its record follows,
  unchanged.

## Round four: what changed between 3dfe0b8 and 7de5239

Commits a055c1d, a11355c and 7de5239 (26aef40 is docs only). Each change to
a ported case, checked against Go:

| Case | Change | Against Go | Status |
|---|---|---|---|
| snapshot append (`appends.rs` `assert_snapshot_append`) | the append task gives `Result<(), String>`. The case fails with the append's error text, or "did not return within 2 s", or "the builder was not called", where before it compared `Some(true)` | Go: `appended = callWithin(snapshotWaitBound, ...)` and `require.NoError(t, appended, ...)` (`snapshot_append_contract.go:31-39`). It still requires `Ok` within 2 s and the builder's result `Ok`; only the failure message is richer | ported, not weakened |
| lifecycle `delivered_while_started` | the first event is appended before the live stream from the beginning opens, then read by ID and sequence (`next_is`); the second is appended after and read the same way | Go (`store_lifecycle_cases.go:31-41`): `startStore`, `appendOrdering("first")`, `openStream`, `requireNext("first", first)`, `appendOrdering("second")`, `requireNext("second", second)`. The order and both checks now match Go | ported, now as Go |
| behind-consumer `buffered_to`, `fallen_behind`, `boundary` | `buffered_to` returns the `Buffer` it saw when it held `last`. `fallen_behind` and `boundary` check that state and do not ask the factory again | Go's `requireFallenBehind` and `boundarySequence` call `Buffered` again after `requireBufferedTo`. No append happens between the two calls, and the buffer's oldest entry only moves up as entries are evicted. So the state the wait saw has an oldest entry no higher than a later call would give, and `oldest > seq` (and `oldest > seqs[2]` in `boundary`) is at least as strict. `Unbuffered` still skips both checks, as Go's `nil` `Buffered` does. `Empty` cannot end the wait; `boundary` still fails on it | ported, not weakened |
| `stopped_reading`, `catching_up_while_evicted`, `since_below_the_buffer`, `since_at_the_boundary` | use the helpers above; their reads and expected sequences are unchanged | same Go cases | ported, unchanged |

The kit's function names at 3dfe0b8 are all present at 7de5239, except the
helpers whose signatures changed (above). The only test removed is
`fault_tests.rs` `stopped_reading_waits_for_the_buffer_to_reach_the_last`
(fault `BufferNeverCatchesUp`). That is a test of the kit, not of a Go case,
and it waited 5 s. a11355c gives the reason: a wait that ends early would now
leave stale state for `fallen_behind`, and the kit's own buffered run would
reject it at once. No Go case loses an assertion because of it.

### New Rust tests with no Go test (round four)

- `clock/tests.rs`: four tests of the kit's clock. They cover a move past the
  longest duration, the `Debug` form with a dropped sleep, `advance_to` by part
  of a second, and two sleeps ending together. They assert no store behaviour.
- `contract/fault_tests.rs`: 15 new `refused!` cases. Each shows a kit case
  failing on a store that breaks what that case checks: a key-less
  reserved-key text, a failed or refused snapshot append, a second close that
  panics, offsets read as UTC, a live hand-off read as historical, and reads
  that stop early. The faults are in `faulty_tests.rs`,
  `faulty_store_tests.rs` and `faulty_stream_tests.rs`. They test the kit and
  assert nothing beyond the Go cases they guard.

## Round three: what changed between 912c5d9 and 3dfe0b8

Commits 2256a0c, bc9ebc6, the merge 3714a05 of main eb5ccb4 (no change under
the three crates checked), c1a7e61 (docs) and 3dfe0b8. Each change to a
ported case, checked against Go:

| Case | Change | Against Go | Status |
|---|---|---|---|
| seq-ref `shown`, `embedded` | the stored data is decoded to `serde_json::Value` and compared to the expected JSON value, where it was compared as text | Go's `requireSecondReadsBack` compares the decoded payload (`require.Equal(t, want(seqs[0]), stored.Data)`, `seq_ref_encoding_contract.go:149`), so text form is not part of Go's check. A `Value` comparison is at least as strict as Go's struct comparison (an extra field fails it) | ported, not weakened |
| seq-ref `random_batch` floats | each float is parsed from the stored JSON number and compared to the written `f64`, where the array's text was compared to Rust's encoding | Go decodes to `[]float64` and compares with `require.Equal` (`seq_ref_random.go:95`); a correctly rounded parse of the stored number is the same comparison | ported, not weakened |
| seq-ref `random_batch` counts (3dfe0b8) | `below(4).min(3)`, `below(20).min(19)` | `below(n)` is `next() % n`, so the `min` never changes a count; Go's `random.Intn(4)`, `Intn(20)` ranges are kept | ported, unchanged |
| snapshot append | the append inside the builder runs on its own task; the case requires the append to return `Ok` within 2 s | Go's `callWithin` runs it on a goroutine and requires `NoError` within `snapshotWaitBound` (2 s) | ported, closer to Go |
| `blocked_read_woken` | the second read after the close is allowed `DEADLINE` (5 s), where it was allowed the wake bound (1 s) | Go: the first read within `closeWakeBound`, the second through `requireEndedWithin` (5 s). The first read keeps the wake bound | ported, now as Go |
| `live_from_now_racing_appends` | the writer task signals that it has started before the stream opens; the racing append's refusal is reported with its text | Go's `writerStarted` channel and `require.NoError(t, <-writerDone)` (`start_position_contract.go:103-113`) | ported, now as Go |
| lifecycle `delivered_while_started` (`append_and_read`) | the delivered event is checked by ID and sequence, where only the sequence was | Go reads the appended event; the ID adds to the check | ported, stronger |
| behind-consumer helpers | `HAS_BUFFER` plus `buffered() -> Option<Range>` replaced by `buffer() -> Buffer { Unbuffered, Empty, Holding }` (MAPPING row `BehindConsumerBackend.Buffered`); the call is under a 5 s deadline | Same three outcomes as before: `Unbuffered` skips the buffer checks as `HAS_BUFFER = false` did (Go's `nil` `Buffered`); `Empty` waits in `buffered_to` and fails in `fallen_behind` and `boundary`, as `None` did; `Holding` compares the same ends. The memory-store factories are unchanged and report `Unbuffered` by default, as before | ported, unchanged |
| `ManualClock::set` renamed `advance_to` | name only (MAPPING row `Mock.Set(t)`); `advance`, `sleep` and `now` saturate instead of overflowing | Go's `Set` and `Advance` behaviour on every input Go's tests use is unchanged; the clock tests keep their assertions | ported, unchanged |

No Go case changed status. No assertion was removed from a ported case: the
test names of the kit at 912c5d9 are all present at 3dfe0b8, and five are new.

### New Rust tests with no Go test (round three)

- `clock/tests.rs`: `given_the_longest_sleep_then_it_is_pending_and_the_clock_can_still_be_moved`,
  `given_a_sleep_polled_by_two_tasks_when_it_ends_then_the_last_task_is_woken`,
  `given_an_ended_sleep_then_its_debug_form_says_it_ended`. These test the kit's
  clock (saturation, Rust's `Future` waker rule, the `Debug` form); they assert
  no store behaviour.
- `contract/fault_tests.rs`: 35 new `refused!` cases and
  `refused_before_start_refuses_another_kind`, `refused_before_start_reads_twice`,
  with the fault store moved to `faulty_store_tests.rs`. Each shows a kit case
  fails on a store that breaks what that case checks; they test the kit and
  assert no store behaviour beyond the Go case they guard.

## Round two record (912c5d9)

Base 760c806; Go reference /home/user/gotoes at d9c89c7. Reviewed commit
912c5d9 (fix commit 387d85a; 912c5d9 changes `TIDY.md` only). Kit paths are
under `crates/gotoes-testkit/src/`. Every contract suite is run by
`crates/gotoes-testkit/tests/memory_store.rs` and
`crates/gotoes-memorystore/tests/contracts.rs`. At 912c5d9,
`cargo test -p gotoes-testkit -p gotoes-memorystore` passes, and so do
`cargo test -p gotoes --test clock --test backoff` and the unit tests of `gotoes`'s `clock`.

## Round one (cba1aa8, fail)

- Weakened: the time-erasure case checked only that the sequence's digits
  appeared somewhere in the not-found error's text, where Go compares
  `notFound.Sequence` exactly. Fixed in 387d85a (see the time_erasure table).
- Outside the verdict: eight assertions that the copies deleted in 81c7fb8
  made beyond Go's contracts. Their state at 912c5d9 is in the last section.

Between cba1aa8 and 912c5d9 the only changes to tests are in
`contract/appends.rs`, `contract/fault_tests.rs`, `contract/faulty_tests.rs`,
`gotoes-memorystore/src/lifecycle/tests.rs` and
`gotoes-memorystore/src/query/tests.rs`. The Go checkout is the same commit.
I re-checked each row below against that diff. No row other than time erasure
changes status.

## The Go tests and their status at 7de5239

The tables below are the round-two tables, updated to 7de5239.

## timeprovider

| Go test / case | Status | Rust |
|---|---|---|
| TestRealProvider | ported | `crates/gotoes/tests/clock.rs` `given_the_system_clock_when_read_then_the_time_is_between_two_reads_of_the_system_time` |
| TestVirtualProvider (initial, Advance 30m, Set) | ported | `clock/tests.rs` `given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time` |
| TestMockPendingTimers... "no timers" | ported | `clock/tests.rs` `given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted` (table `made_cases`) |
| ... "one pending timer" | ported | same table |
| ... "timer due at once never pends" | ported | same table (`sleep(ZERO)`) |
| ... "stopped timer" | ported | same table (drop is Stop; MAPPING row `Mock.PendingTimers()` / `ManualSleep`) |
| ... "fired timer" | ported | same table (`moved_cases`) |
| ... "fired then reset timer" | ported | same table (a new sleep is Reset; MAPPING row `Mock.PendingTimers()`) |
| ... "reset while pending counts once" | ported | same table |
| TestMockAdvanceConcurrentWithTimerStopAndResetDoesNotDeadlock | ported | `clock/tests.rs` `given_the_clock_advanced_on_one_thread_while_another_makes_polls_and_drops_sleeps_then_both_finish` (50 rounds, 200 per side, 5 s per round; the sleep is polled then dropped because there is no Reset, per the MAPPING row) |

## start_position_contract.go (`contract/start_position.rs`, `start_time.rs`, `start_race.rs`)

| Go case | Status | Rust |
|---|---|---|
| authorised events, no selector, scope from the beginning | ported | `from_the_beginning` |
| sequence boundary, since that sequence | ported | `after_a_sequence` |
| live from now, later event delivered once | ported | `live_from_now` (the 300 ms check also fails on an error or an end of stream) |
| concurrent appends around query setup (20 iterations) | ported | `live_from_now_racing_appends` / `start_race::race_once` (writer start handshake, as Go's `writerStarted`), `check_seen` |
| historical from now, empty | ported | `historical_from_now` |
| LatestN window retained | ported | `live_latest_window` |
| live LatestN, appended before first Next | ported | `live_latest_then_appends` |
| live FromLatestSchemaType, appended before first Next | ported | `live_latest_schema_type_then_appends` |
| lower and upper bounds, inclusive upper | ported | `upper_bound` |
| FromTime boundary inclusive (+09:00) | ported | `start_time::from_a_time` (the clock is moved 2 ms where Go sleeps) |
| FromTime live hand-off (-07:00) | ported | `start_time::live_from_a_time` |
| FromInterval, only current window (100 ms / 150 ms) | ported | `start_time::within_an_interval` |
| FromInterval live, cut-off does not slide | ported | `start_time::live_within_an_interval` |
| "Given X and Y ... start selectors are rejected", 10 pair cases | not applicable | MAPPING row `testutil.RunStartPositionContract`: `Start` holds one selector (decision 17) |
| "Given LatestN and X ... rejected", 5 cases | not applicable | same row |

## from_latest_schema_type_contract.go (`contract/latest_schema.rs`)

| Go case | Status | Rust |
|---|---|---|
| one scope with a boundary | ported | `boundary_and_tail` |
| scope without a boundary | ported | `no_boundary` |
| another owner, no boundary | ported | `other_owner_no_boundary` |
| another owner after the boundary | ported | `other_owner_after_boundary` |
| scopes with different boundaries | ported | `a_boundary_for_each_branch` |
| overlapping branches | ported | `overlapping_branches` |
| boundary type absent from tail filter | ported | `boundary_type_not_in_the_filter` |
| live rewind, delivered exactly once | ported | `live_rewind` |
| FromLatestSchemaType and SinceSequence / FromTime / FromInterval / LatestN rejected (4) | not applicable | MAPPING row `testutil.RunFromLatestSchemaTypeContract` |

## time_erasure_contract.go (`contract/appends.rs`)

| Go case | Status | Rust |
|---|---|---|
| expired event at a non-UTC offset hidden by sequence and query | ported | `assert_time_erasure`: kind `EventNotFound`, the sequence as a whole number in the text (`names_seq` splits on non-digits and requires a token equal to `seq`), and an empty query. Go compares `notFound.Sequence` exactly; the MAPPING row (`testutil.RunTimeErasureContract`) approves the sequence in the text, and a whole-number match tells sequence 1 from 10, 11 or 21. `fault_tests.rs` `time_erasure_refuses_another_sequence_named` shows a store that names sequence 11 for 1 now fails the case (it passed the round-one check). The memory store's exact value at +09:00 is checked again in `query/tests.rs` `given_an_expired_event_written_in_another_zone_when_read_then_it_is_hidden_by_sequence_and_query`. |

## reserved_key_contract.go (`contract/appends.rs`)

| Go case | Status | Rust |
|---|---|---|
| AddEvent x {watermark, system} | ported | `assert_reserved_keys` / `reserved` (both of Go's text substrings, the `ReservedKey` kind, nothing written) |
| AddEventBatch x {watermark, system} | ported | same |
| AppendEventFromSnapshot x {watermark, system} | ported | same |

## snapshot_append_contract.go (`contract/appends.rs`)

| Go case | Status | Rust |
|---|---|---|
| append to the snapshot's scope completes before the builder returns | ported | `assert_snapshot_append` (the append on its own task, `Ok` within 2 s, otherwise its error text; builder result Ok) |

## seq_ref_encoding_contract.go + seq_ref_random.go (`contract/seq_ref.rs`, `seq_ref_random.rs`)

| Go case | Status | Rust |
|---|---|---|
| hides a reference by `json:"-"` tag | not applicable | MAPPING row `testutil.RunSeqRefEncodingContract` (founder decision 34, slice A2c) |
| hides a reference by MarshalJSON | not applicable | same row |
| marker's digits in another field | not applicable to the kit | same row; kept in `crates/gotoes-memorystore/src/append/seq_ref_tests.rs` `given_a_marker_whose_digits_are_in_another_field_when_appended_then_it_is_refused...` |
| shown reference reads back with first's sequence | ported | `shown` (decoded JSON equal to Go's expected value; since 2256a0c) |
| embedded reference reads back | ported | `embedded` (decoded JSON equal to Go's expected value; since 2256a0c) |
| batch appended twice is an identical retry at seqs[0] | ported | `batch_retried` (kind plus `existing_seq`) |
| repeated key, same payload: duplicate at 0 | ported | `repeat_kinds` / `repeated` |
| repeated key, different payload: conflict {0, payload differs} | ported | same |
| repeated key, literal equal to reference as written: duplicate at 0 | ported | same |
| repeated key, literal equal to the sequence it would take: conflict | ported | same |
| long random batch, every reference reads back | ported, with a recorded difference | `random_batch`. The markers come from the store, not the seed; MAPPING row `RunSeqRefEncodingContract` records this and sends it to the founder. The seeded-marker form is kept in `gotoes-memorystore/src/append/random_seq_ref_tests.rs`. |

## store_lifecycle_contract.go + store_lifecycle_cases.go (`contract/lifecycle.rs`, `lifecycle_close.rs`)

| Go case | Status | Rust |
|---|---|---|
| unstarted, live {plain, SinceSequence, LatestN, FromNow, FromTime, FromLatestSchemaType}: ErrStoreNotStarted (6) | ported | `refused_before_start` over `live_selectors` (adds `Interval`; `AfterSeq(1)` for Go's `SinceSequence: 0`) |
| closed, live x the same 6: ErrStoreClosed | ported | `refused_after_close` |
| started store delivers appended events | ported | `delivered_while_started` (by ID and sequence since 2256a0c; first appended before the open, as Go, since a055c1d) |
| unstarted, invalid options: Next reports the options | not applicable | MAPPING row `testutil.RunStoreLifecycleContract` (no option is invalid, slice M2) |
| blocked Next woken by close within the wake bound, next read too | ported | `blocked_read_woken` (first read within the 1 s wake bound, second within 5 s, as Go; since 2256a0c) |
| idle stream with unread events: ErrStreamClosed | ported | `idle_stream_ended` |
| several streams, one closed by its reader | ported (reader-closed stream left out) | `every_stream_ended`; the dropped stream cannot be read, as the MAPPING row records |
| unstarted: append and historical read work | ported | `historical_without_start` |
| closed: append and historical read work | ported | `historical_after_close` |
| Start again: error naming "already started" | ported | `started_twice` |
| Start after Close: error naming "closed" | ported | `started_after_close` |
| Close again returns nil | ported | `closed_twice` (Rust's close returns nothing; it checks that live reads are still refused) |
| unstarted Close, live reads ErrStoreClosed | ported | `closed_unstarted` |

## behind_consumer_contract.go (`contract/behind.rs`)

| Go case | Status | Rust |
|---|---|---|
| stopped reading past the bound, delivers all once and the next append | ported | `stopped_reading` |
| catching up while more is appended and evicted | ported | `catching_up_while_evicted` |
| SinceSequence below the buffer's oldest entry | ported | `since_below_the_buffer` |
| SinceSequence at the table/buffer boundary (offsets -2, -1, 0) | ported | `since_at_the_boundary` (the boundary from the buffer state `buffered_to` saw, since a11355c) |

## stream_ordering_* (`contract/ordering.rs`)

| Go case | Status | Rust |
|---|---|---|
| live LatestN burst of more than N, in order | ported | `latest_then_burst` (Go's `DisableNotifications` has no Rust form; MAPPING row) |
| many non-matching between matching, within 1 s each | ported | `filtered_over_many` |
| more than one page, historical, each once in order | ported | `more_than_a_page` |
| resume with SinceSequence while an append is in flight (commit / rollback) | not applicable | MAPPING row `RunStreamOrderingContract` (`SequenceControl`; slice E3) |
| append in flight at a page boundary | not applicable | same |
| rolled-back sequence at a page boundary | not applicable | same |
| gap marker never returned | not applicable | same |
| live, append in flight below a committed event, commits (each mode) | not applicable | same |
| live, the same, rolls back (each mode) | not applicable | same |
| FromNow without notifications, earlier commits after later | not applicable | same |
| gap filler took the writer's sequence | not applicable | same |
| filtered, non-matching append in flight | not applicable | same |
| concurrent readers on one in-flight sequence; reader waiting inside Next | not applicable | same |
| partial progress below a held sequence | not applicable | same |

## stream_lifecycle_*, payload_*, external_registry_*

| Go | Status | Rust |
|---|---|---|
| RunStreamLifecycleContract (12 cases), RunPayloadDecodeContract (4), RunPayloadIsolationContract (5), RunExternalRegistryContract (1) | not applicable | MAPPING row `testutil.RunStreamLifecycleContract, RunPayloadDecodeContract, ...`: no Rust form |

## Rust tests with no Go test

None asserts store behaviour that Go's sources do not support. Each is backed
by a MAPPING row of Area T or tests the kit itself:
- `clock/tests.rs`: set earlier or same stays put (Go's `Set` only moves forward); set ahead moves the instant; `DEFAULT_START` and default instant; a clone shares the clock; a sleep is woken once at its end; two sleeps, only the first is woken; a zero sleep is ready at once; `requested_sleeps` order; `Debug` forms; `with_start_instant`. These come from the MAPPING rows for `ManualClock`, `requested_sleeps` and `with_start_instant`, or from Go's `Advance`/`NewTimer(0)`.
- `crates/gotoes/tests/clock.rs`: the system clock's instant, sleep, `Default`/`Debug`, and the clock through `&`, `Arc` and `Arc<dyn Clock>`. These were moved unchanged from `src/clock/tests.rs`; only the manual clock is new.
- `contract/fault_tests.rs`, `faulty_tests.rs`, `faulty_stream_tests.rs`: each case fails on a store that breaks what it checks. These are tests of the kit.
- `contract/seq_ref_random_tests.rs`, `support_tests.rs`: the generator and the checks.
- `tests/memory_store.rs` `given_a_runtime_of_one_thread_then_the_start_position_suite_fails_at_once`: from the MAPPING shape note.

- `gotoes-memorystore/src/lifecycle/tests.rs` (new in 387d85a): the refusals
  with `Error::StoreNotStarted` / `Error::StoreClosed` for each live selector;
  the close that ends kept streams with `Error::StreamClosed` on two reads and
  leaves no subscriber; `StartError::AlreadyStarted` / `Closed` with their
  texts, and a store closed unstarted refusing `start()`. Each is marked "Not in
  Go's contract". Go's sources support them: `internal/store/lifecycle.go`
  (`ErrStoreNotStarted`, `ErrStoreClosed`, "store already started", "store
  closed; a closed store cannot be started") and `internal/stream/errors.go`
  (`ErrStreamClosed`). They restore tests that existed before 81c7fb8.
- `gotoes-memorystore/src/query/tests.rs` (new in 387d85a): the exact
  `Error::EventNotFound { seq }` for an expiry at +09:00. This is Go's
  time-erasure case, checked by value.

The backoff tests moved from `crates/gotoes/src/backoff/tests.rs` to
`crates/gotoes/tests/backoff.rs` keep every test name and assertion. The only
change is `requested()` to `requested_sleeps()`.

## The 81c7fb8 deletions (outside the verdict)

These eight items assert more than Go's contracts. They do not count towards
the verdict. Their state at 912c5d9:

1. Lifecycle refusals by value and the text "store closed": restored
   (`lifecycle/tests.rs` `given_an_unstarted_or_a_closed_store_when_a_live_read_is_made_with_each_start_then_every_read_is_refused`).
2. Close: empty subscriber list, two reads per stream, the text "stream
   closed": restored (`given_live_streams_with_unread_events_and_one_dropped_when_the_store_is_closed_then_each_reads_stream_closed`).
3. Transitions: `StartError` values and full texts, and a store closed
   unstarted refusing `start()`: restored
   (`given_each_state_when_started_or_closed_then_go_s_transitions_hold`).
4. Historical read after close, by ID: not restored. The kit checks sequences,
   as Go does.
5. Time erasure, exact `EventNotFound { seq }` at a non-UTC offset: restored
   (`query/tests.rs`, above).
6. Batch retried: the store holding exactly 2 events after the refused retry
   is still not asserted.
7. Snapshot append: the result `Ok(seq(3))` and the stored order
   `["before", "during", "built"]` are still not asserted.
8. Racing appends from now: the order (`[after]` or `[racing, after]`) is
   still not asserted. The kit counts deliveries, as Go does.

Items 4, 6, 7 and 8 are open losses to `gotoes-memorystore`'s own tests, for
the founder or a later slice. Go's contracts do not ask for any of them.
