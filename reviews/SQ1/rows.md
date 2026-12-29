Commit: 292182efe7daa1249aeaa8ccc13fa48e3e76932a
Verdict: pass

Third pass of the rows-first review of slice SQ1 (founder decision 24). I
checked the rows of `MAPPING.md`, "### Store, constructors and errors (slice
SQ1)", at 292182e against findings A, B and C of the second round (at 39ecd85),
and looked for new problems in what changed (`git diff 39ecd85 292182e --
MAPPING.md`). Only the `seeded_after` and `QueryStream` rows changed. No code
exists, so nothing was built or run.

Findings 1 to 8 of the first round were closed at 39ecd85: 2, 4, 7 and 8
resolved, 1 and 5 answered as the lead's proposals for the founder, and 3 and 6
completed by A, B and C below. The rows that hold them did not change since.
The remark under finding 1 still stands for the founder: "on a local database"
is part of the reason the lock wait has no deadline, but `open` accepts any
path.

## Findings of the second round

A. **A historical read whose events cannot be read: resolved.**
   - The `QueryStream` row now covers every read a query makes when its future
     completes: "those that resolve its start, and a historical query's reads
     of its events".
   - A failed read leaves the query unresolved, and each poll or `QueryStart`
     call tries again, yielding `Err(Error::Storage)` while the reads fail.
   - The start, and a historical query's events, are fixed when a resolution
     succeeds. This agrees with `crates/gotoes/src/query_start.rs:56-62`.

B. **"A new database" against "never given again": resolved.**
   - The `seeded_after` row now defines a new database as one with no counter
     row and no stored event.
   - It says that `open` creates the tables and the counter row in one
     transaction.
   - It says that a database that holds events but no counter row is refused
     at `open` with `OpenError::Storage`, "so that no sequence is given again".
     This agrees with the trait impls row.

C. **The refusal of a database with other columns: resolved.**
   - The row now says that `open` prepares a read of every column the store
     uses, in each of its tables. A database missing one of those columns is
     refused at `open` with `OpenError::Storage`.
   - A database that has them all, with other columns or tables beside, is
     taken as this store's.
   - The check now covers every table, so the claim matches it. What is
     accepted is stated plainly, until SQ3 adds the schema version.

## New findings

None. The changed sentences agree with the rest of the section. On a historical
query read again after a failure, the clock's time for expiry is read at the
read that succeeds. The memory store's row reads it when the events are chosen,
and this is the same rule.
