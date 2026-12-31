Commit: 42f9ce3c6d2b8e4cd1cd7b7f1c5a3b87390ede74
Verdict: pass

# Fidelity review, slice T24: confirm pass (round 2)

Reviewed `git diff 81f5183 42f9ce3` (commits 20d6db1, 9e25c1c, 42f9ce3), outside `reviews/`. Go reference `/home/user/gotoes` at `8fb72a1`.

| Change | Effect on ported tests |
|---|---|
| crates/gotoes-client/src/stream/resend.rs (20d6db1) | Moves the doc comment of `unknown_delivery` from above `start_after` to above `unknown_delivery`. No code or test changes. |
| MAPPING.md (20d6db1) | The `Store.eraseExpired` row now says the rule is `gotoes::EventMetadata::is_erasable` with the margin in `gotoes::expired_erasure` (slice T24). The five `ScriptedStream` method rows drop the method-level `#[must_use]` (`clippy::double_must_use`; the type is still `#[must_use]`). No test row, and no "not applicable" reason, was removed or changed. |
| crates/gotoes-testkit/src/contract/support_tests.rs (9e25c1c) | Adds `given_the_first_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it`. This is a test of the kit's own `nothing_more_from_any`: an event on the first of two streams must make it fail and name that stream. It claims no Go origin, which is correct, because the helper has no Go form. It adds coverage and takes none away. The file goes from 5 to 6 tests. |
| TIDY.md (42f9ce3) | One entry. Not a test. |

No test was removed or changed, and no `Go:` comment was added or removed. All Go-to-Rust mappings in the round-1 table below still hold. I ran `cargo test -p gotoes-testkit --lib contract::support_tests` at 42f9ce3 in a scratch worktree with its own target directory: 6 passed. I then removed the worktree.

None missing or weakened.

# Round 1 (reviewed 81f5183)

# Fidelity review, slice T24

Base `2025617`, reviewed `81f5183`, Go reference `/home/user/gotoes` at `8fb72a1`.

## Method

- Read the whole diff `2025617..81f5183`. Compared the count of `#[test]` / `#[tokio::test]` attributes and of `Go:` comments in each file under `crates/` before and after.
- Read Go's `internal/store/erase_expired.go` and `memorystore/erase_expired.go`, and checked each Go test of the erasure rule against its Rust port.
- Ran the tests in a scratch worktree with its own target directory (`CARGO_BUILD_JOBS=2`):
  - `cargo nextest run -p gotoes -p gotoes-memorystore -p gotoes-testkit -p gotoes-projection -p gotoes-server -p gotoes-client --all-targets`: 1762 passed.
  - The `gotoes-postgres` and `gotoes-sqlite` erasure, margin and golden tests (`--lib`, filtered): 151 passed.
- Removed the worktree afterwards.

## Changes in test and `Go:` comment counts per file

| File | Tests before -> after | `Go:` before -> after | Explanation |
|---|---|---|---|
| gotoes-postgres/src/erasure/expiry_tests.rs | 9 -> (removed) | 2 -> (removed) | Renamed to gotoes/src/store/expired_erasure/tests.rs. Git counts it 66% similar. The 9 tests and both `Go:` comments are unchanged apart from the `use` line. |
| gotoes/src/store/expired_erasure/tests.rs | new, 13 | new, 4 | The 9 moved tests, plus 4 new ones (below). |
| gotoes-testkit/tests/memory_store.rs | 13 -> 12 | 0 -> 0 | Removes `the_memory_store_keeps_the_latest_schema_type_contract`. The same run of the suite on the memory store is still made by `latest_schema_type_keeps_the_memory_store` (gotoes-testkit/src/contract/fault_tests/latest_schema_tests.rs:32) and gotoes-memorystore/tests/contracts.rs:60. No Go coverage is lost. |
| gotoes-testkit/src/contract/fault_tests.rs | 15 -> 16 | | `refused_by!` macro body. It adds 9 fault tests (latest_schema_tests.rs:85-93). |
| gotoes-testkit/src/contract/support_tests.rs | 3 -> 5 | | Tests of the new `nothing_more_from_any`. |
| gotoes-testkit/src/scripted/tests.rs | new, 5 | | Tests of `ScriptedStream`. |
| gotoes-memorystore/src/erasure.rs, lifecycle.rs; gotoes-postgres/src/query_match.rs | | -4 | Doc comments of deleted private copies (`erasable_before`, `erasable`, the constants, `expired_at`). The doc comments of the shared items now name the Go items (gotoes/src/store/expired_erasure.rs, gotoes/src/event.rs:136-146). These are not test comments. |

No other file under `crates/` changed its test count or its `Go:` count.

## Go tests of the slice's new behaviour (decision 109)

| Go test / case | Status | Rust test |
|---|---|---|
| memorystore `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` | ported, unchanged | gotoes-memorystore/src/erasure/expired_tests.rs:27 (also in gotoes-sqlite). The shared rule: gotoes/src/store/expired_erasure/tests.rs:17-24, and the new `is_erasable` test at :132-145 (10 min, margin+1 ns, exactly the margin, 4 min, +1 h). |
| memorystore `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | ported, unchanged | gotoes-memorystore/src/erasure/expired_tests.rs:82 |
| memorystore `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_ThenItDeliversTheRestInOrder` | ported, unchanged | gotoes-memorystore/src/erasure/expired_tests.rs:115 |
| memorystore `TestErasureLoop_GivenAnEventExpiredPastTheMargin_WhenAMinutePassesAfterStart_ThenItIsRemoved` | ported | gotoes-memorystore/src/lifecycle/tests.rs:92. Now reads `gotoes::expired_erasure::INTERVAL` under the old local name. Its assertions are unchanged. |
| memorystore `TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsRemoved` | ported | gotoes-memorystore/src/lifecycle/tests.rs:138, unchanged |
| postgresstore `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_...` (the `ErasableBefore` UTC part) | ported, moved | gotoes/src/store/expired_erasure/tests.rs:34-40 |
| `ExpiredErasureInterval`, `ExpiredErasureMargin` values (golden constants) | ported | gotoes-postgres/src/erasure/golden_tests.rs:94-105, now against `INTERVAL` and `MARGIN`. Same comparison, in nanoseconds. Also checked by gotoes/src/store/expired_erasure/tests.rs:167-174. |
| postgresstore erasure-run and erasure-loop tests (database_tests/live_tests/erasure_tests/*) | ported, unchanged | Not touched by the diff. The `erasable_before` they reach through `store/erase.rs` gives the same results: same arithmetic, and `saturating_sub` cannot overflow for an `OffsetDateTime`. |

New Rust tests with no Go test:
- gotoes/src/store/expired_erasure/tests.rs:148 (an event within the margin is expired but not erasable).
- gotoes/src/store/expired_erasure/tests.rs:157 (no erasure, or an erasure with no time, is not erasable).

Neither claims a Go origin. Both follow from Go's source: `expiredAt` is `<=`, and `erasable`'s nil checks and `Before` are in memorystore/erase_expired.go. They are supported.

The 7 edge tests at the ends of the `OffsetDateTime` range (expired_erasure/tests.rs:52-120) make no Go claim. Their header says so. They match the MAPPING row for `store.ErasableBefore` (MAPPING.md:669).

## Decision 111: the scripted stream

- gotoes-testkit/src/scripted.rs:1-4 and scripted/tests.rs:1-3 both state that Go has no such stream. None of its 5 tests claims a Go origin. The behaviour they check is the approved row (MAPPING.md "The scripted stream (slice T24)").
- gotoes-server routes/scripted_tests.rs: `items_starting` gives the same answers as the old `Items`. Each `Starts` refusal becomes a `Refused { kind, ..default }`, built once and cloned, where the old code built an equal value at each call (`Refused` now derives `Clone`, error_body_tests.rs). Otherwise it gives the value. The items are yielded in order, then `None`. Every call site was moved: read_support_tests.rs:82, close_reason_tests.rs:159, visible/tests.rs:50.
- gotoes-server routes/stream/support_tests.rs `Paced`: the same closure logic. Not ready: `Pending`. Ready: sequences 1, 2, ... with default state. The `QueryStart` answers are `Ok(None)`, as before.
- gotoes-server write_timeout/tests/slow_reader.rs: `EVENTS` events are pulled and counted, then `Pending`. The drop count moved into a `CountsDrop` that the closure owns, so dropping the stream still adds one. The `QueryStart` answers are `Ok(None)`, as before.
- gotoes-projection tests/projection/scripted.rs `ending`: still asserts that the stream is not polled after its end. `ended = item.is_none()` gives the same result as the old latch, because the assert runs first. The `QueryStart` answers are still `NotSupported` (`unused()` returns an `Err` value and does not panic, so calling it eagerly does not change anything).
- The tests of all four stand-ins are unchanged and pass.

## Refactoring and test-only changes

- gotoes-testkit/src/contract/latest_schema/resumed.rs:
  - `live_too` used to check "nothing more" on each stream in a 300 ms window, one window after the other. It now checks both streams in one shared window (`nothing_more_from_any`, support.rs:215). Both streams are still checked for the whole window, so this is not weaker.
  - `one_filter_refusing_the_boundary` changes the boundary quote from `carrier_b` to `carrier_c`. The `ACCEPTED_ONLY` filter has no namespace, so the expected events and the expected boundary in this case are the same as before.
  - All cases in this file are marked "New" (decisions 103 and 106) and have no Go origin.
- The 9 `refused_by!` tests check, by name, that each latest-schema case is run. They pass.
- gotoes-testkit resolved_start.rs, window.rs, limit.rs: `case` and `count` moved into support/values.rs and produce the same case names (`ResolvedStart/...`, `Window/...`). The bodies of the cases are unchanged apart from reformatting.
- gotoes-client tests/client/*: the helpers moved into historical_support.rs and live_support.rs. These are the same functions as `query.rs`'s and `resume.rs`'s copies: `event_line`/`event` became `event`, and `open`/`query` became `query`. `resume_latest.rs` renames `within` to `windowed`. No test body lost an assertion, and the count of tests and of `Go:` comments is the same in every file.
- gotoes-postgres query_match.rs: `expired_at` is replaced by `EventMetadata::is_expired`, which applies the same rule (`expires_at <= now`).

## Findings

None missing or weakened.

Observation, not a fidelity finding: `gotoes-sqlite` still keeps private copies of the margin, the interval and `erasable_before` (gotoes-sqlite/src/erasure.rs:30, lifecycle.rs:24). This is recorded and approved in TIDY.md "2026-12-31, slice T24", items 7 and 9. gotoes-memorystore/src/erasure/tests.rs, which `gotoes-sqlite` also compiles, now tests `gotoes::expired_erasure::erasable_before` when built for the memory store (TIDY item 10). Those tests repeat the ones in gotoes/src/store/expired_erasure/tests.rs.
