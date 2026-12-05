Commit: 67e72f8bce488d0779f505c8da1ecb86b6c20464
Verdict: fail

Cold review of slice B4 (`GET /v1/events/{seq}`, `GET /v1/events/wait/{seq}`, `GET /v1/health`) against Go `d9c89c7` (`/home/user/gotoes`), `MAPPING.md` area S "Reads by sequence, the wait and health (slice B4)", B1's Server row, and `TIDY.md` "2026-12-05, slice B4".

- Round 1 reviewed `1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646` (diff `9eca694..1cc2a8d`) and failed with four findings.
- This is the confirm pass on `67e72f8bce488d0779f505c8da1ecb86b6c20464`. It reviews the fixes (`git diff 1cc2a8d 67e72f8`) and everything new in that diff.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at `67e72f8` exited 0 ("full gate passed"; 1956 tests passed). Round 1's gate at `1cc2a8d` also exited 0.

## Round-1 findings

### 1. A store error that is ready once the time limit has passed was answered 500, where Go answers 408. Status: fixed.

- `crates/gotoes-server/src/routes/read.rs:87-95` now waits with `timeout_at(deadline, …)`. It answers a store error by its kind only when `Instant::now() < deadline`; otherwise it answers 408 `wait_timeout`.
- This matches Go's prototype (`internal/eventserver/server.go:341-344`, `ctx.Err() == DeadlineExceeded` checked after the store's error). Go's context counts as expired from the deadline onwards, so the boundary agrees.
- Tests:
  - `wait_tests.rs`, `given_a_timeout_of_zero_and_a_sequence_the_memory_store_has_not_assigned_then_it_is_wait_timeout` covers the memory store at 0.
  - `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` covers 249/250 ms, 0/0 and 0/1 on the paused clock.
- The `MAPPING.md` wait row and `TIDY.md` B4 item 3 now state this. The fix brings in new finding 5.

### 2. `TIDY.md` B4 item 5 misstated what Go's prototype does with a negative timeout. Status: fixed.

- A negative `timeout_ms`, and one below `i64::MIN`, is now read as 0 (`read.rs:150-156`), as Go's `time.ParseDuration` accepts a negative duration and its context has then already expired.
- With the memory store this gives the same answers as Go: 204 for an assigned sequence, which the store returns whatever its context, and 408 for an unassigned one (finding 1).
- `-0` is still refused under decision 33.
- `TIDY.md` item 5 and the `MAPPING.md` row now say so. `wait_tests.rs`, `given_a_negative_timeout_then_the_wait_is_checked_once`, covers both answers.

### 3. The doc comment of `event` overstated the Go stores' answer for a sequence below 1. Status: fixed.

`read.rs:26-31` now names the PostgreSQL store's `ErrPrimaryUnavailable` case (`postgresstore/store.go:157-160`).

### 4. The health tests named a Go test whose three states they did not cover. Status: fixed.

- `health_tests.rs:51-71` and `tests/reads/health.rs:12-29` now read the health before `start`, while started and after `close`, through the route and through `Client`. This is what Go's `TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose` does (`memorystore/health_test.go:18-35`).
- The `MAPPING.md` Go-tests row says so.

## New findings

### 5. A configured cap near `Duration::MAX` and a `timeout_ms` above `i64::MAX` make the wait route panic (behaviour; a regression from round 1)

`crates/gotoes-server/src/routes/read.rs:87`:

    let deadline = Instant::now() + limit;

`tokio::time::Instant + Duration` is `std::time::Instant + Duration`, which panics with "overflow when adding duration to instant" when the sum does not fit. I confirmed this with a scratch program: `Instant::now() + Duration::MAX` panics.

How a request reaches it:
1. `requested_timeout` reads a positive `timeout_ms` above `i64::MAX` as `Duration::MAX` (`read.rs:152`).
2. `wait_timeout` lowers that only to the cap.
3. `RequestLimits::max_wait_timeout` is a public field that takes any `NonZeroDuration`, `Duration::MAX` included (`limits.rs:43`, `with_max_wait_timeout`, `limits.rs:72`).

So on a server whose cap is about 2^63 seconds or more (for example an application that writes "no cap" as `Duration::MAX`), `GET /v1/events/wait/1?timeout_ms=99999999999999999999` panics in the handler. The connection is dropped with no response, where the route should answer 408 at the cap or 204.

Round 1's `tokio::time::timeout(limit, …)` did not panic, because Tokio computes its deadline with `checked_add` and falls back to a far-future instant. No test covers a cap this large.

Fix: compute the deadline with `Instant::now().checked_add(limit)` and a fallback (as Tokio's `timeout` does), or keep `timeout` and compare the elapsed time with `limit` after a store error.

## Checked in the new diff and found as stated

- `TIDY.md` items 8 (the route's own texts are this port's; Go's prototype answers with its own texts in a body of another shape) and 9 (`FlexibleStore` tests have no Rust form, to add to the A2c row) are true:
  - item 8: `server.go:327-350`;
  - item 9: `internal/eventserver` has `TestFlexibleStore_WaitForSequence`.
- The test stand-in's `Wait::FailsAfter` and its `Mutex<Health>` are test-only code (`read_support_tests.rs`, under `#[cfg(test)]`).
- `tests/reads/read.rs` now also ports the second half of `TestClient_WaitForSequence` (a wait for the sequence plus 1000 fails with the store's text).
- No public item changed (`public-surface.txt` is unchanged from round 1), and no `#[allow]` or `#[expect]` was added.
- Round 1's other checks (public surface and idiom, `{seq}` reading, 404 `event_not_found`, the default and cap of `timeout_ms`, health statuses and `reasons: []`, the snapshot append end to end) still hold at `67e72f8`.
