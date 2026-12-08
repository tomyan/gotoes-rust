Commit: 5ab1790d31f286afff37c9a2e0fa343a2ca2043d
Verdict: fail

## Confirm pass at 5ab1790

Previous pass: commit a72dc681a69cda4975ac084dc6eb591404730f06, verdict fail (round 1, below).

I checked each round-1 finding against `git diff a72dc68 5ab1790`, reading the source in the working tree, which is at 5ab1790. I checked nothing out. Findings 1, 3 and 4 are resolved. Finding 2's public signature is resolved, but the change that resolves it brings a new finding (5).

### The gate

`CARGO_BUILD_JOBS=4 scripts/check full` exited 1 on both runs at 5ab1790. Each time format, structure and lints passed, and the tests stage was stopped at its 30 s limit while the coordinator's mutation gate ran on the same 4-CPU machine (load average 8 to 13):
- first run: 2494 of 2495 tests passed. The one left, `gotoes-testkit contract::fault_tests::snapshot_append_refuses_a_lock`, a test this slice does not touch, was ended by the limit's SIGTERM at 29.3 s;
- second run: 1552 of 1560 run passed, and the 8 left were ended by SIGTERM.

No test failed an assertion. I judge the gate by its exit code, so it has not passed here. It must pass on an idle machine before merge. Doc tests, docs and dependencies did not run, because the gate stops at its first failed stage.

### Round-1 findings

1. **Resolved.**
   - A fill whose connection the source cannot give is now `AdvanceFailure::Fill(GapFillError::Connection { seq, source })` (`store/contiguity.rs:209-214`).
   - `reader_step` gives `Fill` for `Statement`, `Connection` and `Random`, and `Read` for `Encode` (`error/read.rs:223-238`). This is Go's `gapFillError` rule (`gap_fill.go:36-48,77-85`; `reader_error_class.go:83-89`), and `Random` is recorded as the port's choice (`TIDY.md`, "2026-12-07, slice E6", item 12).
   - Nothing else changes for this failure:
     - its text is the same, `fill gap at sequence N: <source>` (`gap_fill.rs:78-81`, as the old `ReadFailure::Connection` wrote it);
     - its kind stays `Other`;
     - its classification is the same: `is_unrecoverable_read` walks the same source chain;
     - a historical read still ends on it, since `refused_seq` answers only for `Statement` (`ordered_reader.rs:147-160`).
   - The ported test now uses a connection failure, and a second test pins `Encode` at `Read` and `Random` at `Fill` (`error/reader_step_tests.rs`). The comment no longer claims Go behaviour for `Random`.
2. **Resolved as to the signature.** `close` is back on `impl<C> PostgresStore<C>` (`postgres_store.rs:134-148`), and `public-surface.txt` is back to the row of `MAPPING.md:904`. How it now dates `closed` is new finding 5.
3. **Resolved.** `Warning::CheckpointRefused` now says that it is handed on once per store, only by a store not started or closed, and that a started store reports the refusal in its health (`warning.rs:50-55`). This is the code's rule (`store/refusals.rs:38-45`).
4. **Resolved.** `start`'s doc now names the server-role query within the 10 s, and says that a server in recovery or a read-only connection does not fail `start` and is reported as `writes_refused` (`postgres_store.rs:152-158`).

Also checked, with no finding:
- the new tests of the handler slot (`handler/tests.rs`), of `ServerRole::refusal` (`store/start/tests.rs`), of `StartError::ServerRole`'s text, source and kind (`error/start_tests.rs`), and of the checkpoint problem's crossing (`health/tests/tracker_tests.rs`);
- the `dead_code` expectation removed from `reader_problem`: `Timestamp::now` is now called, and lints pass;
- `HealthTracker`'s hand-written `Debug`.

### New finding

5. **A store never started that is closed dates `closed` from the system's clock, not from the store's clock, against the approved row of `Health`.** (Items 1 and 2.)
   - `HealthTracker::close_now` (`health/tracker.rs:137-147`) reads the clock reading that only `start` keeps (`store/lifecycle.rs:229-237`). A store never started has none, so `close_now` falls back to `Timestamp::now()`, the system's clock (`TIDY.md`, item 7).
   - The approved row of `Health` (`MAPPING.md:974`) says: "Each reason's `since` is read from the clock's `now`". It also says `not_started`'s `since` is read from the store's clock, by `new` and again by `with_clock`. So on a store built `with_clock(ManualClock)` and closed before `start`:
     - `not_started` is dated on the manual clock;
     - `closed`, and the `Health`'s `since` when the state changes, are dated on the wall clock.
   - `TIDY.md`, item 7, records this as the lead's choice. The row does not allow it, and it is not needed to drop the `Clock` bound:
     - every `PostgresStore<C>` that can be built has `C: Clock`: `new` gives `SystemClock`, and `with_clock<D: Clock>` gives `D`;
     - each of those two steps already reads its clock to date the store (`store.rs:159-162`; `store/settings.rs:32-36`, `rebuilt_at`);
     - either step can keep the same `ClockReading` it already builds, and `close` can read it with no bound on `close`.
   - Go reads `time.Now()` for both times, so Go dates the two on one clock.
   - Fix: keep the store's clock reading from construction, and from `with_clock`, not from `start`; or bring the difference to the founder with a row that states it.

## Round 1, at a72dc68
Cold review of slice E6 (`gotoes-postgres`: reader failure, the reader failure handler and health), `git diff 043d866 a72dc68 -- crates/gotoes-postgres MAPPING.md TIDY.md`. The Go reference is `/home/user/gotoes` at `d9c89c7`, package `postgresstore`. The approved rows are in `MAPPING.md`, Area E, "Reader failure, the reader failure handler and health (slice E6)" (founder decision 72). Line numbers are of a72dc68 unless a Go file is named.

### The gate

`CARGO_BUILD_JOBS=4 scripts/check full` exited 1, twice. Both times format, structure and lints passed, and the tests stage stopped at its 30 s limit:
- first run: 1704 of 2484 tests run, 1697 passed, 7 ended by SIGTERM;
- second run: 1426 run, 1418 passed, 8 ended by SIGTERM.

No test failed an assertion. Every test that did not pass was ended by the limit's SIGTERM. Both runs overlapped another session's `cargo mutants` run on the same 4-CPU machine (load average 9 to 20). On its own, `cargo nextest run -p gotoes-postgres --all-targets --no-fail-fast` passed all 813 tests in 16 s, under the same load. I judge the gate by its exit code, so it has not passed here. It must be run again on an idle machine before merge. Doc tests, docs and dependencies did not run, because the gate stops at its first failed stage.

### Checked, no finding

These agree with Go:
- `evaluateHealth`, `heldReasons`, `readerFailing`, `writesRefused` and `nextThresholdCrossing` (`health_evaluate.go`; `health/evaluate.rs`).
- The tracker's `start`, `close`, `update`, `publishLocked` and its `since` rule (`health.go:52-205`; `health/tracker.rs`). Go's one-slot `changed` channel is Tokio's `Notify` permit.
- `deliverChanges` and `undelivered` (`health_callback.go:22-47`; `store/health.rs:58-72`), including the rule that the first call is made only when the `Health` at start is not `Ok`.
- `begin`, `recordFailure`, `recordRefusal`, `endProblem`, `writeAccepted`, `stop` and `clear` (`health_inputs.go`; `health/inputs.rs`).
- `recordHole`, `watermarkReached` and `observeCheckpointLag` (`health_reader_conditions.go`; `health/conditions.rs`).
- The details' texts (`health_details.go`; `health/details.rs`).
- `handleReadFailure`, `checkpointIfDue`, `stopIfUnrecoverable` and `fail`, and their order: health first, then streams woken, then the `LISTEN` connection closed, then the report (`shared_reader_failure.go:48-111,232-241`; `store/failure.rs`).
- The failure half of `run`, including the checkpoint lag reported after every advance (`shared_reader.go:326-361`; `store/run.rs`).
- `fillOrStop`'s two hole reports (`contiguity.go:132-141`; `store/contiguity.rs:190-203`).
- `readerReached` after each page (`shared_reader_buffer.go:27-60`; `store/reader.rs`).
- `writeAccepted` in the fills and after `recordWatermark` (`gap_fill.go:49,86`, `watermark_checkpoint.go:111`).
- `recordIfAnchored`'s `checkpointRefused` (`ordered_reader.go:282-294`).
- `Close`'s order (`lifecycle.go:139-146`; `store/lifecycle.rs:186-195`).
- The role query and the mismatch texts (`server_role.go:26-79`).

The point the rows review left for the code (rows review finding 5): setting a handler after `start` does not wait for a call of the old handler.
- `handler.rs:37-40` takes only the outer lock.
- No one holds that lock across a call: `call` clones the `Arc` under the lock and drops it before `spawn_blocking` (`handler.rs:49-60`).
- The callback's own mutex, which a running call holds, is not touched by `set`.

### Findings

1. **A gap fill whose connection cannot be had is reported at step `read`; Go reports it at step `fill`.** (Item 1.)
   - Go: `fillGap` and `fillGapWithoutWaiting` take their connection inside `db.ExecContext` (`gap_fill.go:40-48,77-85`). Every failure of that call, a refused or reset connection included, comes back as `&gapFillError{...}`. `readerStep` then answers `ReaderStepFill` (`reader_error_class.go:83-89`).
   - Rust: `Store::fill` (`store/contiguity.rs:208-211`) maps the source's failure to `ReadError::connection(...)`, that is `AdvanceFailure::Read`. `ReadError::reader_step` (`error/read.rs:225-230`) then answers `ReaderStep::Read`.
   - Four outputs differ from Go for a server lost between the advance's read of visible sequences and its fill:
     - `ReaderFailure::step`;
     - `log_message` (`reader_error_message(step)`);
     - `reader_failing`'s detail (`first failure at step read...`);
     - the row's rule, "`Fill` for a failed gap fill" (`MAPPING.md:977`).
   - The reverse case: a marker that does not encode (`GapFillError::Encode`) is `Fill` here. In Go, `newGapMarkerRow`'s error is returned bare from `fillGap` (`gap_fill.go:36-39`), so it is `Read`. It cannot arise in practice.
   - `GapFillError::Random`, where Go's `ulid.Make` panics, is given step `Fill`. Go has no such case, so this is the port's own choice. The ported test uses exactly that case as its "fill" example (`error/reader_step_tests.rs:9-20`). Its comment says "as Go's `errors.As` on `*gapFillError` does", which Go does not do for this error (item 7).
   - Fix: have a fill's connection failure be a fill failure, and make `reader_step` follow Go's `gapFillError` exactly. Port Go's test with a statement failure, or with a connection failure inside the fill. Record the `Random` case as the port's choice.

2. **`PostgresStore::close` now requires `C: Clock`, a public signature that is not in any approved row.** (Item 3.)
   - `postgres_store.rs:136` moves `close` from `impl<C> PostgresStore<C>` to `impl<C: Clock> PostgresStore<C>`, and `public-surface.txt` changed with it.
   - The approved row of `close` (`MAPPING.md:904`) states no bound. Contrast the row of `start` (`MAPPING.md:903`), which states its bound.
   - No row of the slice's section names the change. `TIDY.md`, "2026-12-07, slice E6", item 7, records it as the lead's choice, but `CLAUDE.md` says that a public item outside its approved row goes to the founder.
   - Generic code written against the row (`fn shut<C>(store: &PostgresStore<C>) { store.close() }`) no longer compiles.
   - Fix: a row for the new bound, approved by the founder, or a `close` that does not need it.

3. **`Warning::CheckpointRefused`'s documentation says "Handed on once per store", which is no longer true.** (Item 7.)
   - The doc is at `warning.rs:50-53`.
   - Since this slice, a started store that is not closed records the refusal in `Health` and hands no warning on (`store/refusals.rs:38-45`; row `MAPPING.md:981`, "now handed on only by a store not started, or closed").
   - The public doc was not changed, and the slice's diff does not touch `warning.rs`.
   - Fix: say that the warning is handed on, once per store, only before `start` and after `close`, and that a started store reports the refusal in `Health` (`writes_refused`, source checkpoint).

4. **`PostgresStore::start`'s documentation leaves out the new step that can fail it.** (Item 7.)
   - The doc is at `postgres_store.rs:152-164`. It still lists the steps as "Checks that the table is what `apply_schema` makes, within 10 s; loads the persisted watermark; ...".
   - It does not name the server-role query, which now runs within the same 10 s and fails `start` with the new `StartError::ServerRole`.
   - It does not say that a server in recovery, or a read-only connection, does not fail `start` but is reported in `Health` (`writes_refused`, source start).
   - The core's copy was updated (`store/lifecycle.rs:202-206`); the public one was not.

Nothing else was found. The new public items are `LogLevel`, `ReaderFailure::log_level` and `log_message`, the two handler steps, `impl HealthReporter` and `StartError::ServerRole`. Each matches its row and is idiomatic: `LogLevel` is `#[non_exhaustive]` with the derives and `Display` its row gives; the handlers are `impl FnMut(..) + Send + 'static`; and `StartError` stays `#[non_exhaustive]`. The one `#[expect]` the slice moves (`reader_failure/cause.rs`, on `joined`) has a reason that holds: only its tests call `joined` until slice E7.
