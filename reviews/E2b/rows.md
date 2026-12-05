Commit: 2fee53175c7cfde309147e2cba80ebafa4a05aea
Verdict: pass

Rows-first review of slice E2b (founder decision 24), confirm pass, of `2fee53175c7cfde309147e2cba80ebafa4a05aea`. The first round was of `3d3f96d7ab920d0fdda4c74442d0338c68a93732`, with verdict fail and 13 findings. This pass checks each of those findings against `git diff 3d3f96d 2fee531 -- MAPPING.md TIDY.md`, which changes:
- the E2b section;
- the `prepare` and `BatchContext` rows (158-159);
- the `TableName` row (238);
- the constructor rows (252-255);
- `TIDY.md`'s new section "2026-12-05, slice E2b", items 1 to 9.

Go reference: `/home/user/gotoes` at `d9c89c7`. No code was reviewed and the gate was not run. Only rows are under review, and the uncommitted working tree is not part of this pass. Line numbers are those of `MAPPING.md` at `2fee531`.

Under decision 24, a point sent to the founder in `TIDY.md` answers a finding when the row itself states the open choice.

## First-round findings

1. **`Connection`'s `Deref` bound: resolved.**
   - `ConnectionSource` now has `type Connection: Send + Sync` and an associated `fn client(connection: &Self::Connection) -> &tokio_postgres::Client`.
   - The deadpool row has `client` dereference the `Object` and then its `ClientWrapper`. That matches `deadpool-0.13.1/src/managed/object.rs:96` and `deadpool-postgres-0.14.2/src/lib.rs:144,295-299`.
   - The row explains why a `Deref` bound does not fit.
2. **TLS for the `LISTEN` connection: resolved, sent to the founder.**
   - The `PostgresStore::new` row now states the current behaviour: the listener connects without TLS unless the founder decides otherwise. It names Go's lib/pq `sslmode` behaviour and the open choice (a `T: MakeTlsConnect<Socket>`, as deadpool's `Manager::new` takes).
   - `TIDY.md` "2026-12-05, slice E2b" item 1 gives the options, with a deadline: before slice E5.
3. **Coupled default bodies: resolved.** The trait now has no default bodies. The row says why: a source cannot keep statements and also ignore an eviction.
4. **A prepare dropped half way: resolved, sent to the founder.**
   - The `appendStatementCache` row now states what such a drop leaves:
     - a named statement that neither cache knows of;
     - kept until the connection closes;
     - the reasons are `tokio-postgres`'s Parse before the wait, Close only on drop, and deadpool's recycling, which does not deallocate.
   - The row notes that slice E2a's unnamed statements avoided this.
   - `TIDY.md` item 2 gives three options, to decide with decision 7.
5. **Differences with no `TIDY.md` entry: resolved.**
   - The cited section now exists.
   - Item 3 covers:
     - holding one connection for the whole append, against Go's one per statement (`append.go:44-56`, `append_statement.go:21-65`);
     - the text `take a connection: <cause>`, against Go's texts for the statement that needed the connection;
     - an outcome this order gives once slice E2c prepares batches: a refused batch on a source with no connection is reported as the connection's failure.
   - The `ConnectionSource` and `append_batch` rows cite item 3.
6. **The batch prepared once: resolved.**
   - The `BatchContext` row now says Go's `prepareBatch` makes one `SeqRefMarkers` "each time it prepares a batch", and that Go prepares again on each attempt (`append.go:46-47`, `append_statement.go:38`) with new markers and ULIDs.
   - The `append_batch` row states that here the batch is prepared once.
   - `TIDY.md` item 5 gives slice E2c the choice of whether to prepare per attempt. That is correct, because E2c is the slice that prepares from `EventParams`.
7. **Go's default table name: resolved, sent to the founder.** Lines 238 and the `new` row no longer refer to each other for a reason. Each states that the caller names the table. `TIDY.md` item 6 gives the options: none, or a constant such as `TableName::EVENTS`. The false "not ported yet" is gone.
8. **`NewWithOwner`: resolved.**
   - Line 253 maps `NewWithOwner`, `NewWithConfig` and `Config` to slice E2c, and names the default owner that `BatchContext` borrows.
   - Line 254 maps `NewWithEndpoints` and `Endpoints` to phase G, as `PLAN.md` section 7 places replicas and topology.
9. **`prepare`'s row: resolved.** It now says "from the batch context's markers" and "from the batch context's time".
10. **The wait for a connection: resolved, sent to the founder.**
    - The deadpool row states the deadline as the pool's `wait` timeout, or the caller dropping the append's future, as Go waits until the caller's context ends.
    - The row cites the `CLAUDE.md` rule and leaves to the founder whether the store bounds the wait itself.
    - `TIDY.md` item 4 gives the options, and notes that there is no Go number to take a bound from.
11. **Bound on the struct: resolved.** The type is now `PostgresStore<S = deadpool_postgres::Pool>`, with the bound on the `impl` blocks. The row cites C-STRUCT-BOUNDS and reads decision 1's form as notation.
12. **Planned items neither taken nor moved: resolved.** `TIDY.md` item 7 moves the three items:
    - the warning record and its callback go to slice E2c, with the notification's Warn log, as `MAPPING.md`'s E2c row already places them;
    - A-11 goes to slice A8, with the store trait's bounds;
    - the process-wide last ULID (`TIDY.md` "2026-12-05, slice A2c" item 8, R1; I confirmed the item number) goes to slice E2c, with the reason that holding it in `BatchContext` would change ULIDs across batches.
13. **`SeqRefMarkers` with no public consumer: resolved, as a recorded deferral.** The `BatchContext` row states that the type stays public for a caller that draws markers itself. `TIDY.md` item 9 sends to the lead whether it should, for the next slice that changes `gotoes`. Making it crate-private is a change to area A's rows outside this slice.

## What holds

- **`ConnectionSource` (line 506).** Every method is required. The futures are `Send` with no box, so a call on the default pool is direct, with no `dyn`. The connection's client is reached through `client`. `remove_cached` is stated as deadpool's `StatementCaches::remove`, which reaches every attached cache, idle or checked out (`deadpool-postgres-0.14.2/src/statement_cache.rs:43-52`).
- **`PostgresStore` and `new`.** They match decision 1 with decision 21's `TableName`. They are infallible for the reasons stated. The open TLS and default-name choices are stated in the row.
- **`BatchContext` and `prepare`.** They match decision 46. Reading the time once per batch is the founder's, through that decision.
- **The cache row and its tests.** They follow decision 2. They state the eviction, a failed prepare, the race that has no counterpart here, and the dropped-prepare case.
- **Other unchanged rows that passed in the first round.** The `ReaderFailureCause` rename (decision 44) and `ReaderStep`'s padded `Display` (finding 63) are unchanged and still hold.
- **The new text.** It introduces no new statement that contradicts Go at `d9c89c7` or the dependency sources I checked.
