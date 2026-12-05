Commit: 6ebf3908d033772d46d237878818c6a9d87df086
Verdict: pass

# Slice B4 fidelity review, round 4

History:
- Round 1 reviewed `1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646`: fail. Three Go tests were ported weaker than Go checks them and one was missing.
- Round 2 reviewed `67e72f8bce488d0779f505c8da1ecb86b6c20464`: pass. Every round-1 finding was resolved.
- Round 3 reviewed `67eebaed142a74490e158b36ef0d48fada9125a3`: pass. The change since round 2 is in `git diff 67e72f8 67eebae -- crates`, reviewed in "Round 3" below.
- Round 4 reviews `6ebf3908d033772d46d237878818c6a9d87df086`: pass. The change since round 3 is in `git diff 67eebae 6ebf390 -- . ':!reviews'`, reviewed in "Round 4" below. The round-2 text still holds at 6ebf390; one of its sentences is corrected (see Round 4).

## Round 4

- No library code changed since 67eebae.
- MAPPING.md's wait row: `timeout_at` became `timeout`, matching the code since 67eebae. The behaviour it describes is unchanged.
- New `wait_tests.rs::given_a_store_error_then_it_is_measured_against_the_limit_the_route_waits`, on the paused clock. It checks a store error against the limit the route actually uses:
  - an error at the 5 s default with no `timeout_ms` is 408, with the message naming 5000 ms;
  - with `timeout_ms=5000` and a 1 s cap, an error at 1 s is 408 naming 1000 ms;
  - with `timeout_ms=10000`, an error at 6 s, before the limit, is 500 `internal`.

  This follows the rule reviewed in rounds 2 and 3, as in Go's prototype (`server.go:340-347`): an error once the deadline has passed is 408, and before it the error's own kind. The first case is the one TIDY.md B4 item 3 describes: a store deadline equal to the route's own limit. No Go test covers it, and nothing in it goes against Go.
- No test was removed and no assertion loosened. `crates/gotoes-server/tests` and TIDY.md are unchanged.
- `cargo test -p gotoes-server` passes at 6ebf390 (235 tests, under 1 s, run with a timeout and 4 build jobs).
- Correction to the round-2 text: the route measures the time with `tokio::time::timeout(limit, ...)` and compares `started.elapsed()` with `limit` (since 67eebae). It no longer uses `timeout_at` with a deadline. The sentence below is changed to say so.

## Round 3

- `crates/gotoes-server/src/routes/read.rs`: the wait no longer computes `Instant::now() + limit`. It awaits `tokio::time::timeout(limit, ...)` and compares `started.elapsed() < limit` to decide between the store's error and 408. The behaviour is the same as at 67e72f8:
  - an error strictly before the limit is answered by its kind;
  - an error at or after the limit is 408, as Go's prototype answers once `ctx.Err() == context.DeadlineExceeded` (`server.go:340-347`);
  - a limit of 0 polls once and answers 408 on an error (`0 < 0` is false).
  
  The change removes an overflow when the cap is `Duration::MAX`.
- `wait_tests.rs::given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` now also asserts each message exactly: `sequence 7 was not visible to queries within N ms` for 408, and the stand-in's text for 500. That is stronger than before.
- New `wait_tests.rs::given_the_longest_cap_and_timeout_then_the_wait_answers`: with a `Duration::MAX` cap and a `timeout_ms` above `i64::MAX`, a wait that returns `Ok` is 204 and an immediate store error is 500 `internal`. This is new behaviour covered by MAPPING.md's wait row (above `i64::MAX` read as the cap) and section 11's cap. No Go test covers it, and nothing contradicts Go.
- No test was removed and no assertion loosened: the diff under `crates` only adds assertions and a test. `crates/gotoes-server/tests`, MAPPING.md and TIDY.md are unchanged since 67e72f8.
- `cargo test -p gotoes-server` passes at 67eebae (234 tests, under 1 s, run with a timeout and 4 build jobs).

# Round 2 (67e72f8; still holds at 6ebf390, with the correction above)

Base `9eca694`; Go reference `gotoesdev/gotoes` `d9c89c7`. Round 1 reviewed
`1cc2a8d6b3e3b9a37fabed3dec60d954a7ba6646` and failed it. This round reviews
the fixes in `git diff 1cc2a8d 67e72f8`. `cargo test -p gotoes-server` passes
at `67e72f8` (233 tests, under 1 s, run with a timeout and 4 build jobs).

## Go tests in scope

| Go test | Rust test at 67e72f8 | Round 1 | Round 2 |
|---|---|---|---|
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence` | `routes::wait_tests::given_an_appended_sequence_then_it_is_204_with_no_body`; `tests/reads/read.rs::given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails` | ported | ported |
| `internal/eventserver/server_test.go` `TestServer_WaitForSequence_Timeout` (999999 with a 100 ms limit: 500, message contains `sequence 999999 not yet available`) | `routes::wait_tests::given_a_sequence_the_memory_store_has_not_assigned_then_it_is_its_refusal` (`assert_eq!` on the whole message); `tests/reads/read.rs::given_a_sequence_the_memory_store_has_not_assigned_then_the_client_has_its_refusal` (`Internal`, `Other`, text contains `sequence 999999 not yet available`) | weakened (only `999999` checked) | **ported**: both now check the store's text, and the route test checks it exactly |
| `internal/eventclient/client_test.go` `TestClient_WaitForSequence` (the wait for the appended seq returns; the wait for `seq+1000` errors) | `tests/reads/read.rs::given_an_appended_sequence_then_the_wait_returns_and_a_later_one_fails` | weakened (second half absent) | **ported**: after one append it waits for `seq+1000` (1001) and asserts an error containing `sequence 1001 not yet available`, which is more than Go's `require.Error` |
| `internal/testutil/eventstore_test.go` `TestWaitForSequence`, subtest memory-client-server (wait for the appended seq; wait for `seq+1000` within 100 ms errors) | same test, which names it; the client's wait limit is 100 ms (`Settings::with_wait_timeout`) | missing | **ported**. MAPPING.md's Go-tests row now names it. The postgres-client-server subtest is phase E (MAPPING.md B4 row "Not ported") |
| `memorystore/get_by_seq_test.go` `TestGetEventBySeq_GivenAStoredEvent_WhenReadBySequence_ThenReturnsIt` | `routes::read_tests::given_a_stored_event_then_it_is_the_event_object_the_store_holds`; `tests/reads/read.rs::given_a_stored_event_then_the_client_reads_the_event_the_store_holds` | ported | ported (unchanged) |
| `memorystore/get_by_seq_test.go` `TestGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound` | `routes::read_tests::given_a_sequence_no_event_has_then_it_is_event_not_found_with_the_sequence`; `tests/reads/read.rs::given_a_sequence_no_event_has_then_the_client_has_event_not_found` | ported | ported (unchanged) |
| `memorystore/get_by_seq_test.go` `TestGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound` | `routes::read_tests::given_an_expired_event_then_it_is_event_not_found` | ported | ported (unchanged) |
| `memorystore/health_test.go` `TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose` | `routes::health_tests::given_a_memory_store_then_it_is_ok_with_reasons_written_as_an_empty_array` (before start, after `start`, after `close`; exact body each time); `tests/reads/health.rs::given_a_memory_store_then_the_client_reads_ok_with_no_reasons_before_start_while_started_and_after_close` | weakened (unstarted state only) | **ported**: all three states, through the route and through the client |
| PostgreSQL store's wait over HTTP and its own 5 s deadline | none | not applicable | not applicable: MAPPING.md B4 Go-tests row, "Not ported ... (phase E)"; TIDY.md B4 item 3 |

## Go tests touching the same calls, outside this slice

| Go test | Status |
|---|---|
| `memorystore/store_extended_test.go` `TestStore_WaitForSequence` | store-level, ported in `crates/gotoes-memorystore/src/traits/tests.rs` (not this slice) |
| `memorystore/payload_unregistered_test.go` `TestGetEventBySeq_GivenASchemaTypeTheRegistryCannotDecode_...` | not applicable: MAPPING.md payload row ("no Rust form at the store") |
| `internal/eventclient/unsupported_test.go` `TestClientGetEventBySeq_GivenNoHTTPEndpoint_...` | client slice K1 (MAPPING.md K1 Go-tests row), not this slice |
| `internal/eventserver/flexible_store_test.go` `TestFlexibleStore_WaitForSequence`; `flexible_store_infrastructure_test.go` (`GetEventBySeq` through `FlexibleStore`) | `FlexibleStore` has no Rust form (MAPPING.md, "Payload typing (slice A2c)"). The gap predates B4. TIDY.md B4 item 9 now records it, to be added to that MAPPING row. Not counted against the slice. |
| `authorise/client_test.go` `TestClient_GivenOutOfScopeSequence_WhenGettingEventBySequence_ThenReturnsNotFound` | authorisation, phase C |

## The behaviour changed since round 1

I checked both changes against `internal/eventserver/server.go:324-351` and
`memorystore/store.go:150-161`:

- **A store error after the time limit has passed is 408.** Go builds `context.WithTimeout`, calls the store, and on any error answers 408 when `ctx.Err() == context.DeadlineExceeded`, and 500 otherwise. The route now answers 408 for an error once the limit has passed, and the store's kind before it. At 67e72f8 it checked this with `timeout_at` and `Instant::now() >= deadline`; since 67eebae it uses `timeout(limit, ...)` and `started.elapsed() >= limit`, with the same behaviour. Tests:
  - `given_a_store_error_then_it_is_its_kind_before_the_limit_and_wait_timeout_at_it` checks errors at 249/250 ms with a 250 ms limit, at 0/0 and at 0/1, on the paused clock.
  - `given_a_timeout_of_zero_and_a_sequence_the_memory_store_has_not_assigned_then_it_is_wait_timeout` checks the memory store with a limit of 0.

  This matches Go: with `timeout=0s`, Go's context is already past its deadline, the memory store returns its error, and Go answers 408. `TestServer_WaitForSequence_Timeout` (100 ms, error at once) still gets 500.
- **A negative `timeout_ms` is read as 0.** Go's `time.ParseDuration` accepts a negative duration, and the context is then already past its deadline. Go's memory store ignores the context, so a visible sequence is 204 and an unassigned one is 408. `given_a_negative_timeout_then_the_wait_is_checked_once` checks 408 at zero elapsed time when the wait does not end, and 204 when the store returns `Ok`, for `-250` and for a value below `i64::MIN`. That matches Go. `-0` is still refused (decision 33, `given_minus_zero_then_the_refusal_says_so`). MAPPING.md's wait row and TIDY.md B4 item 5 now say this. The round-1 refusal of a negative value was removed, along with its message test.

## Rust assertions with no Go test or Go source behind them

- The route's own message texts: `sequence N was not visible to queries within N ms`, `timeout_ms "-0" is not an integer`, `the sequence to wait for must be 1 or above` and `"x" is not a sequence`. These are now recorded as this port's in TIDY.md B4 item 8. They are held by tests so that a change is seen. Settled.
- `given_the_stores_health_changes_then_the_next_request_reports_it` (new). The health is read on each request, as the MAPPING health row says ("read on each request").
- As in round 1, these other new behaviours are each recorded in MAPPING.md or TIDY.md B4, and none contradicts Go:
  - a wait for a sequence below 1 is 400 (item 2);
  - `{seq}` below 1 on the read is 404 (item 4);
  - `timeout_ms` above `i64::MAX` is read as the cap, and a repeated `timeout_ms` is refused (item 5);
  - `HEAD` is 404 (item 6);
  - the health statuses 200/503 and `reasons` written `[]` (protocol section 9);
  - the snapshot append end to end (MAPPING K2 row).

## Result

Every round-1 finding is resolved. Nothing is missing or weakened.
