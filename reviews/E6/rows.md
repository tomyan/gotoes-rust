Commit: ecc29e899a85ef0d1c13e199c57f21316f7a972f
Verdict: pass

## Confirm pass at ecc29e8

Between 1be3fbd and ecc29e8, `MAPPING.md` changes in one line and no other file changes but this report (`git diff 1be3fbd ecc29e8`). Row 610 no longer lists derives for `LogLevel`. It says the type is made public as `gotoes_postgres::LogLevel` by slice E6, with the derives and `Display` of its row in the slice E6 section (row 972). Finding 11 is resolved. Findings 1 to 10 were resolved at 1be3fbd (below), and nothing since changes them. The one point left is to be checked on the built code, not on the rows: replacing a handler after `start` must not wait for a call of the old one (finding 5's note).

Previous pass: Commit 1be3fbd381e863ee9b911fffeb3cf942a8d90905, verdict fail.

## Confirm pass at 1be3fbd

I checked each round-1 finding against 1be3fbd (`git diff 5138718 1be3fbd -- MAPPING.md TIDY.md`). I also checked again that `readerErrorMessage` gives static texts (`reader_error.go:169-180`), so `log_message(&self) -> &'static str` holds, and that `WARN` and `ERROR` are `slog.Level`'s names. Nine findings are resolved and one is resolved in part (finding 3); the revision brings one new finding (11), a stale statement in row 610.

1. Resolved. Rows 971 and 973 now use Go's words (`config.go:38-40`, `100-102`): one call may still start after `close` returns, for a failure handed to the pool or a change published before `close`, and they say that `spawn_blocking` only queues the call.
2. Resolved as a question for the founder. Row 971 states the rule and the difference from Go, and row 973 applies it to the health handler. Both cite `TIDY.md` "2026-12-07, slice E6" item 2, which gives the founder the options.
3. Resolved in part. `LogRecord` and `LogValue` stay crate-private, so no sentinel or stringified cause is made public. `ReaderFailure::log_level` and `log_message` replace them, and `LogLevel` gains `PartialOrd, Ord, Hash` and `Display` (`WARN`, `ERROR`, padded). Row 610 still describes `LogLevel` with its old derives (finding 11).
4. Resolved as a question for the founder. Row 973 states that decision 3 does not cover health changes, records the difference from Go and cites `TIDY.md` item 3.
5. Resolved. Row 971 now says the handlers are held in the store's shared state, so a step made after `start` applies from the next failure; row 973 refers to it. One point to check on the built code, not on the rows: replacing a handler while a call of the old one is running must not make the step wait for that call. A step is synchronous, and the call has no deadline.
6. Resolved. Both handlers are `impl FnMut(..) + Send + 'static`.
7. Resolved. Row 971 documents reaching the store through a `Weak` (a `OnceLock<Weak<PostgresStore>>`), says why an `Arc` would break decision 68, and says the documentation and an example will show it.
8. Resolved. Row 982 records that an endpoint unreachable during the role query fails `start` where Go marks it down (`endpoint_checks.go:117-128`), and points it at slice E8 with `TIDY.md` item 4.
9. Resolved. `TIDY.md` "2026-12-07, slice E6" items 1 and 5 hold the two records that rows 971 and 982 cite.
10. Resolved. The step is renamed `with_health_change_handler` in row 973 and in the `NewWithConfig` row (763). `with_health_handler` no longer appears in `MAPPING.md`.

New finding:

11. **Row 610 still gives `LogLevel`'s old derives.** (Item 7.)
    - Row 610 (slice P9's `logReaderError` row) still says `LogLevel { Warn, Error }` derives `Debug, Clone, Copy, PartialEq, Eq` and lives in `reader_error_log`.
    - Row 972 makes the same type public as `gotoes_postgres::LogLevel`, `#[non_exhaustive]`, deriving `PartialOrd, Ord, Hash`, with `Display`.
    - Row 610 already points to row 972 for the level and message, but its derive list will be untrue once the slice is built.
    - The fix is to strike `LogLevel` from row 610's list, or have it say "made public by slice E6 (row 972)".

## Round 1, at 5138718

Commit: 5138718cbb350382999a5a35b0c4c0feb47fddc5, verdict fail.


Rows review (founder decision 24) of slice E6's proposed rows: `git diff 043d866 5138718`, `MAPPING.md` only. It covers the new section "Reader failure, the reader failure handler and health (slice E6)" (`MAPPING.md:963-989` at 5138718) and the Area E rows it repoints (`MAPPING.md:528-529`, `610-614`, `763`, `837`, `927`, `938`). The Go reference is `gotoesdev/gotoes` at `d9c89c7`, at `/home/user/gotoes`. No code is built, so `scripts/check` was not run. Line numbers are of `MAPPING.md` at 5138718 unless a Go file is named.

Checked and found to agree with Go, with no finding:
- `readerStep`, `problemOf`, `refusedSource` (`reader_error_class.go:83-145`, row 977).
- The order of `handleReadFailure`, `checkpointIfDue` and `stopIfUnrecoverable` (`shared_reader_failure.go:48-111`), and the run loop (`shared_reader.go:326-361`, row 978).
- `evaluateHealth`, `heldReasons`, `readerFailing` and `writesRefused` (`health_evaluate.go`), and the tracker's phases (`health.go:37-98`, rows 974-975).
- `writeAccepted`, `endProblem` and `stop` (`health_inputs.go:152-185`, row 980).
- The details' texts (`health_details.go`, `health_reader_conditions.go`, `shared_reader_failure.go:166`, row 976).
- `recordIfAnchored` and `warnCheckpointRefusedOnce` (`ordered_reader.go:282-294`, `ordered_reader_refusals.go:55-66`, row 981).
- The server-role query, the mismatch texts and the error text (`server_role.go:26-33,57-79`, row 982).
- The `deliverChanges` coalescing rule (`health_callback.go:22-47`, row 973).

## Findings

1. **Row 971 and row 973 promise "no call starts after `close` returns", and the stated mechanism cannot give that.** (Item 7, and item 2 for the tightening of Go's rule.)
   - Go's contract says one call may still start after `Close` returns (`config.go:38-40` for `OnReaderError`, `config.go:100-102` for `OnHealthChange`).
   - The rows promise none, through "handing a failure to the pool and starting its call are one step of the store's delivery task, which `close` stops".
   - `tokio::task::spawn_blocking` only queues the closure. It runs later on a pool thread, after a gap, and after an unbounded delay when the pool's threads are busy. Tokio documents that `abort` on a blocking task "may" stop it only if it has not started.
   - So a failure handed to the pool before `close` can have its call start after `close` has returned. A closure that checks a closed flag before calling the handler narrows that gap but does not close it.
   - The guarantee can only be made if `close` waits for each queued call either to start or to see the flag. The rows do not say that, and Go does not ask for it.
   - Either state Go's rule (one call may start, for a failure or change handed over before `close`), or state the mechanism that makes the stronger rule true and record it as a difference from Go.

2. **Row 971: a handler that panics is caught and the reader goes on. That differs from Go and swallows a failure.** (Items 1 and 5.)
   - In Go, `deliverReports` calls `onReaderError` on a plain goroutine (`shared_reader_failure.go:144-149`). A panic there ends the process.
   - The row turns the panic into "a call that returned", which the `JoinError` then drops. It is not recorded as a difference from Go.
   - It also contradicts the store's existing rule for `with_warning_handler`, whose panic unwinds through the append (row at `MAPPING.md:765`).
   - Row 973 ("each on a thread of the blocking pool, as above") does not say what a panicking health handler does.
   - The rows should choose, state and record one rule for both handlers. A panic that disappears is the failure mode `CLAUDE.md` asks the port not to have.

3. **Row 972: the public `LogRecord` and `LogValue` bring back the Go sentinels that idiom finding E-3 removed from `ReaderFailure`.** (Item 4.)
   - The attributes carry the watermark as `LogValue::Int(0)` for `None` (slice P9's row at `MAPPING.md:610`, which this row adopts). `ReaderFailure::watermark` is `Option<Seq>` (decisions 18 and 25).
   - They carry `overdue` as `LogValue::Text("unknown")` where `ReaderFailure` has `ErasureOverdue::Unknown`.
   - They carry the attempt as `Int(i64)` where `ReaderFailure` has `NonZeroU32`.
   - They carry the cause as `LogValue::Error(String)`, which drops the `ReaderFailureCause` with its `Arc`'d driver error, `source()` and `sqlstate()` that decision 23 (c) asked for.
   - The keys are `&'static str` that a handler has to match on.
   - This was acceptable for a crate-private record held to Go's `slog` output. As public API it is a second, stringly and sentinel-valued view of a type that already has a typed one.
   - The row also leaves standard traits out:
     - `LogValue` and `LogRecord` have no `Display`, so every handler writing to a text logger writes its own `match`.
     - `LogLevel` has no `PartialOrd`/`Ord`, so a handler cannot compare levels.
   - Either type the values (`Option<Seq>`, `ErasureOverdue`, `NonZeroU32`, `ReaderFailureCause`) and add `Display`, or take the row's own other choice: a smaller surface such as `ReaderFailure::default_level() -> LogLevel` beside the existing fields, with the record kept crate-private.

4. **Row 973: dropping health changes when no handler is set is not covered by decision 3, and the row does not record it as a difference from Go.** (Item 2.)
   - Decision 3 (`PLAN.md` section 10) covers the warning record and "the reader-error records of slice P9". It says nothing about health changes.
   - Go's default `OnHealthChange` logs every change at Info, Warn or Error (`health_callback.go:52-64`, `config.go:103-106`).
   - Row 971 records its own drop as "A difference from Go, recorded in `TIDY.md`". Row 973 cites decision 3 and records no difference.
   - Whether a store with no health handler is silent is the founder's to decide. It is new public behaviour (decision 56). It should be put to the founder with the row's other question, the handler or a watch.

5. **Rows 971 and 973: a handler step on a store that is already started is accepted and does nothing.** (Items 5 and 4.)
   - Both steps take `self` by value, and "the handler is read by `start`".
   - `start` takes `&self`, so `store.start().await?; let store = store.with_reader_failure_handler(h);` compiles. The handler is then never called, and no error is given.
   - Go has no such case: `Config` is fixed at `NewWithConfig` (`config.go:115-126`). Rust decides it, and decides it silently.
   - Settings that only `start` reads belong where they cannot follow `start`: on `PostgresStoreBuilder` (decision 57, `src/store/construct.rs:125`), or on a step that cannot follow `start`. Otherwise the rows should state and test what a late step does.
   - `with_buffer_bytes` has the same shape already. These two rows add a case where the silent effect is a lost failure report.

6. **Rows 971 and 973: the handler bound is `Fn + Send + Sync`, where `FnMut + Send` would do.** (Item 4.)
   - The rows guarantee one call at a time, in order. Nothing calls the handler concurrently, so `Sync` and `Fn` are not needed. A handler that counts or batches failures, as Go's tests do with a captured slice and a mutex, is then forced into interior mutability.
   - `with_warning_handler` needs `Fn + Sync` because a warning is given on the caller's task, so concurrently. These two have a different calling rule, and their bound should follow it, or the row should say why it does not.

7. **Rows 971 and 973: "a handler may close the store … with `Handle::current().block_on(store.close())`" does not say how the handler reaches the store, and the obvious way leaks it.** (Item 7.)
   - `PostgresStore` is not `Clone` (`src/postgres_store.rs:27-28`). The handler is given to a step before the store exists in an `Arc`.
   - A handler that captures an `Arc<PostgresStore>` makes a cycle: the store holds the handler, and the handler holds the store. The last handle is then never dropped, and decision 68's close on drop never runs.
   - The row should say that the handler holds a `Weak`, or a cell filled after `build`, and the ported `TestSharedReader_WhenOnReaderErrorClosesTheStore_*` should use that form.
   - Otherwise the documented pattern is one that breaks decision 68.

8. **Row 982: a role query that fails because the endpoint cannot be reached fails `start`. Go marks the endpoint down and `start` succeeds, and the row does not record the difference.** (Item 1.)
   - Go's `checkEndpointsAtStart` (`endpoint_checks.go:117-128`) treats an error from `runChecks`, the role query included (`endpoint_checks.go:86-89`), that `isUnreachable` accepts as a down endpoint. `Start` then returns nil with `primary_unreachable`.
   - The row says "A failed query fails `start` with `StartError::ServerRole`", with no condition.
   - It records the case of the deadline expiring. It does not record a connection lost during the query, which is the other unreachable case.
   - Slice E5's row of `start` (`MAPPING.md:903`) records the same difference for the schema check and names slice E8. This row should do the same for the role query.

9. **Rows 971 and 982 say "recorded in `TIDY.md`", and `TIDY.md` at 5138718 records neither.** (Item 7.)
   - Row 971: "A difference from Go, recorded in `TIDY.md`" (no handler drops the failure where Go logs it).
   - Row 982: the store on a server in recovery trying the `LISTEN` connection, "(`TIDY.md`)".
   - `git show 5138718:TIDY.md` has no E6 entry for either. Its only E6 mentions are items planned by earlier slices (lines 172, 526, 745, 892).
   - Add the entries, or say "to be recorded".

10. **Row 973, naming: `with_health_handler` does not say when the handler is called.** (Item 4, minor.)
    - Go's name is `OnHealthChange`, and the row's own rule is "each time it changes".
    - `with_health_handler` reads as a handler that supplies or is asked for health, beside `HealthReporter::health`.
    - `with_health_change_handler` says what triggers the call, as `with_reader_failure_handler` names its record.
