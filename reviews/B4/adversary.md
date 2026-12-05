Commit: 67e72f8bce488d0779f505c8da1ecb86b6c20464
Verdict: pass

# Test adversary, slice B4, round 2

Round 1 reviewed `1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646` and failed it on four survivors: S1 and S2 (class a), S3 and S4 (class b). This round reviews `67e72f8`, the fixes being `git diff 1cc2a8d 67e72f8`.

Each attempt was applied in a scratch worktree at `67e72f8` and run with `timeout 900 cargo nextest run -p gotoes-server --no-fail-fast`. On the unchanged commit all 223 tests pass.

## Round 1's survivors, re-applied

| Survivor | Diff (in `crates/gotoes-server/src/`) | Now caught by |
|---|---|---|
| S1 (a): health read once, when the router is built | `server.rs`: `let cached = self.shared.store.health();` in `into_router`, and `/v1/health` answers `cached` (round 1's diff, unchanged) | `health_tests::given_the_stores_health_changes_then_the_next_request_reports_it` |
| S2 (a): 408 message names the time asked for | `read.rs`: `limit.as_millis()` -> `requested.unwrap_or(limit).as_millis()` | `wait_tests::given_a_timeout_above_the_cap_then_the_wait_is_the_cap` |
| S3 (b): `timeout_ms` above `i64::MAX` read as the default | `read.rs`: `PosOverflow => return Ok(Some(Duration::MAX))` -> `return Ok(None)` | `wait_tests::given_a_timeout_above_the_largest_integer_then_the_wait_is_the_cap` (the default-limits case) |
| S4 (b): `timeout_ms` below `i64::MIN` handled apart | The behaviour changed: a negative value now waits 0. Re-applied as `NegOverflow => return Err(refused("x"))` | `wait_tests::given_a_negative_timeout_then_the_wait_is_checked_once` |

## New attempts on the changed code

The changed code is the wait's deadline (`timeout_at`, and a store error after the deadline answered 408) and the negative `timeout_ms` read as 0.

| Attempt | Diff (in `crates/gotoes-server/src/routes/read.rs`) | Caught by |
|---|---|---|
| A store error exactly at the deadline answered by its kind | `if Instant::now() < deadline` -> `if Instant::now() <= deadline` | `wait_tests::given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` (the 250/250 case) |
| A store error always answered by its kind (round 1's behaviour) | `Ok(Err(error)) if Instant::now() < deadline =>` -> `Ok(Err(error)) =>` | `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it`; `given_a_timeout_of_zero_and_a_sequence_the_memory_store_has_not_assigned_then_it_is_wait_timeout` |
| A negative `timeout_ms` read as its absolute value | `u64::try_from(millis).unwrap_or(0)` -> `millis.unsigned_abs()` | `given_a_negative_timeout_then_the_wait_is_checked_once` |
| The deadline measured on the system clock, not Tokio's | `let started = std::time::Instant::now();` and guard `if started.elapsed() < limit` | `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` |

## A variant that passed and is not counted as wrong

A store error after the deadline is answered 408 with the store's text, not the route's.

```diff
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
             Ok(Err(error)) if Instant::now() < deadline => {
                 Err(store_error_body(&error, Request::Single))
             }
-            Ok(Err(_)) | Err(_) => Err(ErrorBody::new(
+            Ok(Err(error)) => Err(ErrorBody::new(ErrorKind::WaitTimeout, error.to_string())),
+            Err(_) => Err(ErrorBody::new(
```

No test caught it. `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` and `given_a_timeout_of_zero_and_a_sequence_the_memory_store_has_not_assigned_then_it_is_wait_timeout` check only the kind and status of that 408.

I do not count it as a wrong implementation, for these reasons:
- The status (408) and kind (`wait_timeout`) are still right.
- The text it gives is the store's own text (e.g. `sequence 999999 not yet available`), which is true.
- Neither `PROTOCOL.md` nor MAPPING.md fixes the message.
- Go's prototype answers this case with 408 and no body (`internal/eventserver/server.go:341-344`).

Round 1's S2 and S4 were counted because their text was false. This one's is not.

TIDY.md B4 item 8 does say the tests hold the route's texts. If the founder wants the message held here too, the test that would refuse it: in `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it`, assert the message `sequence 7 was not visible to queries within 250 ms` (and `within 0 ms`) for the 408 rows.

## Class (c) variants that passed

None.

## Verdict

Pass. All four of round 1's survivors are now refused, and no class (a) or (b) variant passes on `67e72f8`.
