Commit: 9fef48a1b377231c52b92be5591173ecd6704f7c
Verdict: fail

Cold review of slice E8 at `9fef48a` against base `b761659`. The Go reference is `gotoesdev/gotoes` at `d9c89c7`, in `postgresstore/`.

I ran `scripts/check full` once at `9fef48a`, and it exited 0. I also ran the E8 tests twice, filtered to `unreachable_tests`, `reconnect_tests`, `not_ready_tests`, `hold_window_tests`, `endpoint::tests`, `endpoint_tests` and `proxy_tests`. All 31 passed both times.

I checked these against Go and found they match:
- the texts of `PrimaryUnavailable` (`endpoint.go:80-113`, `read_only.go:19-26`);
- where each refusal goes: `AddEvent`, `AddEventBatch`, `AppendEventFromSnapshot`, `EraseAggregateEvents`, `EraseExpiredEvents` before the batch-size check, `GetEventBySeq`, a historical query with and without `from_primary`, and `WaitForSequence`. Live queries are not refused;
- `isUnreachable` and `serverNotAcceptingConnections`, mapped onto slice P2's `is_unreachable`;
- `recordDown`, which keeps the outage's `since`, and `recordReachable`, which marks writes refused with source start;
- the reconnect's order: mark up, then the health; mark down, then the health;
- the not-ready reader: `startWhenReachable`, then the problem reset and `problemEnded(problemDelivery)`, then `startFailure` handled first;
- `listenAgainAfterStartup`, which hands `ListenFailed` to the warning handler at stage `AtStart` and retries;
- `fixOpenBound`, with its three cases and its text;
- `awaitReader` before `startLive`, with `ended` checked first.

The `tidy:` commit `8e750e3` changes only the three serde entries in `Cargo.lock`.

## Findings

1. **A deferred start's failed step loses Go's step text** (`crates/gotoes-postgres/src/store/run.rs:129`).
   - **Rust:** `start_retried` takes `Err((_, failure)) => failure`. It drops the `StartStep` and hands the bare `ReadError` to `handle_read_failure`.
   - **Go:** `startup` wraps the step before `startWhenReachable` hands the error to `handleReadFailure`. A proof failure is `prove contiguity of <table>: <err>` (`shared_reader.go:134`). A prefill failure is `prefill the buffer of <table>: <err>` (`shared_reader.go:142`).
   - **What differs:** for a reader whose endpoint was down at `start`, the reader failure handler gets a different cause, and so does its log message. The health's `reader_failing` detail differs too (`describeFirstFailure` writes the first failure's error). So does the `reader_stopped` text of an unrecoverable proof failure.
   - **The same steps at `start` are right:** `error/start.rs:148-163` writes `{step} of {table_name}: ` for `StartError::Reader`.
   - **Not tested:** no test reaches a failed deferred step, so the gate does not see this.

2. **The public documentation does not say what `start` and the refused calls now do.**
   - **`PostgresStore::start`** (`crates/gotoes-postgres/src/postgres_store.rs:154-174`):
     - It still says `start` checks within 10 s, loads the persisted watermark, proves, prefills, opens the `LISTEN` connection and starts the reader. Its `# Errors` says `StartError` says which step failed.
     - It does not say what happens when the checks cannot reach the endpoint or get no reply within 10 s. `start` then returns `Ok(())` with none of those steps done. The endpoint is marked down, and the health is `Degraded` with `primary_unreachable`. The store retries the endpoint, and writes and primary reads are refused with `Error::PrimaryUnavailable` until it is up.
     - Go's `Start` documents all of this (`lifecycle.go:49-56`). A caller reading the Rust doc expects a `StartError` for a server that does not answer.
   - **`erase_aggregate_events`** (`postgres_store.rs:263-266`): its `# Errors` names only `Error::Erase`.
   - **`wait_for_sequence`** (`postgres_store.rs:211-216`): names only the `WaitTimeout` read error.
   - **The other refused methods:** `add_event`, `add_event_batch`, `event_by_seq`, `append_event_from_snapshot` and historical `query_events` have no word of the refusal.

3. **A code comment says the pool's time-out is the check's deadline** (`crates/gotoes-postgres/src/endpoint/reach.rs:12-15`). It describes `PoolError::Timeout` as "the check's deadline passing while it waited for the pool, the pool's time-out".
   - **What the time-out really is:** the pool's only time-out is `PostgresStoreBuilder::connection_wait`, the application's bound on waiting for a free connection. Its default is none (`MAPPING.md:899`). The check's deadline is the separate 10 s `START_CHECK_DEADLINE`, which `check_endpoint` gives `no reply` for.
   - **What follows:** an application that sets `connection_wait` below 10 s, with its pool busy at `start`, gets the primary marked down after that wait. Go would wait up to 10 s, or, if the caller's own deadline ended first, fail `Start` (`endpoint_checks.go:324`).
   - **Already approved:** the row maps the pool's time-outs onto Go's `DeadlineExceeded` of the check. That mapping is approved, and I do not reopen it. The comment should say what the time-out is.

4. **A check can start after `close` aborted the check in flight, and then outlives `close`** (`crates/gotoes-postgres/src/store/lifecycle.rs:238-239`, `store/endpoint.rs:117-121`).
   - **The race:** `close` asks the reader's tasks to abort, then takes and aborts the check in flight. Only after that does it await the tasks. A reconnect task already being polled on another worker runs until its next `await`. In that window it can pass `claim_check` after `abort_check` has run and spawn a new check task, which nothing aborts.
   - **What survives:** that check then runs its schema and role queries on the pool after `close`. Against a server that does not reply, it never ends.
   - **What the docs say:** the documentation of `Endpoint::check` says `close` aborts the check in flight (`endpoint.rs:49-51`). `CloseOnDrop` (`lifecycle.rs:216-221`) does not abort a check at all.
   - **Severity:** low. The window is narrow and Go has no drop. Running `abort_check` after the tasks have ended would close the window.

5. **The order of the endpoint conditions in `Health::reasons` differs from Go** (`crates/gotoes-postgres/src/health/evaluate.rs:84-91`). Latent: it is not observable in this slice.
   - **Rust:** `held_reasons` puts `PrimaryUnreachable` and `EndpointCheckFailed` after `WritesRefused` and before `HoleOpen` and `CheckpointsNotAdvancing`.
   - **Go:** `heldReasons` adds them after `HoleOpen`, `CheckpointsNotAdvancing` and `NotStreamingFromPrimary` (`health_evaluate.go:53-65`).
   - **Why it is not seen yet:** the endpoint is down only before the reader has started, and only the reader records a hole or a checkpoint lag, so the reasons cannot hold together yet. Phase G's replica conditions can hold beside a hole.
   - **The doc comment:** it says Go's `heldReasons` "less the replica and missed-read conditions", which implies Go's order.

6. **Two Go tests the E8 test row lists as ported are named by no Rust test** (`MAPPING.md:1023`). The row lists `endpoint_check_wait_internal_test.go` as ported, with only `awaitCheck`'s race left out. These two Go tests are not named in any Rust comment, and the row does not list them as not ported:
   - `TestAwaitCheck_GivenNoResultWhenTheDeadlinePasses_ThenItReturnsNoReplyNamingTheEndpoint`. The never-replying start test in `unreachable_tests.rs` covers its behaviour.
   - `TestAwaitCheck_GivenTheCallersContextEnded_ThenItReturnsThatError`. It has no Rust form: dropping the future ends the call.

   `CLAUDE.md` asks that a ported test name its Go test. Either the never-replying start test should name the first, or the row should list both as not ported.

## Not findings

- **Concurrent `start` and `close`:** a `start` whose checks mark the endpoint down and which then loses to a concurrent `start` or `close` leaves the endpoint down with no reconnect task, so writes stay refused. Go's `Start` has the same race (`lifecycle.go`: `checkEndpointsAtStart` before `installSharedReader`, and `begin` reconnects only for its own install). It is not the port's.
- **The abandoned check:** its lack of a deadline matches Go's `claimCheck` design and the approved row.
