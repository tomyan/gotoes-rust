Commit: e407f633c02d92d7447b889239491b6279daa3af
Verdict: fail

Rows-first review of slice DO2 (founder decision 24). Scope: the rows in
`git diff 51cd00f0 e407f633 -- MAPPING.md`, which are the new "Area O" section
and the changed sentence in Area Q's `seeded_after` row. No code exists yet, so
nothing was built or run. I read these alongside `PLAN.md` section 13
(decisions 95 to 112), Area L on `origin/slice-LS1`, Area Q and the `gotoes`
sources on main (51cd00f0), slice DO1's workers-rs report, and the source of
`worker` 0.10.0 and `worker-sys` 0.10.0 in the cargo registry.

Findings 1 to 10 change behaviour, public API or whether a statement is true,
so the verdict is fail. Findings 11 to 20 are smaller, but each one still makes
a row wrong or incomplete.

## Findings

1. **`SEQ_LIMIT: Seq` cannot be written as a constant.** (The `EVENT_SIZE_LIMIT`
   / `SEQ_LIMIT` row.)
   - `gotoes::Seq` is `pub struct Seq(i64)` with a private field
     (`crates/gotoes/src/seq.rs:39`).
   - Its only constructors are `TryFrom<i64>` and `FromStr`, and neither is
     `const`. `get` is the only `const fn` it has.
   - So no other crate can write `pub const SEQ_LIMIT: Seq`, and `static` fails
     for the same reason.
   - The row adds no `gotoes` item that would make it possible.
   - Fix, either of:
     - add a row to `gotoes` for a const constructor, such as
       `Seq::new(i64) -> Option<Seq>` as a `const fn`, and define
       `SEQ_LIMIT` with a `const` `match`; or
     - make the constant an `i64` and say so in the row. `OpenError::SeedOutOfRange`'s
       `limit: Seq` and the `SequencesExhausted` text follow from whichever is chosen.

2. **Where `SEQ_LIMIT` is checked in an append, and how reads handle sequences
   above it, is not stated.** (Trait impls row, `Error` row.)
   - Area L's `accept_batch` gives `Error::SequencesExhausted` only past
     `i64::MAX`. It checks event by event, and for each event it checks the
     sequence before `PatchedData` and before any later event's rules.
   - This store wants the refusal at `SEQ_LIMIT`, but no row says where that
     check sits:
     - A check after `accept_batch` returns reports a later event's conflict or
       `PatchedData` in place of an earlier event's `SequencesExhausted`.
     - A check before `accept_batch` reports `SequencesExhausted` ahead of an
       earlier event's `Prepare`.
   - Either way the refusal order differs from the SQLite store's, and the
     `Error` row claims "every variant ... keeps its meaning". The order against
     `EventTooLarge` is not stated either.
   - Reads bind `Seq` parameters (`AfterSeq`, `to_seq`, `at_least`,
     `event_by_seq`) as integers. workers-rs sends those as `f64`, and values
     above 2^53 − 1 are rounded silently (`worker/src/sql.rs` 106-134).
   - Fix:
     - Either add a limit to `accept_batch` (an Area L row change; that
       function already takes five arguments, the gate's limit), or state the
       order this store gives and record it as a departure.
     - State that reads clamp a `Seq` above `SEQ_LIMIT` in Rust before binding
       it, and say what each read then returns.

3. **The store overwrites or deletes an alarm the application set itself,
   which contradicts the row's own advice.** (The `alarm` row, trait impls row.)
   - The row tells an application that needs the alarm too to call `alarm` and
     "then set its own time, keeping the earlier".
   - But after every append that holds an erasure time, the store calls
     `set_alarm` with its own earliest time. That replaces an earlier time the
     application set, so the application's work is delayed.
   - `alarm()` also deletes the alarm when no event has an expiry. Called
     outside the handler (finding 4 needs that), it removes the application's
     alarm.
   - Separately, no row says that the next time must be read in the same
     synchronous step that issues `setAlarm`/`deleteAlarm`, with no `await`
     between them. Without that, a stale time from an earlier call can overwrite
     a newer one.
   - Fix:
     - On append, read the alarm (`Storage::get_alarm`) and move it only
       earlier. In `alarm()`, delete only when the alarm is not earlier than the
       store's own last time, or else state plainly that the store owns the
       object's alarm and the application must not set one.
     - State the no-`await` ordering rule.
     - Which of these to choose is a behaviour no decision settles (decision
       101 says only "an erasure alarm it can call"), so it goes to the founder.

4. **An append that committed its events but could not set the alarm returns
   `Err`. That settles a behaviour the decisions leave open.** (The `Error`
   row's `Alarm` variant, the `alarm` row.)
   - Everywhere else in the store contract, an `Err` from an append means
     nothing was stored. Here the events are stored and committed and the
     caller still gets `Error::Alarm`.
   - A retry of the same batch is then refused (`EventAlreadyExists`), and it
     does not set the alarm.
   - The rows say "the next `alarm` call ... sets the alarm again". But `alarm`
     is described as called from the alarm handler, and no handler runs when no
     alarm is set. Until another append with an erasure time comes, the expired
     events are never erased.
   - The same gap follows an erasure that fails in `alarm()` (`Error::Storage`,
     rolled back): Cloudflare retries a failing handler a limited number of
     times, and then the alarm is gone.
   - Decisions 99 and 100 say nothing of either case.
   - Fix:
     - Bring these to the founder: committed-but-`Err` against `Ok` with the
       failure reported some other way (for example through health); and
       whether `alarm()` re-arms the alarm when its erasure fails.
     - State in the `alarm` row that the application may call `alarm` at any
       time, outside the handler too, to re-arm it.

5. **An expiry near the end of `OffsetDateTime`'s range is not covered.** (The
   `alarm` row.)
   - "the earliest expiry ... plus `expired_erasure::MARGIN`, rounded up to the
     next whole millisecond" overflows for an expiry within five minutes of
     `OffsetDateTime`'s maximum.
   - `+` panics there, and the `Option<OffsetDateTime>` the method returns
     cannot hold the result.
   - Such an expiry can be appended: every value `EventMetadata` holds has a
     stored form (Area Q).
   - Fix: say what happens in that case, for example use checked arithmetic and
     set no alarm for an event that cannot become erasable within the range.
     Say whether `alarm` then returns `None`.

6. **`DurableObjectStore::alarm` is named like a getter.** (The `alarm` row.)
   - Under Rust's naming convention (getters have no `get_` prefix),
     `store.alarm()` reads as "return the store's alarm".
   - In fact it erases expired events and sets or deletes the object's alarm.
   - Fix: name it for what it does, for example `run_alarm`, `on_alarm` or
     `erase_expired`. The docs keep the instruction to call it from `alarm()`.

7. **The schema version: a stale sentence, cases left unstated, and a change
   to approved SQLite text.** (Area Q `seeded_after` row, Area O "Schema
   version" note, Area Q `OpenError` row.)
   - Stale sentence: the changed row still says earlier on "(so an open of a
     database made before can add an index, and nothing else)". With this
     change, an open of such a database also creates `schema_version` and
     writes 1 into it, so that statement is now false.
   - Unstated cases: the rows refuse a version "above 1" and write 1 where
     there is "none". They do not say what happens for:
     - a `schema_version` table with no row;
     - more than one row;
     - a version of 0 or below;
     - a value that is not an integer.
     Each of these is input accepted without being recognised.
   - The rows do not say that a `SeedMismatch` refusal also rolls back the
     version row written in the same transaction. The text says only "nothing
     is changed".
   - Stale `OpenError` row: Area Q's `OpenError` row (not changed) still says
     "SQ3's schema version will add a variant" and "a reason enum ... is left
     for slice SQ3, which adds the schema's version and its refusal". This slice
     brings the version forward as `Storage` text instead.
   - The founder approved SQ2's text "keeping the store's own open and storage
     reasons as `Storage` text until SQ3" (decision 111). This moves an SQ3 item
     into DO2 and changes the open of the SQLite store that was approved.
   - Fix:
     - Correct both Area Q sentences.
     - State the refusal for each unrecognised version state (`OpenError::Storage`
       with a text for each).
     - State the rollback on `SeedMismatch`.
     - Bring the change to the SQLite store's open to the founder, or record
       under decision 112 why it does not depart from an approved row.

8. **The store's table names are shared with the application's own tables.**
   (The `DurableObjectStore` row, the "How the SQL is shared" note.)
   - Under decision 101 the store lives inside the application's own Durable
     Object, whose SQLite database also holds the application's tables.
   - The shared SQL uses the generic names `events`, `sequence_counter` and now
     `schema_version`.
   - The open's rule then takes an application table as the store's: "one that
     has them all, with other columns or tables beside, is taken as this
     store's". The rule also uses `CREATE TABLE IF NOT EXISTS`.
   - The "Schema version" note carries preview data forward, so whatever names
     `preview-1` writes are fixed from then on.
   - No decision settles this.
   - Fix: decide the names before the preview ships, for example a `gotoes_`
     prefix on this store's tables, with the shared SQL taking the names from
     each crate. Or state that the application must not use these names. Bring
     it to the founder as a behaviour left open.

9. **`Error` variants this store never returns, and a public item that exists
   only to keep them.** (The `Error` row; the `Lifecycle::live_only` row.)
   - The store has no `start` or `close` and never calls
     `Subscribers::close_all`.
   - So `StoreNotStarted`, `StoreClosed` and `StreamClosed` can never be
     returned, yet `Error` carries "every variant of `gotoes_sqlite::Error`".
   - `Lifecycle::live_only()` is a new public item of `gotoes-localstore`. Its
     only use is to hold a lifecycle whose `ensure_live` is always `Ok`. Its row
     says "`close` works on it as on any", but nothing here calls `close`.
   - The store can skip `ensure_live`, because the lifecycle check is the
     store's, not `QueryStream::live`'s (Area L). Then `live_only` is not needed.
   - Fix:
     - Drop the `live_only` row.
     - In the `Error` row, state which variants this store never returns and
       why they stay (Area L's `Error` is exhaustive, and the shared conversion
       has one arm for each variant), or drop them and say how the conversion
       handles them.

10. **`WorkersClock::sleep` can complete before its duration has passed.** (The
    `WorkersClock` row.)
    - `worker::Delay` passes `this.inner.as_millis() as i32` to `setTimeout`
      (`worker/src/delay.rs`, `poll`).
    - A duration of 2^31 ms or more (about 24.8 days) is truncated and wraps,
      so it fires at an arbitrary, often immediate, time.
    - A duration under a whole millisecond rounds down, so the sleep is ready
      before `duration` has passed. This breaks `Clock::sleep`'s contract, "a
      future that is ready once `duration` has passed"
      (`crates/gotoes/src/clock.rs:49`).
    - `WorkersClock` is public, and an application can use it as its own clock.
    - Fix: state that `sleep` rounds up to whole milliseconds and chains delays
      of at most `i32::MAX` ms, or state that it is limited and how. Then it is
      a crate-own `Sleep` future, not `SendFuture<Delay>` (finding 11).

11. **`worker` types in the public signatures.** (The `DurableObjectStore`,
    `OpenOptions` and `WorkersClock` rows.)
    - `open(storage: worker::Storage)` is necessary.
    - The row should still say that the application must depend on the same
      `worker` 0.10 line, and that a `worker` upgrade is a breaking change of
      this crate. Decision 96 kept rusqlite out of the public API, and this is
      the opposite case.
    - `type Sleep = worker::send::SendFuture<worker::Delay>` adds a second
      `worker` type that nothing needs to be public.
    - Fix: say so in the rows, and make `Sleep` a crate-own future type with its
      own row (needed for finding 10 anyway).

12. **The `SendWrapper` reasoning covers wasm only, but the crate builds
    natively too.** (The `DurableObjectStore` row.)
    - "sound because a Worker runs on one thread" says nothing about the native
      build.
    - In the native build the store is `Send + Sync` through `SendWrapper`'s
      unconditional `unsafe impl`, and `WorkersClock`'s `Sleep` is `Send` while
      holding an `Rc` (`Delay::awoken`).
    - The real argument natively is that no working `worker::Storage` can be
      obtained, and every call into JavaScript panics.
    - Fix: state that argument in the row, or restrict the crate's non-test
      items to `cfg(target_arch = "wasm32")` and state that instead.

13. **The `#[path]` sharing and the gates: two claims are incomplete.** (The
    "How the SQL is shared" note.)
    - `scripts/public-surface` treats a trait as crate-private only when the
      crate's own directory declares it.
    - `Database` is declared under `crates/gotoes-sqlite/src/common/`. So this
      crate's `impl Database for ...` (and any impl of another shared
      crate-private trait) is recorded in `gotoes-durableobject`'s
      `public-surface.txt` as public surface. The note says only that the
      shared files must hold no `pub` item.
    - The mutation gate runs `cargo mutants --workspace` with no
      `test_workspace` setting (`.cargo/mutants.toml`).
    - cargo-mutants walks each package's module tree, so it can reach the shared
      files a second time through this crate's `#[path]`. Mutants found that way
      would be tested against this crate's tests, which do not exercise the
      shared code, and reported as missed.
    - The note asserts that "the mutation gate covers it" through
      `gotoes-sqlite` without saying how the second path is handled.
    - Fix: state how each gate treats the shared files: an explicit exclusion,
      or `test_workspace`, recorded in `FACTORY.md` if it changes `scripts/`.
      Have the slice show it with a trial run.

14. **`SeedOutOfRange`'s reason is not the real one.** (The `OpenOptions` and
    `OpenError` rows.)
    - The rows refuse a seed "above `SEQ_LIMIT`" because "the store could give
      no sequence after it".
    - A seed equal to `SEQ_LIMIT` cannot give a sequence after it either, and it
      is accepted. The SQLite store likewise accepts a seed of `i64::MAX`.
    - The real reason is that a seed above 2^53 − 1 cannot be stored or bound
      exactly (finding 2).
    - Fix: give that reason.
    - Also, `limit` is always `SEQ_LIMIT`, and the same holds for
      `EventTooLarge.limit` and `EVENT_SIZE_LIMIT`. Say why the constant is
      carried in each value, for example so that `Display` reads from the
      fields, or drop the field.

15. **The size model of `EVENT_SIZE_LIMIT` has not been checked against
    workerd.** (The `EVENT_SIZE_LIMIT` row.)
    - The counted size is the sum of the text bytes plus 8 for each integer
      column.
    - SQLite's record also carries a header, and the UNIQUE index stores the
      five key texts again as a record of its own.
    - Whether Cloudflare's "row size" is measured on the record, and whether
      8 MB is 10^6- or 2^20-based (the row names the second question), decides
      whether an event just under 8,000,000 bytes is stored or refused with
      `Error::Storage` instead of `EventTooLarge`.
    - Fix: say that the model is unverified until the Miniflare slice, with a
      `TIDY.md` item, and what the store returns when SQLite refuses a row that
      passed the check.

16. **The dependencies `js-sys` and `wasm-bindgen` duplicate what `worker`
    re-exports.** (The crate row, the new dependencies row.)
    - `worker` re-exports both (`worker::js_sys`, `worker::wasm_bindgen`,
      `worker/src/lib.rs` 173 and 176).
    - The alarm's `Date` needs only `worker::ScheduledTime::new(js_sys::Date)`.
    - Note for the implementer: `ScheduledTime: From<i64>` is an offset from
      now, not a timestamp (`worker/src/durable.rs`, `ScheduledTime`), so the
      `Date` form is the right one.
    - Decision 107 approves both crates, so this is not a breach. It is still a
      claim ("to make the JavaScript `Date`") that does not need the
      dependencies.
    - Fix: use the re-exports and drop the two direct dependencies, or say why
      direct dependencies are wanted.

17. **A failure while opening may not reach `OpenError::Storage`.** (The
    `DurableObjectStore` and `OpenError` rows.)
    - `worker_sys::DurableObjectStorage::sql` is a getter with no `catch`
      (`worker-sys/src/types/durable_object/storage.rs` 98-99).
    - On an object that is not SQLite-backed, a JavaScript exception there
      passes through the Rust frames instead of becoming `Err`.
    - DO1's report (point 2) found the same for `SqlCursor::one`, `next` and
      `to_array`.
    - The `OpenError` row states that `Storage` carries "the text of the
      JavaScript exception the storage threw".
    - Fix: state that the binding reads rows only through `raw()` (or a binding
      of its own with `catch`). State what `open` does on an object that is not
      SQLite-backed, or reach `sql` through a catching binding.

18. **The resume rule after hibernation is not complete.** (The trait impls
    row.)
    - "each stream with `Start::AfterSeq(saved)` ... where `saved` is the last
      sequence the client was given, which reproduces the stream" does not
      reproduce a stream that has given the client no event yet. For that case
      the start is the stream's `QueryStart` `start_after`.
    - It also does not reproduce a stream with a `limit`, whose remaining count
      must be reduced.
    - Fix: state both cases.

19. **The name repeats the crate's.** (The `DurableObjectStore` row.)
    - `gotoes_durableobject::DurableObjectStore` repeats its crate's name.
    - It matches `gotoes_sqlite::SqliteStore` and
      `gotoes_memorystore::MemoryStore`, both approved.
    - Not counted against this slice alone, but the whole-API idiom review
      (decision 16) should settle it for all three, for example `Store`.

20. **A second `open` on the same storage.** (The `DurableObjectStore` row.)
    - "Each object is one store" does not say what a second `open` on the same
      `Storage` does.
    - It makes a second store with its own `Subscribers`, so an append through
      one does not wake live streams of the other.
    - Fix: state it, so that an application keeps one store per object and
      shares it by `Clone`.

## Checked and agreeing

- Decision 97: the seed rules are the SQLite store's.
- Decision 99: the alarm time is the earliest expiry plus the margin, and an
  object with nothing due is not woken.
- Decision 100: the refusal names the position, size and limit, and nothing of
  the batch is stored.
- Decision 101: a constructor from the object's storage, and an alarm entry
  point.
- Decision 107: `worker::send::SendWrapper` is chosen and `send_wrapper` is not
  added.
- Decision 108: the store uses `gotoes-localstore`.
- Decision 109: erasure uses `is_erasable`. "Rounded up to the next whole
  millisecond after it" agrees with `is_erasable`'s strict `<`
  (`crates/gotoes/src/event.rs:148-154`).
- `#[non_exhaustive]` is on both error types. `OpenOptions` has private fields
  and so needs none, as in Area Q. `WorkersClock` is exhaustive, with its
  reason stated.
- `open` takes `worker::Storage` by value, which is right: it is not `Clone`,
  and the store keeps it.
