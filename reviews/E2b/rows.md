Commit: 3d3f96d7ab920d0fdda4c74442d0338c68a93732
Verdict: fail

Rows-first review of slice E2b (founder decision 24), of the rows that `3d3f96d7ab920d0fdda4c74442d0338c68a93732` adds or changes in `MAPPING.md` (`git diff 3d3f96d~1 3d3f96d -- MAPPING.md`). Go reference: `/home/user/gotoes` at `d9c89c7`. No code was reviewed and the gate was not run. Only rows are under review. Uncommitted work in the working tree is not part of this pass. Line numbers are those of `MAPPING.md` at `3d3f96d`. Dependency sources were read from the cargo registry: `deadpool-postgres-0.14.2`, `deadpool-0.13.1` and `tokio-postgres-0.7.18`.

## Findings

1. **`ConnectionSource::Connection`'s bound cannot be met by the default pool (lines 506-507).**
   - Line 506 requires `type Connection: Deref<Target = tokio_postgres::Client>`.
   - Line 507 sets `Connection = deadpool_postgres::Object`. That `Object` is `managed::Object<Manager>`, whose `Deref::Target` is `M::Type` (`deadpool-0.13.1/src/managed/object.rs:96`). `Manager::Type` is `ClientWrapper` (`deadpool-postgres-0.14.2/src/lib.rs:144`). Only `ClientWrapper` dereferences to `tokio_postgres::Client` (`lib.rs:295-299`).
   - So `Object: Deref<Target = Client>` does not hold, and the impl in line 507 does not compile against the trait in line 506.
   - Decision 1's "a guard that dereferences to a `tokio_postgres::Client`" is met only through two dereferences.
   - The row must state a bound the default pool satisfies. Two examples: a `Deref` whose target dereferences to `Client`, or an associated function `client(&Self::Connection) -> &Client`. Line 506's text must then say what that bound is.

2. **The `LISTEN` connection has no way to use TLS (line 505).**
   - `PostgresStore::new` takes the `LISTEN` connection only as a `tokio_postgres::Config`. `Config::connect` needs a `MakeTlsConnect` connector, and none is passed.
   - Go's `connStr` goes to lib/pq, which reads `sslmode` from the string and connects with TLS itself.
   - As proposed, the store can make its listener only with `NoTls`. A server that requires TLS then refuses the listener, and `sslmode=prefer` falls back to plain text, where Go would use TLS.
   - Decision 1 names the `Config` but does not address TLS. This is a gap the port must not settle itself.
   - Either give `new` the connector, for example a generic `T: MakeTlsConnect<Socket>` as deadpool's `Manager::new` takes (`deadpool-postgres-0.14.2/src/lib.rs:94-101`), or record the difference and send it to the founder. Decide this now: `new` is public, and slice E5, which reads the configuration, would otherwise change its signature.

3. **`prepare_cached` and `remove_cached` must be overridden together, and nothing makes a source do it (line 506).**
   - The row says "A source with a cache of its own on each connection overrides both". A source that overrides only `prepare_cached` (to cache) and keeps the default `remove_cached` (which does nothing) compiles. Every shape it ever prepared then stays prepared on each connection, and decision 2's eviction and deallocation silently do nothing.
   - The contract is in documentation only, on a public extension trait.
   - The idiomatic shape makes that state impossible to write, for example:
     - no default bodies; or
     - a separate trait, or an associated type, for the per-connection cache, which has both operations or neither.

4. **A future dropped during the prepare leaves a named statement on the connection, and no row says so (lines 506, 509, 510).**
   - With the cache, the append statement becomes a named prepared statement. `tokio_postgres::prepare` sends Parse under a generated name before it awaits the reply (`tokio-postgres-0.7.18/src/prepare.rs:61-68`). The Close that deallocates it is sent only when a `Statement` that exists is dropped (`src/statement.rs:15-29`).
   - A future dropped after the Parse is sent and before the reply arrives therefore leaves a statement that neither deadpool's per-connection cache nor `AppendStatementCache` knows about. It is never deallocated. deadpool's recycling does not run `DEALLOCATE ALL`, by design (`deadpool-postgres-0.14.2/src/config.rs:341-343`), so the statement stays for the life of the pooled connection.
   - This is the case slice E2a chose the unnamed statement to avoid: `TIDY.md` "2026-12-02, slice E2a" item 10 calls it "the statement left on the connection when a drop lands in the parse". `MAPPING.md` line 496 states that the dropped-future tests leave "no prepared statement on the connection".
   - Those tests use `Appender`'s unprepared path, which line 510 keeps, so they will not exercise the store's prepared path.
   - Neither decision 2 nor decision 7 addresses it.
   - The rows must state what a drop during the prepare leaves, and the lead should send it to the founder with decision 7. It is a behaviour of the port that Go does not have in this form, and decision 2's bound ("32 shapes") does not hold for these statements.

5. **Differences from Go that the port decides itself, sent to a `TIDY.md` entry that does not exist (lines 506, 511).**
   - Line 511 cites `TIDY.md`, "2026-12-05, slice E2b", for the new error text `take a connection: <cause>`. `TIDY.md` at `3d3f96d` has no such section. `git show 3d3f96d:TIDY.md | grep "slice E2b"` finds only lines 170, 210, 229 and 340, none of which is that entry.
   - Line 506 also states a difference: "The store holds one connection for the whole of an append (the catalogue reads, every attempt and the notification), where Go's `database/sql` takes one for each statement" (Go: `append.go:44-56`, `append_statement.go:21-65`, each statement on `p.writeEndpoint().db`). No founder decision covers it:
     - decision 1 says how connections are obtained, not how long one is held;
     - `TIDY.md` "2026-12-02, slice E2a" item 3 covers only the notification.
   - Both points need an entry for the founder before the rows are approved.

6. **Line 159 misstates Go, and the "prepare once" difference is not recorded.**
   - Line 159 says the store makes one `BatchContext` "for each batch ... as Go's `prepareBatch` makes one `SeqRefMarkers` for each batch (`postgresstore/append_statement.go:94`)".
   - In Go, `prepareBatch` runs on every attempt: `appendBatch`'s retry loop (`append.go:46-47`) calls `appendBatchStatement`, then `runAppendStatement` (`append_statement.go:22`), then `prepareBatch` (`append_statement.go:38`). So Go makes a new `SeqRefMarkers`, new markers and, for an event without an id, a new ULID on each attempt.
   - Here the batch is prepared once: `append_batch` takes `&[PreparedEvent]` (line 511) and retries with them. For an event without an id, the stored id therefore comes from the first attempt's preparation, where Go's comes from the successful attempt's.
   - Correct the statement, and record the difference with the other append differences, or point to where it is already approved.

7. **Go's default table name `events` is dropped with no reason given (lines 505 and 238).**
   - Line 505: "Go's `New` names the table `events`; there is no default name here (the `TableName` row says why)".
   - The `TableName` row (line 238) gives no reason. It says "No `Default`: there is no default table name (Go's default, `events`, is applied by `New`, which is not ported yet)". That stops being true with this slice, and the two rows now refer to each other with no reason in either.
   - Dropping a Go default is a choice this slice makes. State the reason in line 505, for example the idiom of an explicit `TableName::try_from("events")`, and correct line 238.

8. **Go's `NewWithOwner` has no row (lines 252-253, 505).**
   - The slice rewrites the constructor rows: `New` and `NewWithTable` go to this slice, and `validateConfig` to E2c.
   - Go's exported `NewWithOwner` (`store.go:104`, owner `"default"` otherwise) is not named anywhere in `MAPPING.md`, nor are `NewWithConfig` (`config.go:115`) and `NewWithEndpoints` (`endpoints.go:78`).
   - At least `NewWithOwner`, which is in the same file and family and sets the owner that `BatchContext` borrows, needs a row that says where it goes.

9. **`PreparedEvent::prepare`'s row describes arguments it no longer takes (line 158).**
   - The row was edited to take `batch: &mut BatchContext<'_, S>`, but the description still says "given its own marker from `markers`" and "The ULID is made with the `ulid` crate (decision 6) from `now`".
   - Neither `markers` nor `now` is an argument any more. Say that both come from the batch context.

10. **The store has no stated deadline for taking a connection (line 507).**
    - The row says "with none set it waits until a connection is returned".
    - `CLAUDE.md` requires every wait to have a deadline, with the code saying where the number came from. Go's `database/sql` also waits until the caller's context ends, and here the caller can drop the future.
    - The row must say which of these is the deadline the rule asks for, and why it suffices. Otherwise this is an unbounded wait in the store's append path that the rows accept without comment.

11. **A trait bound on the struct definition (line 504).** `PostgresStore<S: ConnectionSource = deadpool_postgres::Pool>` puts the bound on the type itself. The fields named (the source, a `Config`, a `TableName`, names, the cache) do not need `S: ConnectionSource` to be declared, and Rust API guideline C-STRUCT-BOUNDS keeps such bounds on the `impl` blocks. Decision 1 writes the type this way, possibly as notation. If the bound is kept on the struct, the row should say why, and in any case it should state where the bound is.

12. **Items planned for E2b's rows are neither taken nor moved.** `TIDY.md` at `3d3f96d` plans three items for this slice that the rows do not mention:
    - line 229 assigns A-11, `HealthReporter: Send + Sync`, "With slice E2b's rows";
    - line 171 lists the warning record and its callback (decision 3) among E2b's rows, while `MAPPING.md` line 490 places them in E2c;
    - line 306 names the process-wide last-ULID state as "a design choice for the store slice (E2b)", and `BatchContext` is the type that could own it.

    Each needs either a row or a `TIDY.md` change that moves it.

13. **`SeqRefMarkers` has no public consumer left (lines 94, 159).**
    - `BatchContext::new` takes the bare `marker_source` and builds the `SeqRefMarkers` itself, and `prepare` no longer takes one.
    - The public `gotoes::SeqRefMarkers` and `SeqRefMarkers::new` (line 94) are now reachable only for drawing markers by hand.
    - Either have `BatchContext::new` take a `SeqRefMarkers<S>`, or state in line 94 why the type stays public.

## Checked and not reported

- **`ReaderFailureCause` (lines 355, 359, 363, 370, 379).** The rename follows decision 44, and no `ReaderErrorCause` is left in `MAPPING.md`.
- **`ReaderStep`'s `Display` with `Formatter::pad` (line 364).** This is finding 63 for `gotoes-postgres`. `FilterSource` and `Selector` are in `gotoes-authorise`, which this slice does not change, so they wait, as entry 7 says.
- **`remove_cached` on deadpool.** `Manager::statement_caches.remove` removes the statement from every cache attached to the manager, idle or checked out (`deadpool-postgres-0.14.2/src/statement_cache.rs:43-52`). The `Statement` sends its Close when its last clone drops (`tokio-postgres-0.7.18/src/statement.rs:15-29`), as line 506 says.
- **The ported cache tests (lines 512-514).** They follow decision 2 where Go's tests assert Go's first-32 rule: `GivenMaxShapesCached` and `GivenTheCacheFillsWhileAShapeIsBeingPrepared`. The 2 s bound is Go's (`append_sequence_retry_test.go:129-131`).
- **The empty batch (line 511).** It takes no connection, which matches `runAppendStatement`'s early return (`append_statement.go:35-37`).
- **`BatchContext`'s time read once per batch (line 159).** Go reads the clock for each ULID. Decision 46 places the time in the batch context, so this is the founder's and is not reported.
- **The name `PostgresStore`.** It repeats the crate name (`gotoes_postgres::PostgresStore`), but decision 1 sets it, so it is not reported as a finding.
