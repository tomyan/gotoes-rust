Commit: 24faa4995769a34badb02cdfb99d4a569c34eddf
Verdict: fail

This is the confirm pass of the rows-first review of slice DO2 (founder
decision 24). It covers the rows of `MAPPING.md` at 24faa49: Area O, and Area
Q's `seeded_after` and `OpenError` rows. I read them against my 20 findings at
e407f633 (`git diff e407f633 24faa499 -- MAPPING.md`) and looked for new
problems in the text that changed. No code exists yet, so nothing was built or
run.

Eighteen of the twenty findings are resolved. Finding 3 is resolved except for
one sentence that is not true as written (A below). Finding 4 is resolved
except that the new health report names no `HealthCondition` (B below). A and B
both bear on public behaviour or on whether a statement is true, so the verdict
is fail. Each one is a small edit to a row.

## Earlier findings

1. **`SEQ_LIMIT` as a `Seq` constant: resolved.** It is now
   `SEQ_LIMIT: i64 = 9_007_199_254_740_991`. The row gives the reason: `Seq`
   has no `const` constructor, and no row is added to `gotoes` for one.
2. **Order of refusals and large bound sequences: resolved.**
   - The `Error` row states the order of an append's refusals. It names the one
     departure from the SQLite store's order, and the order against
     `EventTooLarge`, both for the founder.
   - Sequences above `SEQ_LIMIT` are bound as text. I checked the shared SQL:
     each bound sequence is compared directly with `seq`, for example
     `seq > ?`, `seq <= ?` and `WHERE seq = ?1`
     (`crates/gotoes-sqlite/src/sql/select.rs:141-145`,
     `sql/read.rs:61`, `sql.rs:107`).
   - `seq` is `INTEGER PRIMARY KEY`, so SQLite applies integer affinity to a
     text operand before it compares. The comparison is then exact, as the row
     says.
3. **The alarm overwriting the application's: resolved, apart from A.** The
   store now only moves the alarm earlier (it reads it with `get_alarm` first)
   and never deletes it. An idle object is woken at most once more. See A for
   the one sentence that still overclaims.
4. **A committed append returning `Err`: resolved, apart from B.**
   - A committed append is now `Ok`, and a refused alarm is reported through
     `health`.
   - A failed erasure moves the alarm to one `INTERVAL` from now, only earlier.
   - `run_alarm` may be called at any time.
   - Both failure rules are marked for the founder.
5. **Overflow near the end of `OffsetDateTime`'s range: resolved.** The row
   uses checked arithmetic, and such an event gives no alarm time.
6. **The getter-like name: resolved.** The method is now `run_alarm`.
7. **The schema version: resolved.**
   - Each version state is now stated: no row, 1, above 1, below 1, and not an
     integer. A second row cannot exist, because its key is checked.
   - Every refusal rolls the open back, `SeedMismatch` and `SeedOutOfRange`
     included.
   - Area Q's `seeded_after` row ("an index and, from slice DO2, the schema
     version, and nothing else") and its `OpenError` row are corrected.
   - The change to the SQLite store's open is sent to the founder, citing
     decision 111.
8. **Table names shared with the application: resolved.** This crate's tables
   are now `gotoes_*`, with the names supplied by each crate's `table!` macro.
   The application must not use these names. The names are marked for the
   founder.
9. **Variants never returned, and `live_only`: resolved.**
   - The `Error` row now names the three variants this store never returns,
     and says why they stay.
   - `live_only` is kept. The reason given holds: the shared code checks the
     lifecycle under both stores' lock order. Skipping the check for this
     store alone would add a branch to the shared code that the native tests
     cannot reach. I no longer object to it.
10. **`WorkersClock::sleep` finishing early: resolved.** The clock's future is
    now `WorkersSleep`, which rounds the duration up to a whole millisecond and
    waits in steps of at most `i32::MAX` ms.
11. **`worker` types in the public API: resolved.** The crate row now says that
    an application depends on the same `worker` 0.10 line and that a `worker`
    upgrade is breaking. `Sleep` is now the crate's own type.
12. **The native `SendWrapper` argument: resolved.** The row now says that no
    `Storage` can exist natively.
13. **`public-surface` and the mutation gate: resolved.** The note states the
    line recorded in `public-surface.txt`. For the mutation gate it states a
    conditional fix, made in a `factory:` commit and shown by a trial run.
14. **`SeedOutOfRange`: resolved.** The reason is now that such a seed cannot
    be held exactly in a JavaScript number. The `limit` field is gone. A seed
    equal to `SEQ_LIMIT` is accepted, as the SQLite store accepts `i64::MAX`.
15. **The size model: resolved.** It is marked unverified until the Miniflare
    slice. A row that SQLite refuses after it passed the check is `Storage`.
16. **Direct dependencies on `js-sys` and `wasm-bindgen`: resolved.** They are
    reached through `worker`'s re-exports, and neither is a direct dependency.
17. **Exceptions that are not caught: resolved.** The binding now reaches the
    storage through calls that catch (`Reflect::get`, `Function::apply`,
    `try_iter`). An object that is not SQLite-backed is refused with
    `OpenError::Storage`.
18. **The resume rule: resolved.** It now covers a stream that has given no
    event yet (`start_after`, or the original start when that was `None`), and
    a query with a `limit`.
19. **The repeated crate name: deferred.** It is left to the whole-API idiom
    review, which the row records. I accept that.
20. **A second `open` on the same storage: resolved.** The row says what it
    does, and that the docs say so.

## Findings at 24faa49

A. **The alarm's ordering claim is wider than the platform guarantees.** (The
   `run_alarm` row.)
   - The row says: "a Durable Object's input gate keeps other events out while
     a storage call is awaited, so no other call of the store runs between
     them".
   - The input gate keeps out new events, meaning requests, alarms and
     WebSocket messages, from other callers.
   - It does not stop futures inside the same event from running between the
     read and the set. For example, an application that `join!`s two appends,
     or polls a live stream while an append awaits its alarm.
   - Within one event, another call of the store can therefore run between
     `get_alarm` and `set_alarm`.
   - The outcome is probably still correct. Each call computes the earliest
     time over every stored event and only moves the alarm earlier, and
     storage calls are carried out in the order they are made. That is not the
     argument the row makes, though.
   - Fix: state the guarantee as it is, as follows:
     - other events are kept out;
     - calls within one event may interleave;
     - such interleaving leaves the alarm at the earliest time, because each
       call computes the time over all stored events and storage calls are
       carried out in the order they are made.
     If that last argument is not meant to be relied on, state the rule that
     replaces it.

B. **The new health report names no condition.** (Trait impls row.)
   - The row says that after an append whose alarm the storage refused,
     `health` is "`Degraded` with the reason
     `the erasure alarm could not be set: {detail}`".
   - A `gotoes::HealthReason` needs a `HealthCondition`
     (`crates/gotoes/src/health.rs`, `HealthReason::new(condition, since, detail)`).
   - The existing conditions are Go's names. None of them fits a refused alarm:
     - `ErasureOverdue` means "the store's erasure runs fail, and the oldest
       row due for erasure has been due for over an hour", which a refused
       alarm is not.
     - The others are about readers, endpoints or the lifecycle.
   - The row names no condition. The only options are to bend an existing
     condition's meaning, or to add a variant to `gotoes::HealthCondition`.
     That enum mirrors Go's condition strings, and a new variant is a public
     item with no row.
   - Separately, "until the store next sets the alarm (a later such append, or
     `run_alarm`)" does not cover a later call that reads an earlier alarm and
     so sets nothing.
   - Fix:
     - Name the condition. Either use `ErasureOverdue`, with its meaning
       widened in a `gotoes` row, or add a `gotoes::HealthCondition` row for a
       new variant. Because Go has no such condition, a new variant is for the
       founder.
     - Say the report clears at the next reading and setting that succeeds,
       whether or not that call sets the alarm.

## Note for the built review

The Area O introduction and the `EVENT_SIZE_LIMIT` row cite `TIDY.md`
("2026-12-31, slice DO2"). That section does not exist at 24faa49: only
`MAPPING.md` and this file changed. The slice must add it, and the built
review will check that it is there.
