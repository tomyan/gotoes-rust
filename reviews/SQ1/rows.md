Commit: 39ecd85ac9d51dce8e55cff9265f71fbb88a0e96
Verdict: fail

Confirm pass of the rows-first review of slice SQ1 (founder decision 24). I
checked the rows of `MAPPING.md`, "### Store, constructors and errors (slice
SQ1)", at 39ecd85 against the eight findings of the first round (at 7fd53b6).
I also looked for new problems in what changed (`git diff 7fd53b6 39ecd85 --
MAPPING.md`). As the coordinator directed, a rule that is marked as the lead's
proposal for the founder, and stated plainly, counts as answered here. No code
exists, so nothing was built or run.

## Earlier findings

1. **Waits with no deadline, and blocking I/O: answered.**
   - The `SqliteStore` row now says that the store's work runs on the thread
     that polls, and that SQLite's disk I/O blocks that thread.
   - It says that a wait for the lock has no deadline, and gives the reason
     (one statement or transaction, no network, no `await` while the lock is
     held). This is marked as the lead's proposal for the founder.
   - A remark for the founder, not a finding: "on a local database" is part of
     the reason, but `open` takes any path, and nothing stops a path on a
     network filesystem. The founder should weigh that when deciding the
     proposal.

2. **Live-stream wake-up not stated: resolved.**
   - The `QueryStream` row says that an append through any handle (clone) of
     the store wakes each waiting stream whose selection accepts the appended
     event, and that dropping a stream removes its registration.
   - The `SqliteStore` row says that another writer's appends wake no stream.

3. **A failed start against `QueryStart`'s contract: resolved for the start;
   a new gap follows from the change (new finding A).**
   - A query whose start fails to resolve is now held unresolved. Each poll or
     `QueryStart` call tries again and yields `Err(Error::Storage)` while the
     reads fail. This matches `crates/gotoes/src/query_start.rs:56-62`.
   - The live stream's start is fixed when the future completes, or at the
     first resolution that succeeds.

4. **"Start after S" true only before the first append: resolved.**
   - The row now says that a `Now` start, and a `LatestN` start that selects
     nothing, start after the highest sequence given (decision 94), which is S
     until the store's first append.

5. **Rules no founder decision settles: answered.**
   - The rule for reads at or below S (served from the store's own events,
     neither refused nor read from the source) is stated plainly. The spike's
     alternatives are named, and it is marked as the lead's proposal for the
     founder.
   - The reopen rule is stated plainly and marked the same way.

6. **What counts as a new database, and a database this store did not write:
   partly resolved; two statements are still not true as written (new
   findings B and C).**
   - The row now defines a new database as one with no counter row. It says
     that `open` creates the missing tables and the counter row, and leaves
     the rows already there alone.
   - It says that a database with this store's table names and columns is
     taken as this store's.

7. **Outcome of a second writer not stated: resolved.**
   - The `SqliteStore` row now says that, until SQ3's `busy_timeout`, a
     statement that meets the other writer's lock fails at once with
     `Error::Storage` (`OpenError::Storage` while opening).
   - It says that an append takes `BEGIN IMMEDIATE` before it reads the
     counter, so sequences stay unique and gap-free.
   - It says that the other writer's appends wake no stream of this store.

8. **`SeedMismatch` message unclear: resolved.**
   - The texts are now `sqlite: the database's sequences start after
     {stored}, not after {seed}` and `sqlite: the database was created without
     a seed, not seeded after {seed}`. Each says what was compared.

## New findings

A. **A historical read whose events cannot be read is no longer described**
   (row `QueryStream`; items 5 and 7).
   - The first-round row said: "Where a read fails, a historical query is
     refused with `Error::Storage` on every poll". 39ecd85 removed that
     sentence.
   - What replaced it covers only "the reads that resolve a query's start".
   - A historical query reads its events when its future completes. For
     example, a `Beginning` or `AfterSeq` read, whose start needs no read at
     all, can fail on the read of the events themselves, or on a stored row it
     cannot decode. No row now says what that stream does. Whether reading the
     events counts as "resolving the start" is not stated.

   Change: say that the historical read of the events is treated as the start
   is: held unresolved, and read again at each poll or `QueryStart` call, with
   `Err(Error::Storage)` while the read fails. Or say that it is refused on
   every poll. Name which.

B. **"A new database is one with no counter row" contradicts "never given
   again"** (rows `seeded_after` and the trait impls; item 7).
   - Under the `seeded_after` row, a database that holds this store's events
     table with rows, but no counter row, counts as new. `open` then creates a
     counter row starting at S, or at 0, and "leaves alone the rows already
     there".
   - The next append then gives sequences at or below the stored events'.
     That contradicts the impl row ("sequences ... are never given again").
     Depending on the table's key, it gives either `Error::Storage` on every
     append or duplicate sequences.
   - Such a database arises if the tables and the counter row are not created
     in one transaction and the open is cut off between them, or if the file
     was damaged or edited. The rows do not say that the creation is one
     transaction.

   Change: state that `open` creates the tables and the counter row (with its
   seed) in one transaction. State that a database whose events table has rows
   but which has no counter row is refused at `open` (`OpenError::Storage`, or
   a named variant). Do not treat it as new.

C. **The refusal of a database with other columns is stated wider than the
   check** (row `seeded_after`; items 5 and 7).
   - The row says: "a database whose tables have this store's names but other
     columns is refused at `open` with `OpenError::Storage`, when the
     statements that read the counter and its seed fail".
   - Those statements read only the counter table. A database whose counter
     table matches but whose events table has other columns passes `open`, and
     then fails later as `Error::Storage` on the first append or read.
   - So "is refused at `open`" is not true of that database. If the sentence
     is read as a condition ("refused when those statements fail"), the
     remaining case is input accepted without being recognised, and the row
     does not say so.

   Change: either check every table of the store at `open` (for example by
   preparing each statement the store runs, or by reading `PRAGMA
   table_info`), so that the sentence holds for every table, or narrow the
   sentence to the counter table. In the second case, state that a database
   whose events table differs is accepted by `open` and fails on its first
   read or append with `Error::Storage` until SQ3's schema version.

## Not findings

- The note "a caller on a Tokio runtime that wants them off its workers runs
  them in `spawn_blocking`" is advice to callers. It is true for a single
  future driven by a blocking executor inside the closure. It is awkward for a
  live stream polled by a server route, but it promises nothing the store
  does.
- The rows not changed in 39ecd85 (`OpenOptions`, `Error`, `StartError`,
  `start`/`close`, the trait impls, the dependency) still match the first
  round's assessment.
