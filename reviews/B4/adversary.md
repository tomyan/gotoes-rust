Commit: 1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646
Verdict: fail

# Test adversary, slice B4, round 1

Base `9eca694`. Each attempt was applied in a scratch worktree at `1cc2a8d` and run with `timeout 900 cargo nextest run -p gotoes-server --no-fail-fast` (219 tests; all pass on the unchanged commit).

## Survivors

### S1. The health is read once, when the router is built (class a)

```diff
--- a/crates/gotoes-server/src/server.rs
+++ b/crates/gotoes-server/src/server.rs
     pub fn into_router(self) -> Router {
+        let cached = self.shared.store.health();
         Router::new()
 ...
-            .route("/v1/health", get(health::<S>).head(not_found))
+            .route("/v1/health", get(move || { let h = cached.clone(); async move { crate::routes::health_of(&h) } }).head(not_found))
--- a/crates/gotoes-server/src/routes/health.rs
+++ b/crates/gotoes-server/src/routes/health.rs
+pub(crate) fn health_of(health: &gotoes::Health) -> Response {
+    let status = match health.state {
+        HealthState::Ok | HealthState::Degraded => StatusCode::OK,
+        HealthState::Failed => StatusCode::SERVICE_UNAVAILABLE,
+    };
+    json_response(status, &HealthResponse::from(health))
+}
```
(and `health_of` re-exported from `routes.rs`.)

No test caught it. Every health test uses a store whose health is fixed for its whole life (`Reading::health` is a plain `Health`; `MemoryStore` is always `ok`). MAPPING.md says the health is "read on each request". With this variant the route reports the health the store had at start-up forever, so a store that becomes `failed` keeps answering 200 `ok` and a load balancer never takes it out. An author could plausibly make this mistake.

Test needed: a store whose health can be changed (e.g. `Reading` holding `Mutex<Health>`); GET `/v1/health` gives 200 `ok`, the health is set to `failed`, and a second GET on the same router gives 503 `failed`.

### S2. The 408 message names the time asked for, not the time waited (class a)

```diff
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
                 format!(
                     "sequence {seq} was not visible to queries within {} ms",
-                    limit.as_millis()
+                    requested.unwrap_or(limit).as_millis()
                 ),
```

No test caught it. Only `given_a_wait_that_does_not_end_then_it_is_wait_timeout_at_the_time_asked` checks the message, and there the request is under the cap. When a client asks for more than the cap (e.g. `timeout_ms=120000` with the default 60 s cap), the body says "within 120000 ms" after 60 s. For `timeout_ms` above `i64::MAX` it gives the milliseconds of `Duration::MAX`. Applications can send a request above the cap, and the message is then false. Writing the requested value instead of the capped one is an easy careless mistake.

Test needed: in `given_a_timeout_above_the_cap_then_the_wait_is_the_cap`, assert the message (`... within 60000 ms` for `timeout_ms=600000`; `... within 2000 ms` for the `i64::MAX` case). Also assert it in `given_no_timeout_then_the_wait_is_the_protocols_default`.

### S3. A `timeout_ms` above `i64::MAX` is read as the default, not as the cap (class b)

```diff
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
-        Err(IntErrorKind::PosOverflow) => return Ok(Some(Duration::MAX)),
+        Err(IntErrorKind::PosOverflow) => return Ok(None),
```

No test caught it. `given_a_timeout_above_the_largest_integer_then_the_wait_is_the_cap` uses `cap(3)`, which is below the 30 s default, so the default capped and the cap capped give the same 3 s. Under the default limits (60 s cap), such a request waits 30 s, not the 60 s that MAPPING.md and TIDY.md B4 item 5 state. Only values above `i64::MAX` ms reach this branch, which is outside realistic use. Mapping overflow to "no value" is an ordinary careless mistake, not a contrived edit.

Test needed: the same paths with a cap above the default (`cap(60)` or `RequestLimits::default()`), expecting a wait of exactly 60 s.

### S4. A `timeout_ms` below `i64::MIN` is refused as "not an integer" (class b)

```diff
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
         Err(IntErrorKind::PosOverflow) => return Ok(Some(Duration::MAX)),
-        Err(IntErrorKind::NegOverflow) => i64::MIN,
         Err(_) => return Err(refused(format!("timeout_ms {text:?} is not an integer"))),
```

No test caught it. `/v1/events/wait/7?timeout_ms=-9223372036854775809` is still 400 `invalid_request`, but the message is now `timeout_ms "-9223372036854775809" is not an integer` and not `timeout_ms must be 0 or above; it is -9223372036854775809`. The kind and status do not change; only the text does, and only for an input outside realistic use. `given_a_negative_timeout_then_the_refusal_says_so` checks the message for `-250` and `-0` only.

Test needed: add `-9223372036854775809` to `given_a_negative_timeout_then_the_refusal_says_so` and assert the "must be 0 or above" message.

## Attempts the tests refused

| Attempt | Diff (in `crates/gotoes-server/src/`) | Caught by |
|---|---|---|
| `degraded` answered 503 | `health.rs`: `Ok => OK, Degraded \| Failed => SERVICE_UNAVAILABLE` | `health_tests::given_each_state_then_the_status_is_200_or_503` |
| A store's wait error answered 408 `wait_timeout` | `read.rs`: `waited.map_err(\|_\| ErrorBody::new(ErrorKind::WaitTimeout, ..))` | `wait_tests::given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal`; `reads` `read::given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal` |
| `timeout_ms=0` read as the default | `read.rs`: `if value.is_empty() \|\| value == b"0"` | `wait_tests::given_a_timeout_of_zero_then_the_wait_is_checked_once` |
| No `timeout_ms` waits the cap, not the default | `read.rs`: `requested.map_or(cap, \|r\| r.min(cap))` | `wait_tests::given_no_timeout_then_the_wait_is_the_protocols_default`, `given_an_empty_timeout_then_the_wait_is_the_protocols_default` |
| `-0` refused only as the literal `-0` | `read.rs`: `if text == "-0"` | `read_tests::given_a_segment_that_is_not_an_integer_then_it_is_invalid_request` (`-000`); `wait_tests::given_a_timeout_that_is_not_an_integer_of_zero_or_above_then_it_is_invalid_request` (`-00`) |
| No check of an event above `MAX_SEQUENCE` | `read.rs`: `may_issue` check removed | `read_tests::given_an_event_above_the_highest_sequence_then_it_is_internal` |
| A wait for a sequence below 1 answered 404 `event_not_found` | `read.rs`: `EventNotFound { sequence: 0 }` in place of `refused(..)` | `wait_tests::given_a_sequence_that_is_not_one_or_above_then_it_is_invalid_request` |

I also checked the following by reading the tests, without running a variant. Each would be refused by the test named:
- `{seq}` read with whitespace trimmed: `%207` and `7%20` in `given_a_segment_that_is_not_an_integer_then_it_is_invalid_request`.
- `timeout_ms` parsed as `u64`: the `-250` message in `given_a_negative_timeout_then_the_refusal_says_so`.
- The parameter name compared unescaped: `timeout%5Fms` in `given_a_timeout_written_as_go_reads_a_query_string_then_it_is_read`.
- `HEAD` served on any of the three routes: each route's `given_another_method_then_it_is_not_found`.
- The time limit counted in seconds: the 250 ms wait.
- A constant health: each state is checked with its body.
- The cap ignored: `given_a_cap_below_the_default_then_it_lowers_the_default` and `given_a_timeout_above_the_cap_then_the_wait_is_the_cap`.

## Class (c) variants that passed

None.

## Verdict

Fail (round 1). Class (a) survivors S1 and S2, and class (b) survivors S3 and S4, each need the test named under it.
