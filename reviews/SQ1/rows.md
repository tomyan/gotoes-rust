Commit: 7fd53b6ac73e05def5eeb732805b34fa20cec842
Verdict: fail

Rows-first review of slice SQ1 (founder decision 24): the proposed rows of
`MAPPING.md`, "## Area Q: the SQLite store (`gotoes-sqlite` crate)", "### Store,
constructors and errors (slice SQ1)", as added by `git diff 0142cbf 7fd53b6`.
I checked them against Rust idiom (item 4), and against items 2, 3, 5 and 7
where a row says what an item does. The reference was the memory store's rows
(area M), the `gotoes::query_rules` rows (`Selection`, `ResolvedStart`),
`gotoes::QueryStart` (`crates/gotoes/src/query_start.rs`), founder decisions
94, 96, 97, 104 and 105 (`PLAN.md` section 13), and spike SQ0's report
(`origin/spike-sqlite:docs/research/2026-12-26-sqlite-store.md`). No code was
built and the gate was not run, because no code exists yet.

The shape of the API is sound. These parts follow Rust idiom: `open` and
`open_in_memory` as fallible associated functions with no `Default`; an
`OpenOptions` builder in the manner of `std::fs`, whose `clock` setter changes
the type; `#[non_exhaustive]` on `OpenError`, `Error` and `StartError`; leaving
`#[non_exhaustive]` off `OpenOptions`, with the reason stated (private fields);
`Option<Seq>` for "no stored seed"; and no public `rusqlite` type or
`From<rusqlite::Error>`. The findings below are about what the rows say the
items do, or leave unsaid.

## Findings

1. **Waits with no deadline, and blocking I/O inside futures and polls**
   (rows `SqliteStore`, `start`/`close`, the trait impls, `QueryStream`;
   CLAUDE.md "Every wait has a deadline"; item 5).
   - Every method, every live poll and every erasure run takes the store's one
     lock. The SQLite work runs under that lock with no `await` ("SQLite's work
     is done under the store's lock, without an `await`").
   - `close` "waits for a run in progress, whose wait is for the store's lock,
     held while SQLite runs one statement or transaction".
   - None of these rows gives a deadline, or a reason why none applies.
   - The memory store's rows justify the same wait with no deadline because the
     lock is held only for work in memory: "no input or output, no `await`"
     (area M, `MemoryStore::close` row). That reason does not hold here. On a
     file, a statement or commit does disk I/O (including the sync on commit),
     and its length has no bound.
   - The rows also do not say that this I/O runs on the thread that polls the
     future or stream, so it blocks that Tokio worker for the whole statement.

   Change: state the deadline, or the reason no deadline applies (a founder
   decision if it is "none"). State that the futures and polls block the
   polling thread for SQLite's I/O, or move the work off it (for example
   `spawn_blocking`; that would also change the claim that "each method's
   future completes the first time it is polled").

2. **The live stream's wake-up is not stated** (row `QueryStream`; item 7).
   - The row says "a live stream holds a position and reads the next selected
     row after it at each poll". It does not say what wakes a stream that found
     no row and returned `Pending`.
   - On the memory store, the private `subscription` row (area M) says this: an
     append wakes each registered stream whose selection accepts an appended
     event, and dropping the stream removes its registration.
   - "The memory store's `QueryStream`, with the same items, ends, refusals and
     starts" does not cover the wake-up.
   - The spike found that the suites' polling with deadlines hides a missing
     wake-up (report, line 97). So the row is the only place where this
     behaviour is pinned down.

   Change: state that an append through any handle (clone) of this store wakes
   each registered live stream whose selection accepts one of its events, under
   the lock after the commit. State that dropping the stream deregisters it.
   State that appends through another `SqliteStore` on the same file, or
   through another process, do not wake it.

3. **A start that fails to resolve, against `QueryStart`'s contract** (row
   `QueryStream`; items 2 and 7).
   - `QueryStart::start_after` (`crates/gotoes/src/query_start.rs:56-62`)
     separates a refused stream's refusal from "the error of a failure while
     resolving the start, after which a later call or poll tries again".
   - The row makes a historical read that fails when the future completes "refused with
     `Error::Storage` on every poll". That turns a failed resolve (for example
     the backward read of a `LatestN` window, or the counter read for `Now`)
     into a permanent refusal. The trait says a later call or poll tries again.
   - For a live stream, the row covers a failed read after the position is
     fixed ("its next poll reads again from the same position"). It says
     nothing about a live query whose position could not be fixed when the
     future completed: there is no "same position" to read from again.

   Change: either try the resolution again at the next poll or `start_after`
   call, as the trait says, or state in the row why a failed resolution is a
   refusal here and get that agreed, since it narrows the trait's contract.
   Say what a live query does when its start cannot be resolved.

4. **"Start after S" is true only before the first append** (row
   `seeded_after`; item 7).
   - The row says "a `Now` start, and a `LatestN` start that selects no event,
     start after S (`QueryStart::start_after` gives S)".
   - Under `ResolvedStart` (MAPPING.md, the `query_rules` row) and decision 94,
     both starts give `highest`: the highest sequence the store has given,
     which is the counter. That is S only until the store's first append. On a
     seeded store with its own events S+1 to S+10, `Now` starts after S+10.
   - As written, the row states a different rule from the one the shared code
     applies.

   Change: say that the counter, and so the `highest` passed to
   `ResolvedStart::new`, is `Some(S)` on a new seeded database. Then these
   starts report the highest sequence given, which is S until the first append.

5. **Behaviour the rows settle that no decision settles** (row `seeded_after`,
   row `OpenError`; item 2).

   (a) Reads that start at or below S.
   - Decision 97 says only that 1 to S are "before this store ... not as not
     yet written", and that "forks themselves are built later".
   - Spike SQ0 (report, line 172) left two options open for a query that
     starts at or below S: refuse it with an error that names the source and S,
     or serve a read across the source and the fork.
   - The row picks a third rule: such reads are served from the store's own
     events with no sign that history is missing, by treating 1 to S as erased
     sequences.
   - This rule is consistent with the existing contract for an assigned
     sequence whose event is gone (`event_by_seq` gives `EventNotFound`,
     `wait_for_sequence` gives `Ok`, `at_least` is not refused, `AfterSeq(s)`
     starts after `s`). I think it is the smallest rule that fits.
   - But the row presents it as following from decision 97, which leaves it
     open. Once forks exist it fixes what a reader at or below S sees.

   (b) The reopen policy.
   - A different stored seed is refused. A database created without a seed is
     refused when a seed is given ("none counts as not S"). Any database is
     accepted when no seed is given.
   - None of this is in decision 97 or any other decision.

   Change: mark both in the rows as proposals for the founder, and name the
   spike's alternatives in (a), so that approving the rows decides them
   knowingly.

6. **What counts as "a new database", and a database this store did not
   write** (rows `SqliteStore`, `seeded_after`, `OpenError`; items 5 and 7).
   - `open` "creat[es] it when it does not exist". The seed applies to "a new
     database" and is checked on "a database created before". The rows do not
     say how the store tells these apart.
   - Unclear cases: a file that exists but is empty; a SQLite database with no
     tables of this store; a database with this store's tables but no counter
     row; a database whose `events` table another program wrote with other
     columns.
   - Until SQ3's schema version, the rows do not say whether `open` refuses any
     of these. If it accepts them, the failure surfaces later as
     `Error::Storage` on the first statement, which is input accepted without
     being recognised.

   Change: state the rule. For example: the open creates the tables when they
   are absent and applies the seed in the same transaction; an existing empty
   file counts as new. Also state what `open` does with tables it did not
   create, or with a missing counter row (refused with `OpenError::Storage`,
   or a named variant), and that SQ3 replaces this check with the schema
   version.

7. **"Does not support" a second writer: the outcome is not stated** (row
   `SqliteStore`; item 7).
   - The row says the store "does not support another process, or another
     `SqliteStore`, writing the same file at the same time". It does not say
     what happens if one does.
   - Opening the same path twice in one process is an easy mistake, so the
     outcome should be stated.
   - With no `busy_timeout` until SQ3, a statement that meets the other
     connection's lock fails at once (`SQLITE_BUSY`, here `Error::Storage`).
     Live streams are not woken by the other handle's appends (see finding 2).
   - Sequences stay unique only if the append reads and moves the counter
     inside one write transaction.

   Change: state these outcomes. State that the append's transaction takes the
   write lock before it reads the counter (or why a deferred transaction is
   still safe).

8. **`SeedMismatch` text does not say what it means** (row `OpenError`;
   item 7).
   - The proposed text is `sqlite: the database was created after sequence
     {stored or "none"}, not after {seed}`. "Created after sequence 5" reads as
     a time, and "created after sequence none" is not a sentence.
   - The text is public behaviour.

   Change: use a text that says what was compared. For example `sqlite: the
   database is seeded after sequence {stored}, not after {seed}`, and for
   `None`, `sqlite: the database has no seed; asked for a seed after
   {seed}`.

## Not findings

- `gotoes_sqlite::SqliteStore` repeats "sqlite" from the crate name. The memory
  store's approved `gotoes_memorystore::MemoryStore` is the precedent, and a
  server that names several stores side by side needs the distinct names.
- `OpenOptions` derives `Debug` with a bound on `C`, while `SqliteStore`'s
  `Debug` has none. That is consistent with what each type holds.
- A seed of `i64::MAX` makes the first append fail with `SequencesExhausted`,
  as the `Error` row says. `Seq` cannot exceed `i64::MAX`.
