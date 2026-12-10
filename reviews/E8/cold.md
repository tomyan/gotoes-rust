Commit: 5ba298b8816a4b6a7148bfc724ecc84885630d0f
Verdict: pass

Confirm pass of slice E8's cold review. The first pass was at `9fef48a1b377231c52b92be5591173ecd6704f7c` and failed with six findings. This pass reads `git diff 9fef48a 5ba298b`, which holds commits `0d534ff`, `8818093` and `5ba298b`. The Go reference is `gotoesdev/gotoes` at `d9c89c7`.

I ran `scripts/check full` once at `5ba298b`, and it exited 0. I also ran a targeted `cargo nextest` filter over `unreachable_tests`, `reconnect_tests`, `not_ready_tests`, `endpoint::tests`, `run::tests`, `reader_step_tests` and `health::tests`. All 87 tests passed.

## Earlier findings

1. **A deferred start's step text: resolved.**
   - **The fix:** `store/run.rs` `step_failure` wraps a failed proof or prefill as the new crate-private `ReadFailure::StartStep`. It is written `<step> of <table>: <cause>`, which is Go's `prove contiguity of %s: %w` and `prefill the buffer of %s: %w` (`shared_reader.go:134,142`). A failed watermark load is returned as it is, as Go returns it (`shared_reader.go:126-128`).
   - **The recoverable proof failure:** it still comes back from `start_steps` as `Ok(Some(..))`, unwrapped. That matches Go, whose `startFailure` holds the raw error (`shared_reader.go:136-140`).
   - **Classification sees through the wrapper, as Go's `errors.As` does:**
     - `source()` is the inner error, so the SQLSTATE walk in `is_unrecoverable_read` reaches the server's code;
     - `is_malformed_checkpoint` unwraps it (`error/read/class.rs`);
     - `reader_step` unwraps it, so a fill is still `ReaderStep::Fill`.
   - **`kind()`:** it stays `Other`, as for every other read failure.
   - **Tests:** the texts are checked in `run/tests.rs` and `reader_step_tests.rs`. The recoverable case is checked against a database in `reconnect_tests.rs`.

2. **The public documentation: resolved.**
   - **`PostgresStore::start`** now says that an endpoint the checks cannot reach does not fail it. It names the cases: a refused or lost connection, a server not taking connections, no reply within 10 s on the store's clock. It says `start` then returns `Ok(())` with health `Degraded` by `primary_unreachable`, and that the store retries 1 s later, doubling to a minute. It says the reader starts once the checks pass and live streams wait for it, and that until then calls are refused with `Error::PrimaryUnavailable`.
   - **`add_event`, `add_event_batch`, `query_events`, `event_by_seq` and `wait_for_sequence`** each name the refusal.
   - **`erase_aggregate_events`** names it under `# Errors`; it moved unchanged otherwise to `postgres_store/erase.rs`.

3. **The comment in `reach.rs`: resolved.** `endpoint/reach.rs:14-17` now says the time-out is the pool's own, the store's `connection_wait` or a time-out of making a connection. It maps it onto Go's `context.DeadlineExceeded`, as the approved row does. The sentence is ungrammatical ("while the check waited for a connection the pool's own time-out") but no longer says anything false.

4. **A check that outlives `close`: resolved.**
   - **The fix:** `Endpoint::close_checks` aborts the check in flight and leaves the endpoint's check state `Closed`, under the same lock that `claim_check` takes. A reconnect still being polled after `close` can no longer claim a check: `claim_check` returns `false`, and `check_endpoint` answers `no reply` without spawning one.
   - **The drop path:** `CloseOnDrop` calls `close_checks` too. Only the store's own parts carry a non-empty `CloseOnDrop` (`store.rs:162,180`), so a task's handle dropping does not close checks.
   - **Test:** `endpoint/tests.rs` covers it.

5. **The order of `Health::reasons`: resolved.** `health/evaluate.rs` `held_reasons` now has `PrimaryUnreachable` and `EndpointCheckFailed` after `HoleOpen` and `CheckpointsNotAdvancing`. That is Go's relative order (`health_evaluate.go:53-65`), less the replica and missed-read conditions that are phase G's.

6. **The test row in `MAPPING.md`: resolved.** The E8 test row now says:
   - `TestAwaitCheck_GivenNoResultWhenTheDeadlinePasses_*` is checked by the never-replying start's test, whose comment now names it.
   - `TestAwaitCheck_GivenTheCallersContextEnded_*` is not ported, with its reason: a Go context is a dropped future here.

## New

Nothing that changes behaviour, the public API or the truth of a statement.

- **The fidelity review's fixes:** these are the from-primary refusal test and `TestStart_GivenAListenerThatCannotConnect_WhenItCanAgain_*`, now ported in `reconnect_tests.rs`. They are test code and `TIDY.md` item 4, and they match Go.
- **The new check in `live_tests::start`:** it asserts that a store whose `start` succeeded is no longer `NotStarted`. It is test code.
- **The public surface:** `public-surface.txt` changes only by the `EraserStore` impl moving files and the crate-private `impl ReadError` moving to `error/read/class.rs`. There is no new public item.
- **The removed assertion:** the assertion that a new check can be claimed after `close` was removed from `reconnect_tests.rs`. It now contradicts `close_checks` by design, and `endpoint/tests.rs` covers that the in-flight check is aborted.
