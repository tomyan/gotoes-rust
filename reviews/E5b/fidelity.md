Commit: dc82ca8217a48a0581c9f8d4829113c31d25529e
Verdict: pass

# Slice E5b: fidelity review, round 2

Reviewed: `git diff origin/main...dc82ca8` (crate `gotoes-postgres`,
`MAPPING.md`), against Go `gotoesdev/gotoes` at `d9c89c7`, package
`postgresstore`. The round-1 review (at `80f8213`, committed at
`7cee797`) covered the whole slice; this round reads the change
`80f8213..dc82ca8` and keeps every round-1 finding not named below.

Test runs at `dc82ca8`: `public_store_tests`, `failure_tests`,
`query_stream::tests` and `close_tests`, 36 run, 36 passed; the five
public-store and dropped-table tests three more times, 5 of 5 passed each
time (no flakiness seen).

## Round-1 finding: answered

| Go test | Rust test | Round 1 | Round 2 |
|---|---|---|---|
| `TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection`, its `LISTEN` half | `live_tests/failure_tests.rs`: `given_its_table_is_dropped_then_every_live_poll_and_every_later_live_query_yield_the_readers_error` | weakened (no check that a listener existed before the failure) | ported |

The test now asserts `listening_backends(&table) == 1` after `start` and
before `DROP TABLE`, then `no_listening_backend` after the failure. This is
Go's `awaitListenOn` followed by `listeners(t, table) == 0`. The Rust
assertion is stricter than Go's `require.Eventually`: it checks once, with
no wait, as `close_tests.rs:108` does. `start` returns once the listener is
installed, so the count can be read at once; the runs above confirm it. A
store whose `LISTEN` connection never opened now fails this test.

The log half (`level=ERROR`, `shared reader stopped`, `table=`,
`does not exist`) stays with slice E6. `MAPPING.md` records this, and
`MAPPING.md` is unchanged since round 1.

## New since round 1

| Rust test | Go behind it | Finding |
|---|---|---|
| `public_store_tests.rs`: `given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill` | `warnFillRefusedOnce`, `unfilledOrFailure` (`ordered_reader_refusals.go:25-53`): a refused fill is not a failure, the read waits at the sequence and warns once. `MAPPING.md` maps the Warn log to `Warning::FillRefused` (line 860) and records `historical_refused_fill_test.go` (2) as ported (line 880). | Supported. On a read-only connection with a rolled-back hole, it checks that the event below the hole is given, that the read then waits (nothing within 2 s) and that exactly one `Warning::FillRefused` reached the handler set on the public store. It passes Go's two tests through the public type and is not a substitute for them. |
| `public_store_tests.rs`: `given_filters_on_the_public_store_then_the_snapshot_holds_only_the_events_they_match` | `readSnapshot` (`snapshot_append.go:81-95`): `QueryEvents` with the append's filters | Supported. The builder sees only `in-scope`, compared exactly. |
| `public_store_tests.rs`: the empty historical read test, now also checking `PostgresStore`'s and `QueryStream`'s `Debug` texts | none (Rust form: `Debug`); the `QueryStream` and `PostgresStore` rows of `MAPPING.md` | No Go behaviour claimed; adds assertions only. |
| `query_stream/tests.rs`: four `Debug` texts | none ("Go: no form; the stream's Debug") | Back to `QueryStream { state: ... }` as on `origin/main`; the round-1 rename of these expected texts is undone. |

The other changes (`Debug` for `PostgresStore` and the core `Store`, now
written by hand; `public-surface.txt`) change no tested behaviour that Go
covers.

## Whole slice (round-1 findings that stand)

- **Removed tests:** `tests/live_api.rs`'s store made from an application's
  pool, and `tests/store_api.rs`'s `UncachedPool` `ConnectionSource`. Both
  are not applicable. Neither named a Go test, and each tested only
  `from_source` or `ConnectionSource`, which decision 67 removes;
  `MAPPING.md` marks both rows `replaced`.
- **No other test was lost:** test names and per-file counts match
  `origin/main`, apart from the renamed `store_api` test and the new
  `public_store_tests.rs`.
- **Tests that moved between the core and the public type** (`kit_tests.rs`,
  `settings_tests.rs`, `close_tests.rs`, the live helpers, `append_api.rs`,
  `read_api.rs`, the `Store::from_source` call sites) keep their inputs,
  deadlines and assertions.
- **MAPPING E5 Go-tests table:** `GivenTheListenerConnectionIsTerminated`
  and `GivenItsTableIsDropped` are ported. The `LISTEN` half of
  `WhenItFails` is ported. The log half of `WhenItFails` and the other
  three tests are with slice E6, recorded.

## Rust tests with no Go support

None. Each new test names the Go source or `MAPPING.md` row behind it, or
says it has no Go test.

## Verdict

Pass: nothing is missing or weakened.
