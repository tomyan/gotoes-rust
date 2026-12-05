Commit: ffa127dc83f9dc59b08ce1494b0ce1e26446ef19
Verdict: fail

Cold review of slice E2b, `git diff 795ec5c ffa127dc`, against Go `/home/user/gotoes` at `d9c89c7`. `scripts/check full` (PostgreSQL 16, `CARGO_BUILD_JOBS=4`) exits 0: 1087 tests pass, and the format, structure, lints, doc tests, docs and dependency checks pass. `cargo clippy -p gotoes-postgres --no-default-features --lib -D warnings` is also clean. The points the rows state as sent to the founder (`TIDY.md` "2026-12-05, slice E2b", items 1 to 9: TLS for the listener, a prepare dropped half way, one connection per append, the wait for a connection, the batch prepared once, the default table name) are open, not findings.

## Findings

1. **A failed prepare loses Go's `append statement: ` prefix, and the row, test and comments call the shorter text Go's.**
   - Go: `queryAppendStatement` returns the cache's error as it is (`postgresstore/append_statement.go:57-60`). `runAppendStatement` then passes every error from `queryAppendStatement` to `statementFailure` (`append_statement.go:48-51`), with no exception for a prepare error.
   - `statementFailure` (`append_statement.go:181-201`) runs `sequenceTaken`, which finds the wrapped `*pq.Error` with `errors.As`; a prepare error is never 23505, so the result is false (`sequence_taken.go:46-49`). `isUniqueConstraintViolation` is also false (`store.go:282-296`). So `statementFailure` returns `fmt.Errorf("append statement: %w", statementErr)`.
   - Go's text for a refused prepare is therefore `append statement: prepare append statement: pq: <message>`. Go's `TestAppendStatementCache_GivenPreparingFails_*` checks only the cache's inner text, and with `ErrorContains`.
   - Rust: `append.rs:154-159` maps `StatementFailure::Prepare` straight to `AppendError::Driver { step: DriverStep::PrepareStatement }`. Its text (`append/error.rs:128`, `:176`) is `prepare append statement: <message>`, with no `append statement: ` before it.
   - `database_tests/append_tests/statement_cache_tests.rs:249-271` asserts exactly that text and says it is Go's.
   - `MAPPING.md:512` says "A failed prepare is the error `prepare append statement: <cause>`, Go's text, and is not classified as a failed statement, as in Go". Both halves are untrue: Go classifies it (with no effect, as shown above) and wraps it.
   - `TIDY.md:378` (item 3) likewise gives Go's text as `prepare append statement: ...`.
   - Fix: wrap the prepare error with Go's outer `append statement: `, or route it through `statement_failure` as Go does. Then correct the row, the test and the doc comment of `DriverStep::PrepareStatement` (`append/error.rs:73-75`).

2. **The `append` module documentation now says something the store's append does not do** (`crates/gotoes-postgres/src/append.rs:10-17`).
   - It still says: "This is slice E2a ... the store, its connections, the statement cache ... come with slices E2b and E2c". The store and its cache now exist in this slice.
   - It also says: "Every statement the append runs is the unnamed statement, as in lib/pq, so the connection is left with no prepared statement whatever happens to the future."
   - Through `PostgresStore::append_batch` (`Cached`, `append/sending.rs:62-104`), the append statement is a named prepared statement kept on the connection. A future dropped during the prepare leaves an unknown statement on the connection, as `MAPPING.md:511` and `TIDY.md` item 2 themselves record.
   - The paragraph is true only of `Unprepared`, so it needs to name the two ways of sending.

3. **Library code used only by tests: `Unprepared`** (`append/sending.rs:36-58`, and the default `R = Unprepared` on `Appender`, `append.rs:69`).
   - No library path constructs `Unprepared`. `git grep Unprepared` finds its only uses in `database_tests/append_tests.rs:80`, `classify_tests.rs:42`, `failure_tests.rs:39,139,327` and `order_tests.rs:214`. The store's only way of sending is `Cached`.
   - `CLAUDE.md` says: "No test-only behaviour in library code."
   - `MAPPING.md:512` states the choice ("Slice E2a's `Appender` keeps its unprepared way of sending, which its tests use"), so it is approved as a row. It still contradicts the rule, and the rows review did not raise it.
   - Fix: the tests go through `Cached` (or the store), or the lead or founder records an exception.

4. **An `#[expect]` reason no longer holds as written** (`crates/gotoes-postgres/src/lib.rs:25-32`).
   - `mod append` keeps `expect(dead_code, reason = "used by the store, which later slices add; until then only its tests use it")`.
   - This slice adds the store, and `store.rs` uses `append` (`Appender`, `AppendCatalogue`, `Cached`). The expectation is still met only because `PostgresStore::append_batch` is itself dead until slice E2c.
   - The reason should say so, as `statement_cache`'s reason does (`lib.rs`, "used by the store's append, which slice E2c makes public").
   - The same stale reason on `append_statement_sql` and `bound_statement` is borderline; those modules are reached only through `append`.

## Checked and found consistent

- The statement cache (`statement_cache.rs`): the order of last use, recording only after the source answers, nothing recorded or evicted on a failed prepare, eviction calling `remove_cached`, and the lock not held across an `await`. All agree with decision 2 and the row.
- Concurrent interleavings of prepare, record and remove can leave the store's list holding a shape a connection has dropped, which is then prepared again. I found none that leaves a connection keeping a shape the list does not hold.
- `ConnectionSource` and the deadpool implementation match the rows: `Pool::get`, the client through `ClientWrapper`, `prepare_typed_cached`, and `statement_caches.remove`.
- `PostgresStore`, `PostgresStore::new`, `BatchContext`, `BatchContext::new` and `PreparedEvent::prepare` match their rows, and `public-surface.txt` / `public-items.txt` list no item outside the rows.
- The `ReaderFailureCause` rename is complete, and `ReaderStep`'s `Display` uses `pad`, with a width test.
- `parameter_values` and `column_value` give the same values in the order of the statement's parameters.
- An empty batch takes no connection.
- The pool-of-one retry test uses Go's 2 s bound.
- The fixtures moved to `PreparedEvent::prepare` with no assertion weakened.
