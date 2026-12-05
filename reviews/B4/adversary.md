Commit: 67eebaed142a74490e158b36ef0d48fada9125a3
Verdict: capped

# Test adversary, slice B4, round 2 (confirmation on the final commit)

History:
- Round 1 (`1cc2a8d`) failed on four survivors, S1 to S4.
- Round 2 (`67e72f8`) refused all four and passed.

This confirmation reviews `67eebae`. Since `67e72f8` (`git diff 67e72f8 67eebae -- crates`):
- the wait uses `tokio::time::timeout(limit, ..)`;
- a store error is answered by its kind only while `started.elapsed() < limit`;
- the late-error test asserts the route's 408 message;
- `given_the_longest_cap_and_timeout_then_the_wait_answers` is new.

Each attempt was applied in a scratch worktree at `67eebae` and run with `timeout 900 cargo nextest run -p gotoes-server --no-fail-fast`. All 224 tests pass on the unchanged commit. All diffs below are to `crates/gotoes-server/src/routes/read.rs`.

## Attempts the tests refused

| Attempt | Diff | Caught by |
|---|---|---|
| `<=` in the comparison | `if started.elapsed() < limit` -> `if started.elapsed() <= limit` | `wait_tests::given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` |
| The comparison removed (every store error by its kind) | `Ok(Err(error)) if started.elapsed() < limit =>` -> `Ok(Err(error)) =>` | the same test; `given_a_timeout_of_zero_and_a_sequence_the_memory_store_has_not_assigned_then_it_is_wait_timeout` |
| The system clock | `let started = Instant::now();` -> `let started = std::time::Instant::now();` | `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` |
| Only a zero limit makes a store error 408 | `if started.elapsed() < limit` -> `if !limit.is_zero()` | `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` |
| The deadline added to an instant again | `if started.elapsed() < limit` -> `if Instant::now() < started + limit` | `given_the_longest_cap_and_timeout_then_the_wait_answers` (overflow panic) |
| `timeout_at(started + limit, ..)` | in place of `timeout(limit, ..)` | `given_the_longest_cap_and_timeout_then_the_wait_answers` |
| A late store error answered 408 with the store's text | `Ok(Err(error)) => Err(ErrorBody::new(ErrorKind::WaitTimeout, error.to_string()))` before `Err(_) =>` | `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` (now asserts the message) |

## Survivor of class (a)

### V1. The late-error check compares with the requested time, not the limit (class a)

```diff
-            Ok(Err(error)) if started.elapsed() < limit => {
+            Ok(Err(error)) if requested.is_none_or(|r| started.elapsed() < r) => {
                 Err(store_error_body(&error, Request::Single))
             }
```

No test caught it. Every late-error case in `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` gives a `timeout_ms` under the cap, so `requested == limit` there.

When a store error comes once the limit has passed, this variant answers it by its kind (e.g. 500 `internal`) instead of 408 `wait_timeout`, which MAPPING.md requires. It does so in two cases:
- the request gives no `timeout_ms`, the commonest request, which waits the 5 s default;
- the request asks for more than the cap.

That a store error comes exactly at the limit is a realistic case. Go's PostgreSQL store's own wait deadline is 5 s, the same as `DEFAULT_WAIT_TIMEOUT`. On Tokio, `timeout` polls the wait before its own timer, so an error and the deadline at the same instant reach the `Ok(Err(_))` arm. The 250/250 row of the test shows this.

Using the requested value where the capped one belongs is the same careless mistake as round 1's S2.

Test that would refuse it: rows in `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it`:
- no `timeout_ms`, with the store `Wait::FailsAfter(DEFAULT_WAIT_TIMEOUT)`, expecting 408 `wait_timeout`;
- `timeout_ms` above the cap (e.g. `cap(1)`, `timeout_ms=5000`, `Wait::FailsAfter(1 s)`), expecting 408.

## Class (c) variants that passed

### V2. The late-error check bounded by the default (class c)

```diff
-            Ok(Err(error)) if started.elapsed() < limit => {
+            Ok(Err(error)) if started.elapsed() < limit.min(gotoes_protocol::DEFAULT_WAIT_TIMEOUT) => {
```

No test caught it. With a limit above 5 s, a store error that comes after 5 s but before the limit is answered 408, not by its kind. TIDY.md B4 item 3 states the opposite: a client asking for 10 s from a store whose deadline is 5 s gets 500 after 5 s. I class it (c) because writing it takes a deliberate second bound that nothing in the code calls for.

Test that would refuse it: `timeout_ms=10000`, the store `Wait::FailsAfter(6 s)`, expecting 500 `internal` with the store's text after 6 s.

## Verdict

Capped. This is round 2, the last. One class (a) variant, V1, still passes.

## Entries for TIDY.md

- `reviews/B4/adversary.md`, V1, class (a): the wait's late-error check can compare the elapsed time with the requested `timeout_ms` in place of the capped limit, and no test refuses it. Test needed: in `wait_tests::given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it`, a row with no `timeout_ms` and a store failing at `DEFAULT_WAIT_TIMEOUT`, and a row with `timeout_ms` above the cap and a store failing at the cap, each expecting 408 `wait_timeout`.
