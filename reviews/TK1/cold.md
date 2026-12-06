Commit: 72e1969e4233f67e985570841e1b3734cdfa3b19
Verdict: pass

# Cold review, slice TK1: eighth confirm pass (the merge of main bdbbf5f)

Reviewed `8930a3e..72e1969`: fc3293a (`docs:`, `reviews/TK1` only) and 72e1969 (merge of origin/main bdbbf5f: slice E3, cb515c4, bdbbf5f). `scripts/check fast` exits 0 at 72e1969 (own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`; 2186 tests, all passed).

**Nothing of main is lost.** `git diff bdbbf5f 72e1969 --stat` lists only TK1's files: `crates/gotoes-testkit`, the moved tests of `gotoes-memorystore` and `gotoes`, `reviews/TK1`, `Cargo.lock` (+15, the kit), `MAPPING.md` (+42, 0 removed) and `TIDY.md` (+57, 0 removed). No E3 file (`crates/gotoes-postgres`, `reviews/E3`, `.github/workflows/ci.yml`, `FACTORY.md`) differs from bdbbf5f, and every line of `MAPPING.md` and `TIDY.md` on bdbbf5f is present at 72e1969.

**Nothing of TK1 is lost.** `git diff fc3293a 72e1969 -- crates/gotoes-testkit crates/gotoes-memorystore crates/gotoes` is empty. The `MAPPING.md` and `TIDY.md` additions are area T and TK1's section as they stood.

**E3 against TK1's rows and items.** `gotoes-postgres` does not depend on the kit and uses none of the items TK1 removed from `gotoes` (`ManualClock`, `assert_value_type` support), so nothing of E3 reaches area T's rows. E3's `MAPPING.md` row for Go's contract suites on PostgreSQL ("with the test kit, `PLAN.md` phase E step 9") and its TIDY item 9 agree with TK1's TIDY items 7 and 8, which leave running the suites on PostgreSQL to phase E step 9. The paths TK1's item 7 names in `gotoes-postgres` all exist at 72e1969.

Note (not a finding; no change to behaviour, API or the truth of a statement): E3 adds three more test clocks in `gotoes-postgres` (`src/database_tests/read_tests/selection_tests.rs:129` `FixedClock`, `fill_tests.rs:29` `HeldInstant`, `seam_tests.rs:92` `StepClock`). TK1's TIDY item 13 ("`gotoes-postgres`'s five clocks") records the eighth factoring review's list as taken at 810a76f, so it stays true as a record, but the next factoring pass over that crate should count eight.

Findings: none. Every earlier finding stays as recorded below.

---


# Cold review, slice TK1: seventh confirm pass (the merge of main ee439ff)

Reviewed `d1b7248..8930a3e`: 98143e2 (`docs:`, the reviews), baa0321 (merge of origin/main ee439ff, slice B4), 56bf66c (`test:`), 8930a3e (`docs:`). `scripts/check full` exits 0 at 8930a3e (own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`).

**Nothing of main is lost.** `git diff ee439ff 8930a3e --stat` lists only TK1's files (`crates/gotoes-testkit`, the moved tests of `gotoes-memorystore` and `gotoes`, `reviews/TK1`), `Cargo.lock` (+15, the kit), `MAPPING.md` (+42) and `TIDY.md` (+57); no file of `crates/gotoes-server` or `reviews/B4` differs from ee439ff. `git diff ee439ff 8930a3e -- MAPPING.md TIDY.md` has no removed line: every line of both files on ee439ff is present at 8930a3e. `MAPPING.md`'s addition is area T as it stood at d1b7248, appended after main's last row.

**Nothing of TK1 is lost.** The `+`/`-` lines of `git diff d1b7248 8930a3e -- MAPPING.md` are exactly those of `git diff 9eca694 ee439ff -- MAPPING.md` (main's B4 change since the merge base). For `TIDY.md` they are main's B4 section, placed before TK1's section and kept whole, plus 8930a3e's one line; the only other difference is where the blank line separating the sections falls. TK1's section is otherwise unchanged.

**TK1's code is unchanged but the test.** Outside `crates/gotoes-server`, `reviews`, `MAPPING.md` and `TIDY.md`, `git diff d1b7248 8930a3e` changes only `crates/gotoes-testkit/tests/memory_store.rs` (56bf66c): `Unmade::store` (line 98) now takes `_clock` and is `unreachable!("a store was made before the runtime was checked")`, in place of an `assert!` on a constant followed by `MemoryStore::with_clock`. Same behaviour (the factory panics if called), stated directly, as my note at d1b7248 asked; the doc comment ("A factory whose stores are never to be made") holds. `given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store` still expects the runtime-check panic, which `assert_start_position` (`src/contract/start_position.rs:30-34`) raises before any factory call.

**Commit kinds.** 98143e2 touches only `reviews/TK1` (`docs:`, right). baa0321 is a merge whose first-parent diff is exactly main's B4 files (`git diff 98143e2 baa0321 --stat` equals `git diff ee439ff`'s B4 side: 29 files, gotoes-server, `reviews/B4`, `MAPPING.md`, `TIDY.md`). 56bf66c touches one test file (`test:`, right). 8930a3e adds one line to `TIDY.md` (`docs:`, right).

**8930a3e's entry is true.** The RT8 line under TIDY TK1 item 14 matches `reviews/TK1/adversary.md` lines 21-29 and 1361: a variant writing the check as `debug_assert!` passes the kit's tests, class (b), with the test that would refuse it. It is phrased, as its sibling entries are, as the weakened variant under item 14's heading ("Each is a weakened case of the kit that its own tests still accept"); the code itself uses `assert!` (`start_position.rs:31`). It marks itself "(confirmed at d1b7248)", so the heading's "re-checked at 7de5239" does not misdate it.

Findings: none. Every earlier finding stays as recorded below.

---


# Cold review, slice TK1: sixth confirm pass (the runtime check comes first)

Checked `git diff 14c086e d1b7248`. 23a528d changes only `reviews/TK1/`.
Outside `reviews/`, d1b7248 changes four files:
- `MAPPING.md`: area T's "A suite is an async function" paragraph;
- `TIDY.md`: TK1 items 5 and 17;
- `crates/gotoes-testkit/src/contract/start_position.rs`;
- `crates/gotoes-testkit/tests/memory_store.rs`.

Nothing else changed. `crates/gotoes-testkit/public-surface.txt` is
unchanged. `start_position.rs` has 240 lines.

I ran `scripts/check full` at d1b7248 in a scratch worktree, with its own
target directory and CARGO_BUILD_JOBS=4. It exited 0 with "full gate
passed" (2042 tests run, 2042 passed).

## The change

- `start_position.rs:30-34`: `assert_start_position` now checks the runtime
  flavour first, before `historical_cases`. On a runtime of one thread no
  case runs and no store is made. The assertion and its message are the
  same as before. `live_from_now_racing_appends` (`:133-142`) no longer
  checks; only its indentation changed otherwise.
- Its other callers are the five `refused!` tests in `fault_tests.rs:82-83`
  and `:195-197`. Those run on `Builder::new_multi_thread()`
  (`fault_tests.rs:29`), so removing the check from the case does not leave
  a race case on one thread.
- The signature is unchanged:
  `pub async fn assert_start_position<F: StoreFactory>(factory: &F)`. This
  matches `MAPPING.md:960`, which is unchanged.
- The `# Panics` doc (`:24-28`) now says the suite panics on a runtime of
  one thread, before any store is made. That is what the code does.
- Go has no runtime flavour, and this check was already in the slice at
  14c086e. Moving it changes no behaviour that Go defines.

## The new test

`tests/memory_store.rs:92-109`: `Unmade::store` panics with "a store was
made before the runtime was checked". The test expects "the suites need a
runtime of more than one thread". If any case made a store before the
check, the panic message would not match and the test would fail. So the
test tells the new order from the old one.

## The mutation claim (TIDY item 17)

In a separate scratch worktree I made `ManualSleep::poll` return
`Poll::Ready(())` at once (`clock.rs:234`), with its own clean target
directory. I then ran `cargo nextest run -p gotoes-testkit` twice:
- Each run ended in about 10 s, with 7 failures, all in `clock::tests`.
- The mutant is caught.
- Both one-thread tests passed, and nothing timed out.

This supports item 17. My time was 10 s, against its 7 s, on a machine
shared with other reviewers.

One caution for whoever repeats this. My first runs shared a target
directory with the unmutated worktree. In those runs cargo ran stale
binaries: the new test seemed to fail, and later it ran with no rebuild at
all. A clean target directory removed this. It is a fault in how I first
ran the check, not in the slice.

## Text

- `MAPPING.md` area T now says that on a runtime of one thread the
  start-position suite fails at once, before it makes a store. This matches
  the code.
- `TIDY.md` items 5 and 17 match the code and the diff.

## Note (no change to behaviour, API or the truth of a statement)

- `tests/memory_store.rs:99-100`: `let made = true; assert!(!made, ...)` is
  an unconditional panic written so that `clippy::panic` (`Cargo.toml:46`)
  and `assertions_on_constants` do not fire. `allow-panic-in-tests`
  (`clippy.toml:9`) does not cover a trait method in a test file. A plain
  `unreachable!("a store was made before the runtime was checked")` says the
  same thing directly, and the workspace does not refuse `unreachable!`.
  This is test code and the behaviour is right, so it does not fail the
  review.

## Findings at d1b7248

None. No public item changed. The one change in behaviour (the order of
the runtime check) is what the commit, the doc, `MAPPING.md` and `TIDY.md`
say, and a test checks it.

---

Earlier record (cold review at 14c086e, verdict pass), kept below.


# Cold review, slice TK1: fifth confirm pass (a repeat's detail tied to its case)

Checked `git diff 4aa7abc 14c086e`. b2237a3 changes only `reviews/TK1/`.
Outside `reviews/`, 14c086e changes `MAPPING.md` (the
`RunSeqRefEncodingContract` row), `TIDY.md` (item 16),
`contract/seq_ref.rs` and three test files under
`crates/gotoes-testkit/src/contract/` (`fault_tests.rs`,
`faulty_store_tests.rs`, `faulty_tests.rs`). Nothing else changed. Go
reference: `/home/user/gotoes` at d9c89c7.

I ran `scripts/check full` at 14c086e in a scratch worktree (own target
directory, CARGO_BUILD_JOBS=4). It exited 0 with "full gate passed".
`crates/gotoes-testkit/src/contract/seq_ref.rs` has 280 lines, within the
limit of 280 (`scripts/structure-check:31`, `-le 280`).

## The earlier finding (4aa7abc): resolved

- `contract/seq_ref.rs:259-270` (`repeated`) now matches
  `(refusal.detail(), repeat.reason)`. An `EventAlreadyExists` detail counts
  only when the case has no reason. An `IdempotencyConflict` detail counts
  only when the case has a reason. The pair `(seq, reason)` must equal
  `(None, repeat.reason)`. Any other detail, or none, gives `None` and fails.
- This is what Go checks:
  - The duplicate cases (`internal/testutil/seq_ref_encoding_contract.go:230-232`,
    `:256-258`) require `IsEventAlreadyExists` and `Sequence == 0`.
  - The conflict cases (`:242-244`, `:270-272`) require `errors.As` to an
    `ErrIdempotencyConflict` equal to `{Sequence: 0, Reason: "payload differs"}`.
    The kit now checks that reason in the detail too, where at 4aa7abc it
    checked it only through `conflict_reason()`.
- The detail's variant is keyed on `repeat.reason`, not `repeat.kind`. In
  all four cases (`seq_ref.rs:204-233`), `reason` is `None` exactly when
  `kind` is `EventAlreadyExists`, and `kind` is still checked separately at
  `:251`. So the tie to the case's kind holds. `Repeat` is private, so
  nothing outside the module can build a case where the two disagree.
- How I know the new tests check this: in a scratch worktree of 14c086e I
  put back the 4aa7abc `seq_ref.rs` and ran the `repeats_refuse*` and
  `time_erasure_refuses*` tests. `repeats_refuse_a_detail_of_another_type`
  and `repeats_refuse_a_detail_with_another_reason` failed with "the case
  passed on a store that breaks it". The other twelve passed.
  `repeats_refuse_a_detail_naming_a_sequence` passes either way, because the
  sequence check was already there at 4aa7abc.
- Test-side faults (`faulty_store_tests.rs:145-199`, `:223-235`;
  `faulty_tests.rs:101-110`):
  - Each new fault changes only the detail: kind, text, `existing_seq` and
    `conflict_reason` still come from the inner error. So each refusal comes
    from the detail check.
  - The doc comments on `DetailOfAnotherType`, `DetailNamesASequence` and
    `DetailOtherReason` match `changed_detail`. The case that adds sequence 1
    to an error that already names a sequence keeps that sequence
    (`seq.or(..)`), which is consistent with "at no sequence".
  - `FaultyError::new` is no longer `const`. It is test code, so this is not
    a finding.
- Text:
  - The `MAPPING.md` row now says the detail is "the typed error of the
    case's kind, `EventAlreadyExists` or `IdempotencyConflict` with its
    reason, at no sequence". This matches the code. The row stays
    `proposed`, and its signature is unchanged.
  - `TIDY.md` item 16 names the four faults and what each changes, and says
    the cases refuse each one that applies to them. This matches
    `fault_tests.rs:187-192`: `DetailOfAnotherType` is refused by both
    cases, and the other two only by the repeats, which are the cases they
    apply to.

## Findings at 14c086e

None. No public item changed: the diff touches only private code in
`seq_ref.rs`, test files, and the text of one `proposed` row.

---

Earlier record (cold review at 4aa7abc, verdict fail), kept below.

# Cold review, slice TK1: fourth confirm pass (TIDY item 14, the kit reads `detail`)

Checked `git diff a2bc2b6 4aa7abc`. d3be2a6 changes only `reviews/TK1/`.
Outside `reviews/`, 4aa7abc changes `MAPPING.md` (two area T rows),
`TIDY.md` (items 14 and 16), one comment in
`crates/gotoes-memorystore/src/query/tests.rs`, and five files under
`crates/gotoes-testkit/src/contract/`. Go reference: `/home/user/gotoes` at
d9c89c7.

I ran `scripts/check full` at 4aa7abc (own target directory,
CARGO_BUILD_JOBS=4). It exited 0 with "full gate passed".

## The earlier finding (a2bc2b6): resolved

- `TIDY.md:769`, item 14, now says that until a2bc2b6 the fault test
  swapped the query for a historical one, and that the fault now keeps the
  query live and the test refuses D6. This matches
  `contract/faulty_store_tests.rs` and the D6 bullet marked **Done**.

## Finding at 4aa7abc

1. `crates/gotoes-testkit/src/contract/seq_ref.rs:259-264` (`repeated`)
   accepts either detail variant for every repeat, whatever the expected
   kind. Go does not.
   - What Go checks:
     - The two duplicate-at-0 cases (`internal/testutil/seq_ref_encoding_contract.go:230-232`
       and `:256-258`) call `gotoes.IsEventAlreadyExists(err)`. That
       returns `ok` only when `errors.As` finds an `ErrEventAlreadyExists`
       (`errors.go:85-95`).
     - The two conflict cases (`:242-244`, `:270-272`) call
       `require.ErrorAs` with an `ErrIdempotencyConflict` target.
   - What the kit checks: `kind() == repeat.kind`, and then that
     `detail()` is `EventAlreadyExists` *or* `IdempotencyConflict` with
     `seq == None`. Nothing ties the detail's variant to `repeat.kind`.
     `StoreError::detail` documents that "the variant agrees with `kind`"
     (`crates/gotoes/src/error/store_error.rs:163`), but no check in the
     kit enforces it.
   - How I know: in a scratch worktree of 4aa7abc I changed
     `FaultyError::detail` so that, under `Fault::NoDetail`, an
     `EventAlreadyExists` detail is returned as
     `StoreErrorDetail::IdempotencyConflict(&IdempotencyConflict::new(None, PayloadDiffers))`.
     The kind stays `EventAlreadyExists`. The test
     `repeats_refuse_no_detail` then failed with "the case passed on a
     store that breaks it". So `seq_ref::repeat_kinds` passes a store whose
     duplicate refusal Go's `IsEventAlreadyExists` reads as `ok == false`.
   - This changes which stores the kit accepts, so the verdict is fail.
   - The text describes the code accurately but is weaker than Go:
     - `TIDY.md` item 16 says "`EventAlreadyExists` or `IdempotencyConflict`
       with no sequence for each repeat", which is what the code does.
     - The `MAPPING.md` row for `RunSeqRefEncodingContract` says "its
       `detail` Go's typed error with no sequence, as Go's
       `IsEventAlreadyExists` and `IsIdempotencyConflict` read it". Go
       reads the one typed error that the case expects.
   - Fix: make the case require the variant that matches the expected
     kind:
     - `StoreErrorDetail::EventAlreadyExists` with `seq == None` when
       `repeat.kind` is `EventAlreadyExists`;
     - `StoreErrorDetail::IdempotencyConflict` with `seq == None` when it
       is `IdempotencyConflict`. For a conflict, Go compares the whole
       struct (`{Sequence: 0, Reason: "payload differs"}`), so the case
       could also read `reason` from the detail.
     - Add a `refused!` fault test whose detail has the wrong variant, as
       above, and update the row and item 16 to match.

## Checked and correct

- `assert_time_erasure` (`contract/appends.rs:56-60`) requires
  `detail()` to be `StoreErrorDetail::EventNotFound` and the found `seq`
  to equal the appended sequence. This is Go's `errors.As(err, &notFound)`
  and `notFound.Sequence == seq` (`time_erasure_contract.go:34-36`). The
  `names_seq` helper and the `Seq` import are removed, and the helper has
  no other caller.
- `FaultyError::detail` (`faulty_store_tests.rs:175-178`) passes the
  memory store's detail through, and drops it under `ErrorsAsOther` (which
  also turns the kind into `Other`) and under the new `NoDetail`. `NoDetail`
  leaves the kind, the text, `existing_seq` and `conflict_reason`
  unchanged, as its doc comment (`faulty_tests.rs:99`) says.
- The two new tests, `time_erasure_refuses_no_detail` and
  `repeats_refuse_no_detail`, test what their names say. Before 4aa7abc,
  both cases checked only things `NoDetail` keeps (the kind, the sequence
  in the text, `existing_seq`), so these tests show the detail check is
  what refuses the fault.
- `MAPPING.md`: of the two changed rows, only the third column (the
  description of the behaviour) changed. The Rust signatures and statuses
  are as before. The `RunTimeErasureContract` row matches the code.
- Public surface: no `pub` item is added, removed or changed. Every
  changed file is a private contract module or a test file, and
  `assert_time_erasure`'s signature is unchanged.
- `crates/gotoes-memorystore/src/query/tests.rs:316-317`: the comment now
  names `RunTimeErasureContract` in
  `internal/testutil/time_erasure_contract.go`, which exists and holds
  this case (same inputs: a +09:00 expiry a minute in the past). The test
  body is unchanged.
- `TIDY.md` item 16's statement about Postgres and projection errors
  matches the B2 rows it cites. No other line changed.
- No `#[expect]`, `#[allow]`, limit or test was relaxed.


# Cold review, slice TK1: third confirm pass (merge of B2, two fixes)

Checked only what changed since 7de5239: `git diff 7de5239 a2bc2b6 --
crates/gotoes-testkit crates/gotoes-memorystore crates/gotoes TIDY.md`, and
`git diff 9eca694 a2bc2b6`. Merge 06c0bc7 brings in origin/main 9eca694
(slice B2). a2bc2b6 holds the two fixes. Kit paths below are under
`crates/gotoes-testkit/src/`.

`scripts/check full` (CARGO_BUILD_JOBS=4), run at a2bc2b6: exit 0, "full
gate passed".

## Finding at a2bc2b6

1. `TIDY.md:769`, the lead sentence of TK1 item 14, is no longer true. It
   says: "the fault test added for it
   (`delivered_while_started_reads_what_was_stored_before_the_open`) swaps
   the query for a historical one, so it fails whatever the order".
   - At a2bc2b6, `contract/faulty_store_tests.rs:248-249` keeps the query
     live (`options.with_start(Start::Now)`).
   - The test no longer fails whatever the order. I put D6's order back
     (open, then append `first`) and the test failed, so it now refuses D6.
   - The D6 bullet at `TIDY.md:784` is marked **Done**, so the item now
     contradicts itself.
   - Fix: say this in the past tense ("swapped ..., until a2bc2b6"), or
     drop the clause. This changes the truth of a statement, so the
     verdict is fail. Nothing else blocks.

## The merge (06c0bc7): nothing from main lost

- Eight files changed on both sides since the merge base eb5ccb4:
  `Cargo.lock`, `MAPPING.md`, `TIDY.md`, three memory-store test files,
  `crates/gotoes/src/lib.rs` and `crates/gotoes/tests/public_api.rs`.
- Every line B2 added to `TIDY.md`, `MAPPING.md` and `Cargo.lock` is in
  a2bc2b6, and so is every line TK1 added. `git diff 9eca694 a2bc2b6 --
  TIDY.md MAPPING.md` removes no line.
- `append/seq_ref_tests.rs`, `query/tests.rs` and `traits/tests.rs` define
  the same test functions at a2bc2b6 as at 7de5239. Each kept test has
  B2's tuple-variant form, for example `query/tests.rs:267` and
  `traits/tests.rs:274,310`.
- The tests that TK1 removed and B2 had edited were changed by B2 in error
  syntax only (`Error::X { seq }` became `Error::X(gotoes::X::new(..))`),
  never in what they assert. So the earlier ruling holds: the kit's suites
  cover them.
- No struct-form use of `EventNotFound`, `EventAlreadyExists` or
  `IdempotencyConflict` remains under `crates/` outside
  `gotoes-client`'s own `ErrorKind`.
- `gotoes/src/lib.rs:70-73` and `tests/public_api.rs:45,104` (`with_origin`)
  are B2's.

## TK1 against its rows after B2

- `MAPPING.md` area T, the kit's `public-items.txt`, `public-surface.txt`,
  `lib.rs`, `factory.rs`, `helpers.rs` and `Cargo.toml` are unchanged since
  7de5239. The `MAPPING.md` lines that changed are B2's rows in areas A
  and M.
- The kit's library code does not build `EventMetadata` and does not match
  on a store's error variants. So B2's changes to `EventMetadata::new` and
  the error enum do not reach it. Only the test-only fault store changed:
  `faulty_store_tests.rs:258-271` now builds
  `Error::EventNotFound(gotoes::EventNotFound::new(..))`, with the same
  sequences as before (`seq`, and `seq + 10` for `OtherSeqNotFound`).
- The kit's cases read `StoreError::kind`, `existing_seq` and
  `conflict_reason`, as before. B2 adds `detail` and `held_store_error`
  with provided bodies.
  - `FaultyError` (`faulty_store_tests.rs:165-187`) overrides neither, so
    its `detail()` is `None`.
  - No kit case reads `detail()`, so this changes no outcome.
  - Go's contracts read `Sequence` from the typed error
    (`errors.As`). `existing_seq` is that value. The kit does not need
    `detail` to match Go.
  - Not a finding.

## The two fixes (a2bc2b6)

- `Fault::LiveFromNow` (`faulty_store_tests.rs:246-250`) now rewrites only
  the start of a live query from the beginning (`options.with_start(Start::Now)`).
  It keeps the delivery and the other options.
  - Under the kit's order (`lifecycle.rs:118-121`: append `first`, then
    open), the stream misses `first`, and
    `delivered_while_started_reads_what_was_stored_before_the_open`
    (`fault_tests.rs:106`) passes.
  - Under D6's order (open, then append), I checked in a scratch worktree
    that the same test fails. So it now refuses D6.
  - The old fault (live read as historical) is still covered by
    `Fault::LiveAsHistorical` (`fault_tests.rs:122`).
  - The doc comment at `faulty_tests.rs:82-84` matches the code.
- `contract/appends.rs:182-183` now says the task gives `Ok` or the
  refusal's text, which is what `:184-191` does. This closes my earlier
  note.
- `cargo test -p gotoes-testkit` at a2bc2b6: 148 + 10 + 4 passed.

## Record of the second confirm pass (7de5239, pass)

# Cold review, slice TK1: second confirm pass

Reviewed `git diff origin/main...7de5239` (main at eb5ccb4). Since the
last pass (3dfe0b8): a055c1d (the three findings below), a11355c (the
behind-consumer checks read the buffer state their wait last saw; two
broken-store tests no longer wait 5 s), 7de5239 (tests for the second
adversary review). Go reference: `/home/user/gotoes` at d9c89c7. Kit paths
below are under `crates/gotoes-testkit/src/`.

`scripts/check full` (CARGO_BUILD_JOBS=4), run in a clean worktree at
7de5239: exit 0, "full gate passed".

## Earlier rounds

- Round one (912c5d9, fail): eleven findings. All resolved at 3dfe0b8;
  see that round's record in this file's history (4d43366).
- Round two (3dfe0b8, fail): three new findings, checked here.

## Round two's findings, checked at 7de5239

1. The snapshot-append case dropped the append's error. **Resolved.**
   `contract/appends.rs:184-191` gives `Result<(), String>` from the task.
   `within_the_bound` (`:195-203`) names the refusal, a `JoinError` and the
   timeout apart. `:248-252` panics with which one it was, or "the builder
   was not called". This matches Go's `callWithin` and
   `require.NoError(t, appended, ...)`
   (`internal/testutil/snapshot_append_contract.go:30-39,52-63`). The
   fault test `snapshot_append_refuses_a_refused_append`
   (`contract/fault_tests.rs:105`) covers the refusal.
2. "A started store delivers" opened its stream before the first append.
   **Resolved.** `contract/lifecycle.rs:118-121` appends `first`, opens
   the live stream from the beginning, then requires `first` by ID and
   sequence. It then appends and reads `second`. This is Go's order
   (`store_lifecycle_cases.go:31-41`). The fault test
   `delivered_while_started_reads_what_was_stored_before_the_open`
   (`Fault::LiveFromNow`) covers the order.
3. `TIDY.md` named `HAS_BUFFER` and `buffered`. **Resolved.**
   `TIDY.md:739` now names `buffer` (`Buffer::Holding` from
   `BufferStats`).

## Findings at 7de5239

None that changes behaviour, public API or the truth of a statement.

## Notes (no verdict weight)

- `contract/behind.rs:92-150,244-255` (a11355c): `fallen_behind` and
  `boundary` now check the `Buffer` that `buffered_to` last read. They no
  longer call `StoreFactory::buffer` again.
  - Go reads the buffer again in each check
    (`behind_consumer_contract.go:160,171`).
  - Each case does nothing between the wait and the check. So the two
    readings differ only for a store whose buffer changes with no append.
  - Go's PostgreSQL store evicts inside `add` (`postgresstore/buffer.go:38-42`).
    For that store, and for any store that evicts as it adds, the outcome
    is the same.
  - Go's own check reads at once, with no wait. So a store that evicts
    later than it adds is already outside what Go's contract accepts
    reliably.
  - I record this as a change in the number of readings, not in what the
    contract accepts.
- `contract/appends.rs:182-183`: the comment still says the task "gives
  whether the append was accepted". It now gives `Ok` or the refusal's
  text. It is not false, but it is less than the code does.
- Round two's notes still stand, unchanged:
  - `clock.rs`: `instant()` does not saturate after `advance` has
    saturated `elapsed`.
  - `Buffer::Holding` can carry a reversed range beside `Buffer::Empty`.
  - The `.min(3)`/`.min(19)` guards in `contract/seq_ref_random.rs`.

## Checked with no finding

- 7de5239 and a11355c change no library item. `MAPPING.md`,
  `public-items.txt` and `public-surface.txt` are unchanged since
  3dfe0b8.
  - The changed `contract/*_tests.rs` files and `clock/tests.rs` are
    test modules.
  - The kit's broken stores (`faulty_*_tests.rs`, `fault_tests.rs`) gain
    `Refuse(&str)`, `LiveFromNow`, `ErrorTextWithoutKey`, `SnapshotFails`,
    `SecondClosePanics`, `OffsetsAsUtc` and `StopAfter` cases. Each is
    refused by the case it names.
  - `BufferNeverCatchesUp` is removed. `buffered_to` now returns only on
    `Holding` up to `last` or on `Unbuffered`. A wait that ended early
    fails at once on the eviction check of the kit's own buffered run.
- `buffered_to` against Go's `requireBufferedTo`:
  - polls until the newest entry is at or above `last`, every
    `BUFFER_POLL`, within `DEADLINE`;
  - returns at once for a store with no buffer;
  - keeps polling on an empty buffer.
- `boundary` keeps Go's `require.Greater(oldest, seqs[2])`.
- The `#[expect]`s are unchanged, and their reasons hold.
