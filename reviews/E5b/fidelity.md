Commit: 43f5c5f71013bb7cf8bbbd1c97a1506796ca775a
Verdict: pass

# Slice E5b: fidelity review, round 3

Reviewed: `git diff origin/main...43f5c5f` (crate `gotoes-postgres`,
`MAPPING.md`), against Go `gotoesdev/gotoes` at `d9c89c7`, package
`postgresstore`. Rounds 1 (`80f8213`) and 2 (`dc82ca8`, pass, committed at
`bfeea28`) reviewed the whole slice. This round reads the change
`dc82ca8..43f5c5f`, and every round-2 finding stands.

Test runs at `43f5c5f`: `public_store_tests`, five times, 4 of 4 passed
each time.

## The change since round 2

Only `src/database_tests/public_store_tests.rs` changes in the crate; the
rest is review files. `MAPPING.md` is unchanged.

| Rust test | Change | Finding |
|---|---|---|
| `given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill` | The "read waits at the hole" check now watches for 300 ms (`QUIET`) instead of 2 s (`DEADLINE`). The first event (`below-hole`) is still read within `DEADLINE`. | Not weakened. The assertions are the same: `below-hole` is given, nothing comes while the read waits, and exactly one `Warning::FillRefused` reaches the handler. 300 ms is three of the read's 100 ms retry intervals, so the fill is refused at least once and retried. That is enough to check that the read waits, and that Go's warn-once (`warnFillRefusedOnce`, `ordered_reader_refusals.go:42-53`) hands over a single warning. The read tests that port `historical_refused_fill_test.go` watch for the same 300 ms (`read_tests/refusal_tests.rs:75,109,245`). This test passes those behaviours through the public type and is not the port of a Go test. |
| `given_filters_on_the_public_store_then_the_snapshot_holds_only_the_events_they_match` | `ids_of` passes `DEADLINE` explicitly | Same bound, same assertion. |

## Status of the slice's Go tests (carried from round 2)

| Go test | Status |
|---|---|
| `TestSharedReader_GivenTheListenerConnectionIsTerminated_*` | ported (`live_tests/failure_tests.rs`) |
| `TestSharedReader_GivenItsTableIsDropped_*` | ported (`live_tests/failure_tests.rs`) |
| `TestSharedReader_WhenItFails_*`, `LISTEN` half | ported (`live_tests/failure_tests.rs`: listener count 1 before the drop, 0 after) |
| `TestSharedReader_WhenItFails_*`, log half; the other three `shared_reader_failure_test.go` tests | with slice E6, recorded in `MAPPING.md` |
| Removed `tests/live_api.rs` and `tests/store_api.rs` tests (an application's pool; an application-written `ConnectionSource`) | not applicable: no Go test; they tested only `from_source` and `ConnectionSource`, which decision 67 removes (`MAPPING.md` rows `replaced`) |

The tests that moved between the store core and the public type keep their
inputs, deadlines and assertions (round 1). No Rust test asserts behaviour
that no Go test, Go source or `MAPPING.md` row supports.

## Verdict

Pass: nothing is missing or weakened.
