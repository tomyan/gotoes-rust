Commit: 9b3d695e854b12bc83207baa859371fc92a5bf43
Verdict: pass

## Confirm pass at 9b3d695

Previous pass: commit 481b9356e130e67a6a536ae5973cd1d896505d02, verdict fail on finding 6 (below).

I read `git diff 481b935 9b3d695 -- . ':!reviews'` in the working tree, which is at 9b3d695. I checked nothing out. Finding 6 is resolved, and the change brings no new finding.

### The gate

I did not run `scripts/check`, as the caller asked: the deep gate for 9b3d695 was running through the pre-push hook, and the caller reports that the fast gate passed at this commit (2499 tests). Its result must be read from that run's exit code before merge. I ran, with `CARGO_BUILD_JOBS=4`:
- `cargo clippy -p gotoes-postgres --all-targets` and `cargo clippy -p gotoes-postgres --lib`: both finished with no warning. The `--lib` build is not a test build, so it is the one in which the removed `dead_code` expectation applied; with the expectation gone, nothing in `reader_problem` is reported as unused.
- `cargo nextest run -p gotoes-postgres` under `timeout 120`, filtered to `now_reads_the_wall_clock`, `closed_before_start` and `closed`: 17 tests run, 17 passed.

### Earlier findings

1 to 5. Still resolved. The diff changes only how a `Timestamp` is read; `Store::close` still dates `closed` with `(self.parts.read_clock)(&self.parts.clock)` (`store/lifecycle.rs:187`).

6. **Resolved.**
   - `Timestamp::now`, which read the system's clocks, is gone. `Timestamp::read<C: Clock>(clock: &C)` (`reader_problem.rs:48-56`) reads `clock.now()` and `clock.instant()`. It replaces the store's private `read_clock` function, which did the same, and the two hand-built `Timestamp { wall: ..., monotonic: ... }` values in `StoreParts::new` (`store.rs:163`) and `with_clock` (`store/settings.rs:34`). Library code uses it, through `read_clock: Timestamp::read::<SystemClock>` (`store.rs:169`) and `Timestamp::read::<D>` (`store/settings.rs:41`), so it is not test-only code.
   - The `cfg_attr(not(test), expect(dead_code, ...))` on `mod reader_problem` is removed (`lib.rs:118`), and the non-test clippy build above shows nothing in the module is unused.
   - Behaviour is unchanged: `SystemClock::now` is `OffsetDateTime::now_utc()` and `SystemClock::instant` is `Instant::now()` (`crates/gotoes/src/clock.rs:64-70`), so `Timestamp::read(&SystemClock)` gives what `Timestamp::now()` gave. The two tests that called `Timestamp::now` now call `Timestamp::read(&gotoes::SystemClock)` (`reader_problem/tests.rs:279`, `database_tests/watermark_tests.rs:188`); no assertion changed.
   - The module's doc (`reader_problem.rs:4-6`), the test's comment (`reader_problem/tests.rs:274`) and the internal row of `readerProblem` (`MAPPING.md:604`) now name `Timestamp::read` and say it reads the clock it is given. That agrees with the code. The row is for a crate-internal item, so it changes no public surface.

Also checked, with no finding:
- No other reference to `Timestamp::now` or to the removed `read_clock` function is left in the crates or in `MAPPING.md` (grep).
- `store.rs` drops the `Clock` import that only the removed function used; `reader_problem.rs` imports `gotoes::Clock` for the new bound, and still uses `Instant` for the `monotonic` field.
- `Store::timestamp` (`store/read.rs:62-67`) still builds its `Timestamp` by hand from the same clock. It gives the same value as `Timestamp::read`; this is not a change of behaviour and the gate does not ask for it, so it is not a finding.

## Confirm pass at 481b935

Previous pass: commit 5ab1790d31f286afff37c9a2e0fa343a2ca2043d, verdict fail (below).

I read `git diff 5ab1790 481b935 -- . ':!reviews'` in the working tree, which is at 481b935. I checked nothing out. Finding 5 is resolved. The change that resolves it brings a new finding (6).

### The gate

I did not run `scripts/check`, as the caller asked: other reviews share the machine's test budget. The deep gate the pre-push hook ran at 481b935 (`/tmp/claude-0/s/430859522878/scratchpad/gate-481b935.txt`) passed every stage. The stages were format, structure, lints, tests (19 s), doc tests, docs, dependencies, commit rules and the mutation gate (213 mutants: 145 caught, 68 unviable, none missed or timed out). I ran the new test `given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock` alone under `cargo nextest` with `timeout 120`, and it passed.

### Earlier findings

1 to 4. Still resolved. Nothing in this diff touches them.

5. **Resolved.**
   - `StoreParts` now keeps `read_clock: fn(&C) -> Timestamp` (`store.rs:80-82`). It is set to `read_clock::<SystemClock>` by `new` (`store.rs:172`) and to `read_clock::<D>` by `with_clock` (`store/settings.rs:44`), where the clock's type is known to be a `Clock`. It is copied with the parts (`store.rs:148`).
   - `Store::close` dates `closed` with `(self.parts.read_clock)(&self.parts.clock)` (`store/lifecycle.rs:186-187`), started or not. `PostgresStore::close` stays on `impl<C> PostgresStore<C>` with no bound, as `MAPPING.md:904` has it.
   - `HealthTracker` no longer keeps a clock, and `close_now` is gone. `start` takes a `Timestamp` from `Store::timestamp` (`store/lifecycle.rs:231`; `store/read.rs:62-67`), which reads the same clock.
   - `close`'s doc now says only "since the time read from its clock" (`postgres_store.rs:137-138`). `TIDY.md`, item 7, says the same. Both agree with the code and with the row of `Health` (`MAPPING.md:974`).
   - The new test closes a store on a `ManualClock`, rebuilt by `with_clock`, 7 s after it is built and before `start`. It asserts that `closed`'s `since` is the manual clock's time at the close, and that `Health.since` stays at the building, since the state stays `Failed` (`health_change_tests.rs:243-262`). The started-store test now asserts `since == before` on the manual clock, not `>=` (`health_change_tests.rs:60`).

Also checked, with no finding:
- `REPORTED` (2 s) replaces `BACK_OFF_ASKED` (5 s) only in `polled` and `Kept::at_least`, the waits for a handler call or a health. The back-off wait stays at 5 s. The comment's reason agrees with `TIDY.md`, item 15. No assertion is loosened: the waits are shorter.
- `advance_back_off` moves the manual clock only once the reader has asked for the sleep. It replaces a fixed `advance(1 s)` that could come before the sleep was asked for.
- The helpers moved from `live_tests.rs` to `checkpoint_report_tests.rs` are unchanged.
- The `HealthTracker` `Debug` test and the new `reader_step_tests.rs` test.

### New finding

6. **The `dead_code` expectation put back on `reader_problem` gives a reason that does not hold.** (Items 6 and 7.)
   - At 481b935, `lib.rs:119-125` again puts `expect(dead_code, reason = "some of its items are used only by its tests until later slices use them")` on `mod reader_problem`, for builds that are not tests.
   - The one item of `reader_problem` that library code no longer uses is `Timestamp::now` (`reader_problem.rs:49-55`), which reads the system's wall and monotonic clocks. With `close_now` removed, its only callers are tests: `reader_problem/tests.rs` and `database_tests/watermark_tests.rs:188`. Every other item in the module is used by `store/run.rs`, `store/failure.rs` or `health/`. I checked this by grep.
   - No later slice should call it. The store reads every time from its `Clock` (`PLAN.md` section 4; `TIDY.md`, "What the clock trait must give the memory store"). The one library call it had was finding 5, a defect. So "until later slices use them" is not true. `Timestamp::now` is test-only code in library code, which `CLAUDE.md` refuses ("No test-only behaviour in library code"). The expectation hides that.
   - The module's doc (`reader_problem.rs:4-6`) still says "nothing but [`Timestamp::now`] reads a clock". That is true, but it presents a function only the tests call as part of the module.
   - Fix: move `Timestamp::now` into the tests, as a helper in a test module that both callers use. Then remove the expectation from `lib.rs` and the mention of `Timestamp::now` from the module's doc.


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
