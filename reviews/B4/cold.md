Commit: 67eebaed142a74490e158b36ef0d48fada9125a3
Verdict: fail

Cold review of slice B4 (`GET /v1/events/{seq}`, `GET /v1/events/wait/{seq}`, `GET /v1/health`) against Go `d9c89c7` (`/home/user/gotoes`), `MAPPING.md` area S "Reads by sequence, the wait and health (slice B4)", B1's Server row, and `TIDY.md` "2026-12-05, slice B4".

Rounds:
- Round 1 reviewed `1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646`: fail, findings 1 to 4.
- Round 2 reviewed `67e72f8bce488d0779f505c8da1ecb86b6c20464`: fail, findings 1 to 4 fixed, new finding 5.
- This round reviews `67eebaed142a74490e158b36ef0d48fada9125a3`. It checks the fix (`git diff 67e72f8 67eebae -- crates`) and everything new in it.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at `67eebae` exited 0 ("full gate passed"; 1957 tests passed).

## Earlier findings

### 1. A store error that is ready once the time limit had passed was answered 500, where Go answers 408. Status: fixed (round 2), and still holds.

At `crates/gotoes-server/src/routes/read.rs:87-95`, a store error is answered by its kind only while `started.elapsed() < limit`; otherwise it is 408 `wait_timeout`. This is Go's prototype's rule (`internal/eventserver/server.go:341-344`). `wait_tests.rs`, `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it`, now also asserts each answer's message.

### 2. `TIDY.md` B4 item 5 misstated Go's reading of a negative timeout. Status: fixed (round 2).

A negative `timeout_ms` is read as 0, as Go's `ParseDuration` accepts it. `TIDY.md` item 5 and the `MAPPING.md` row say so.

### 3. The doc comment of `event` overstated the Go stores' answer for a sequence below 1. Status: fixed (round 2).

### 4. The health tests named a Go test whose three states they did not cover. Status: fixed (round 2).

### 5. A cap near `Duration::MAX` and a `timeout_ms` above `i64::MAX` made the wait route panic (`Instant + Duration` overflow). Status: fixed.

- `read.rs:87-90` no longer adds the limit to an instant. It uses `tokio::time::timeout(limit, …)` and compares `started.elapsed() < limit`.
- Tokio 1.54.1's `timeout` computes `Instant::now().checked_add(duration)` and sets no timer when the sum overflows (`tokio/src/time/timeout.rs:86-98`), so it does not panic. With such a cap the wait is bounded only by the cap the application chose.
- `wait_tests.rs`, `given_the_longest_cap_and_timeout_then_the_wait_answers`, serves a cap of `Duration::MAX` with `timeout_ms=99999999999999999999` and gets 204, and a store error gives 500.

## New finding

### 6. The `MAPPING.md` wait row names `timeout_at`; the code uses `timeout` (truth of a statement)

- `MAPPING.md:433` says "The route awaits `wait_for_sequence` within that time (Tokio's `timeout_at`, which polls the wait once before it reads the clock, …)".
- Since `67eebae`, `read.rs:90` calls `tokio::time::timeout`, and the doc comment at `read.rs:75` says `timeout`.

The behaviour the row describes (the wait polled once first, so `timeout_ms=0` checks once) holds for both functions. But the row now names a function the route does not call, and round 2's switch to `timeout_at` was the cause of finding 5. Fix: write `timeout` in the row.

## Checked and found as stated

- The 408 after a late store error is measured from `started`, taken before `timeout` reads its own clock. The difference is the time of one `Instant::now()` call. It only means a store error that comes just at the limit is answered 408, which agrees with Go's "deadline has passed".
- The new test's `"the quote store refused: None"` is the stand-in store's own text (`read_support_tests.rs`), not a text of the route.
- No public item changed, and no `#[allow]` or `#[expect]` was added.
- The other checks of rounds 1 and 2 still hold at `67eebae`: public surface and idiom, `{seq}` reading, 404 `event_not_found`, the default and cap of `timeout_ms`, health statuses and `reasons: []` at each moment, and the snapshot append end to end.
