Commit: ba604ec8552091ea7b7cc87559e6cef45c968d2b
Verdict: pass

# Fidelity review of slice T25

Base 3563ea94 (origin/main). Go reference gotoesdev/gotoes at 8fb72a1
(/home/user/gotoes, read only). Reviewed with `git diff 3563ea94
ba604ec8 -- crates`, and with `cargo nextest list --workspace
--all-features` and `cargo nextest run` at both commits in a scratch
worktree with its own target directory, removed afterwards.

## Test counts per crate (nextest list)

| crate | base | reviewed | change |
|---|---|---|---|
| gotoes-memorystore | 185 | 176 | -9: `erasure::tests::*` (finding 183) |
| gotoes-sqlite | 283 | 274 | -9: the same file, compiled with `#[path]` (finding 183) |
| gotoes-testkit | 335 | 341 | +6: `helpers::tests::*`, the `ready_now` tests |
| all other crates | unchanged | unchanged | 0 |

Total 3556 before, 3544 after. The only names that leave are the 18
runs finding 183 removes; no other test is renamed, added or removed.

At the reviewed commit `cargo nextest run -p gotoes-testkit -p
gotoes-memorystore -p gotoes-sqlite -p gotoes-localstore -p gotoes`
ran 1379 tests, all passed, and the gotoes-postgres listener tests
(`listener_reconnect|listener_deadline`) ran 11, all passed.

## (1) Finding 183: the nine deleted tests and their Go tests

The deleted file `crates/gotoes-memorystore/src/erasure/tests.rs` (at
base) differs from `crates/gotoes/src/store/expired_erasure/tests.rs`
lines 5 to 123 in one line only: the import
(`gotoes::expired_erasure::erasable_before` against
`super::erasable_before`, the same function). The gotoes file is not
changed by the slice, and all nine names are in the reviewed commit's
nextest list under `gotoes store::expired_erasure::tests::`.

| Go test | Status | Remaining Rust counterpart |
|---|---|---|
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved` (memorystore/erase_expired_test.go:19) | ported | `gotoes` `store::expired_erasure::tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable` (crates/gotoes/src/store/expired_erasure/tests.rs:17-31, same inputs and assertions as the deleted copy); the store-level run is still in crates/gotoes-memorystore/src/erasure/expired_tests.rs:26, which both stores still compile |
| `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant` (postgresstore/erasure_test.go:162) | ported | `gotoes` `store::expired_erasure::tests::given_a_clock_in_another_zone_then_the_result_is_in_utc` (crates/gotoes/src/store/expired_erasure/tests.rs:34-47, identical); the database run is crates/gotoes-postgres/src/database_tests/live_tests/erasure_tests/expired_tests.rs:76 |

The other seven deleted tests (the ends of the years `OffsetDateTime`
holds, and an offset with seconds) have no Go test; the reference file
says Go's `time.Time` cannot cover them. Each remains, identical, in
crates/gotoes/src/store/expired_erasure/tests.rs (lines 49 to 123). No
Go test loses its only Rust counterpart.

## (2) Moves and the mechanical rewrite

- Finding 184: the store-independent halves of
  crates/gotoes-memorystore/src/fixture_tests.rs and
  crates/gotoes-sqlite/src/fixture_tests.rs were identical at base once
  `MemoryStore` is read as `Store` (checked with diff). The new
  crates/gotoes-memorystore/src/fixture_tests/shared_tests.rs is that
  half with the `Now` trait removed and six `.now()` calls written as
  `ready_now(...)` (lines 126, 133, 137, 149, 153, 205); nothing else
  differs. Both fixtures re-export the same names they defined before.
- Finding 185: in lifecycle/tests.rs, limit_tests.rs,
  live/reported_start_tests.rs, live/start_tests.rs, live/tests.rs,
  traits/tests.rs, erasure/aggregate_tests.rs (memory store),
  open/tests.rs and storage_tests.rs (SQLite), and
  gotoes-localstore/src/stream/tests.rs, every changed line is
  `x.now()` to `ready_now(x)` or `now(x)` to `ready_now(x)`, with the
  same receiver and arguments and the same `.expect`/`assert` around
  it. No assertion is removed, loosened or reworded. `ready_now` polls
  once with `Waker::noop` and panics when pending, as `Now::now` and
  `fn now` did; only the panic text changes, and no test matched the
  old text.
- Finding 182: `EXPIRED_ERASURE_INTERVAL` becomes
  `expired_erasure::INTERVAL` in crates/gotoes-memorystore/src/lifecycle/tests.rs
  (the same constant; every use replaced); reads_tests.rs lines 2 to 4
  reflow a comment only.
- Finding 174: the listener test
  `given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`
  (crates/gotoes-postgres/src/database_tests/live_tests/listener_reconnect_tests.rs:37)
  gains two waits (`idle_sleeps` and `connect_time_read`,
  listener_deadline_tests.rs:87 and :383), each of which asserts within
  `REPORTED`. Nothing it asserted before is removed or changed.

## (3) Go test names

- crates/gotoes-testkit/src/helpers/tests.rs:1-2 says no Go test: Go
  has no counterpart of `ready_now`. That matches the Go checkout and
  the MAPPING.md row "A future polled once (slice T25)" (line 1458),
  which records "none in Go". The six tests check only what the row
  states: the output is returned, an `IntoFuture` is accepted, a pending
  future panics with the stated message, it is not polled again, and
  the panic is at the caller's line.
- The changed listener test keeps its header "No Go test"
  (listener_reconnect_tests.rs:32), correct: Go has no test of these
  timings.
- Every ported test the slice touches keeps its `// Go:` comment; the
  two Go-named erasure tests keep theirs in the gotoes copy (lines 17
  and 34).

## Rust tests without Go support

None found. The `ready_now` tests check test support that has no Go
counterpart and that the MAPPING.md row approves.

## Findings

None missing, none weakened.
