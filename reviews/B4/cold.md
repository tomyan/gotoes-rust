Commit: 6ebf3908d033772d46d237878818c6a9d87df086
Verdict: pass

Cold review of slice B4 (`GET /v1/events/{seq}`, `GET /v1/events/wait/{seq}`, `GET /v1/health`) against Go `d9c89c7` (`/home/user/gotoes`), `MAPPING.md` area S "Reads by sequence, the wait and health (slice B4)", B1's Server row, and `TIDY.md` "2026-12-05, slice B4".

Rounds:
- Round 1 reviewed `1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646`: fail, findings 1 to 4.
- Round 2 reviewed `67e72f8bce488d0779f505c8da1ecb86b6c20464`: fail, new finding 5.
- Round 3 reviewed `67eebaed142a74490e158b36ef0d48fada9125a3`: fail, new finding 6.
- This round reviews `6ebf3908d033772d46d237878818c6a9d87df086` (`git diff 67eebae 6ebf390 -- . ':!reviews'`). The only changes are one word of the `MAPPING.md` wait row and a new test in `wait_tests.rs`. `read.rs`, `TIDY.md` and `public-surface.txt` are unchanged since `67eebae`.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at `6ebf390` exited 0 ("full gate passed"; 1958 tests passed).

## Earlier findings

### 1. A store error that is ready once the time limit had passed was answered 500, where Go answers 408. Status: fixed (round 2), and still holds.

At `crates/gotoes-server/src/routes/read.rs:87-95`, a store error is answered by its kind only while `started.elapsed() < limit`; otherwise it is 408 `wait_timeout`. This is Go's prototype's rule (`internal/eventserver/server.go:341-344`).

### 2. `TIDY.md` B4 item 5 misstated Go's reading of a negative timeout. Status: fixed (round 2).

### 3. The doc comment of `event` overstated the Go stores' answer for a sequence below 1. Status: fixed (round 2).

### 4. The health tests named a Go test whose three states they did not cover. Status: fixed (round 2).

### 5. A cap near `Duration::MAX` and a `timeout_ms` above `i64::MAX` made the wait route panic. Status: fixed (round 3), and still holds.

The route uses `tokio::time::timeout`, which uses `checked_add` (`tokio/src/time/timeout.rs:86-98`, Tokio 1.54.1), and compares elapsed time with the limit. `given_the_longest_cap_and_timeout_then_the_wait_answers` covers it.

### 6. The `MAPPING.md` wait row named `timeout_at` where the code uses `timeout`. Status: fixed.

`MAPPING.md:433` now says "Tokio's `timeout`", as `read.rs:90` calls it.

## New in this round

The test `wait_tests.rs`, `given_a_store_error_then_it_is_measured_against_the_limit_the_route_waits`, is test-only and checks what the row and `TIDY.md` B4 item 3 state. On the paused clock:
- A store error at 5 s with the default limit is 408 at 5000 ms.
- With `timeout_ms=5000` and a cap of 1 s, a store error at 1 s is 408 at 1000 ms.
- With `timeout_ms=10000`, a store error at 6 s is 500 `internal`: item 3's case of a store whose own deadline is shorter than the route's.

No finding.

## Checked and found as stated (all rounds)

- Public surface and idiom: the only public change is the separate `impl` block that puts the `HealthReporter` bound on `into_router` alone, as the approved rows say.
- `{seq}` reading, 404 `event_not_found` with the sequence and Go's text, and `HEAD` and other methods giving 404 `not_found`.
- `timeout_ms`: the default, the cap, empty, overflow, negative read as 0, and `-0` and a repeated parameter refused.
- Health: 200 or 503 by state, and `reasons: []`, before start, while started and after close.
- The client's snapshot append works end to end.
- No `#[allow]` or `#[expect]` was added.
