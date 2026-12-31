Commit: 61d5fbe430f5a9679658a4c4a2d11230d2ad10d1
Verdict: pass

## Confirm pass at 61d5fbe (merge of origin/main)

I read `git diff --stat c6aaec6 61d5fbe`. Outside `reviews/`, the merge adds `PLAN.md` decision 112 (2 lines), `skills/gotoes/SKILL.md` and `skills/gotoes/reference.md`. Nothing under `crates/`, `MAPPING.md`, `TIDY.md` or `scripts/` changes. The code reviewed at c6aaec6 is the code at 61d5fbe, so I did not run the gate again.

What I checked for conflicts with LS1:
- **Decision 112.** It records the founder's approval of LS1's rows: `MAPPING.md` Area L at b5c095e, `Subscribers::len` and `is_empty` public for the stores' tests, and the two `QueryStream` rows corrected to have no `C: Clock` bound. This agrees with `TIDY.md` "2026-12-31, slice LS1" items 1 and 2 and with the code. The standing approval it sets up applies from now on and changes nothing in this slice.
- **The skill: crate list.** It describes only the stores' public behaviour, which LS1 does not change. `SKILL.md` lists the crates an application depends on and does not name `gotoes-localstore`. That is right, because the crate's documentation and its Area L row say no crate but the stores is to depend on it.
- **The skill: lifecycle and errors.** What it says about the lifecycle matches the code after LS1:
  - live queries need `start()` inside a runtime with its timer;
  - `close()` ends live streams with `StreamClosed`, stops the erasure loop and refuses later live queries with `StoreClosed`;
  - a closed store is not started again.

  The error table in `reference.md` says the two stores have the same variants, with SQLite adding `Storage`. That also still holds.
- **The skill: erasure.** It says an event is erased once its expiry is before `now - MARGIN`, at the next whole minute after `start` on the store's clock. That is `EventMetadata::is_erasable` and `gotoes-localstore`'s loop, which both stores now use.
- **The skill: pinned commit.** The skill pins `1ead00c`, an earlier `main`. A git dependency on `gotoes-memorystore` or `gotoes-sqlite` at a commit after LS1 also resolves their path dependency on `gotoes-localstore`, which is in the same repository, so the pin stays usable once LS1 merges.

No statement in the merged files is made untrue by LS1, and nothing merged conflicts with it. No new findings. Both earlier findings remain resolved.

---

## Confirm pass at c6aaec6

I read `git diff 6eef7d0 c6aaec6` (commits 41b3348, c45cf58, b1665d4 and c6aaec6) and `TIDY.md` "2026-12-31, slice LS1" item 10. The only change to library code is the doc comment at `crates/gotoes-localstore/src/lifecycle.rs:37-38`. Every other change is in test files, `MAPPING.md`, `TIDY.md` and `reviews/`. No public item changed.

I ran `scripts/check full` myself in a scratch worktree of c6aaec6, with its own target directory. It exited 0: 3453 tests passed in 20.4 s; doc tests, docs and dependencies passed. I have since removed the worktree.

### Earlier findings

1. **Resolved.**
   - `crates/gotoes-memorystore/src/append/random_seq_ref_tests.rs:163` now calls the fixture's `store_with_markers`. Both crates' `fixture_tests.rs` define it.
   - The SQLite fixture's test-only `SqliteStore::with_parts` is gone. Its `store_with_markers` builds the store through `OpenOptions::open_in_memory_with`, inside its own fixture.
   - I searched every memory-store file that `gotoes-sqlite` compiles by `#[path]` for `with_parts`. Only the two `store.rs` and `fixture_tests.rs` files have it, so no private name crosses any more.
   - The header at `crates/gotoes-memorystore/src/fixture_tests.rs:4-13` now lists `store_with_marker` and `store_with_markers`. It also says that `Store::new` and `Store::with_clock` are the memory store's public constructors, which the SQLite fixture gives too. That is true, and so is the `MAPPING.md` row that makes the same claim.
2. **Resolved.** `crates/gotoes-localstore/src/lifecycle.rs:37-38` now reads "the events erasable at `now` ([`gotoes::EventMetadata::is_erasable`])". This is what both implementations do.

### New changes since 6eef7d0

- **New tests.** The new tests in `gotoes-localstore/src/lifecycle/tests.rs` and `live/tests.rs` (adversary S1 to S4, and the Go names of fidelity finding 5) are tests only. Each names its Go test or says it is not in Go. They live in `tests.rs` files.
  - The `Fake` store's `lasting` runs move the manual clock forward. That is a test fake, not library code.
  - `given_a_run_lasting_past_whole_intervals_then_one_run_follows_at_once` checks the waits `[INTERVAL, 0, INTERVAL / 2]`. That is what `next_due` gives for a run that lasts 3.5 intervals.
- **New `MAPPING.md` row.** The Area L row for `internal/store/lifecycle_test.go` adds no public item. Its statements match the tests it names.
  - One clause, "a dropped stream is not closed by a later close", is covered by `given_a_live_stream_when_it_is_dropped_then_its_registration_is_removed`. That test checks that the registration is removed and does not call `close_all` after the drop. A removed registration cannot be reached by `close_all`, and a dropped stream cannot be observed, so the clause holds.

No new findings.

---

## First pass at 6eef7d0 (Verdict: fail)

Cold review of slice LS1, `git diff cd6d916 6eef7d0` (six commits, 683ae87 to 6eef7d0). Go reference `8fb72a1` (`/home/user/gotoes`).

## What I did

- I read `CLAUDE.md`, `MAPPING.md` Area L at 6eef7d0, the word diff of `MAPPING.md` (only the two `QueryStream<C>` rows, corrected as `TIDY.md` "2026-12-31, slice LS1" item 1 records, and the wording of the `Subscribers` and `QueryStream` rows changed), the `TIDY.md` and `LEDGER.md` diffs, and `reviews/LS1/rows.md`.
- I read every file of `crates/gotoes-localstore`. I compared each moved piece with the code it replaces in both stores at cd6d916:
  - `Error` and its `Display` and `source` against `gotoes-memorystore/src/error.rs`;
  - `Lifecycle`, `next_due`, `run_if_started` and the loop against both stores' `lifecycle.rs`;
  - `Subscribers`, `Subscription` and `LiveRead` against both stores' `live.rs`;
  - `QueryStream`, `Started` and `QueryStart` against both stores' `stream.rs` and `stream/start.rs`;
  - `accept_batch` against both stores' `append.rs`.
- I checked the stores' new crate-private conversions (`from_local` and `into_local` in `error.rs`, `start_error` in `lifecycle.rs`), `retry_unresolved` and `try_open`/`stream_of` in `gotoes-sqlite`, and `gotoes-sqlite/src/erasure.rs` against `gotoes::expired_erasure::erasable_before` and `EventMetadata::is_erasable` (`crates/gotoes/src/event.rs:148`). Both give the same results as the private copies they replace: a 5-minute margin, clamped at the ends, with a strict `<`.
- I checked the shared test files that `gotoes-sqlite` compiles by `#[path]` for any use of a private name. I also checked that the deleted sqlite copies (`append/tests.rs`, `lifecycle/tests.rs`, `erasure/expired_tests.rs`) differed from the memory store's files only in what the fixture now supplies.
- I ran `scripts/check full` in a scratch worktree of 6eef7d0, with its own target directory. It exited 0: 3449 tests passed in 21.7 s; doc tests, docs and dependencies passed.

## Checked and found sound

- **Behaviour.** The machinery is the memory store's code moved unchanged:
  - lock order;
  - waker kept before the closed check;
  - limit counting;
  - `online` above `opened_at`;
  - refusal clone on every poll;
  - snapshot's `NotSupported`;
  - `StreamClosed` from `QueryStart` once closed;
  - `next_due`;
  - the loop's weak hold and its run under the lifecycle lock.

  The SQLite store's reader still reads after `max(after, start)`. Its unresolved query still turns `StoreClosed` into `StreamClosed`, and `Storage` still holds the query unresolved. `into_local` and `from_local` round-trip every variant. The three variants carried as `Store(own)` (`EventNotFound`, `SequenceNotAvailable`, `Storage`) are never a refusal a stream holds: `Storage` goes to `unresolved`, and the other two come only from `event_by_seq` and `traits.rs:129`. So the `Debug` and `Display` texts are unchanged, as `TIDY.md` item 5 says.
- **Public surface.** Every public item of `gotoes-localstore` matches its approved row: names, signatures, derives, the explicit `Unpin`, the bounds of `Stream`, `FusedStream`, `QueryStart` and `Debug`, and `#[must_use]`. `public-items.txt` lists the twelve root names. The stores' `public-surface.txt` lose only the four `#[expect]` lines, and no item changes.
- **`#[expect]`.** The one `#[expect(clippy::missing_fields_in_debug)]` (`gotoes-localstore/src/stream.rs`) gives a true reason.
- **Founder answers.** `Subscribers::len` and `is_empty` are public and have no caller outside tests. The founder allowed them on 2026-12-31 (`TIDY.md` item 2), so they are not a finding here.

## Findings

1. **`crates/gotoes-memorystore/src/fixture_tests.rs:6-10`, and `MAPPING.md` Area L, the row "both stores' appends ..." (line 403 at 6eef7d0): a statement that is not true.** The header says the shared test files "reach the store only through the crate's public items and the fixture interface below (...), never through a private name". The row says they reach each store "through an explicit fixture ... in place of private names".
   - `crates/gotoes-memorystore/src/append/random_seq_ref_tests.rs:163` calls `Store::with_parts(...)`.
   - In the memory store that is the crate-private `MemoryStore::with_parts` (`crates/gotoes-memorystore/src/store.rs:158`, `pub(crate)`).
   - In `gotoes-sqlite` it is a test-only inherent method that the fixture adds with the same name (`crates/gotoes-sqlite/src/fixture_tests.rs`, `impl<C: Clock> SqliteStore<C> { pub(crate) fn with_parts ... }`).

   So one private name still crosses, which is the kind of crossing finding 163 and option (d) set out to remove. The list is also incomplete: `Store::new` and `Store::with_clock` are public on the memory store but are fixture-provided names on the SQLite store, and the header does not list them. I found these by searching every file the SQLite store includes by `#[path]` for `with_parts`, `crate::store`, `.shared()`, `.write()` and `super::`. `with_parts` is the only private name left.

   Recommendation: add a fixture function, for example `store_with_markers(markers: Arc<...>) -> Store` beside `store_with_marker`, and call it at `random_seq_ref_tests.rs:163`. Then list `Store::new` and `Store::with_clock` in the header as names each fixture must give. Alternatively, keep the call and correct the header and the row to say that `Store::with_parts` is a crate-private constructor that each crate must provide.

2. **`crates/gotoes-localstore/src/lifecycle.rs:37`: a doc comment that says more than the code does.** `EraseExpired::erase_expired` is documented as "One run of the store's erasure of the events expired at `now`". Neither implementation erases the events expired at `now`. Both erase only the events that `EventMetadata::is_erasable(now)` accepts, whose expiry is more than `gotoes::expired_erasure::MARGIN` (5 minutes) before `now`:
   - `crates/gotoes-memorystore/src/erasure.rs`, `erase_expired_at`;
   - `crates/gotoes-sqlite/src/erasure.rs`, `erase_expired_at`.

   An event expired 1 minute before `now` is not erased by that run. Its row in `MAPPING.md` Area L ("one run of its erasure of expired events at `now` (the memory store removes each event `EventMetadata::is_erasable` accepts ...)") and both stores' own docs ("Removes the events that are erasable at `now`") say it correctly.

   Recommendation: "One run of the store's erasure of the events erasable at `now` ([`gotoes::EventMetadata::is_erasable`]): expired more than the margin before it."

No finding changes behaviour or a public item. The verdict is fail because both findings are statements in the slice that are not true.
