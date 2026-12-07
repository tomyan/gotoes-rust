Commit: 03722dd8c125ab9994a2177217ffbfe9a9709a7e
Verdict: pass

# Slice E5b: fidelity review, round 4 (confirm)

## The change since round 3 (`43f5c5f..03722dd`)

The range has three commits outside `reviews/`. Nothing in
`crates/gotoes-postgres` changes (`git diff 43f5c5f 03722dd --
crates/gotoes-postgres` is empty).

- **`7068411`** merges main at `71c320c` (slice T13). It changes test timing
  in `gotoes-testkit` (`contract/fault_tests.rs`) and `gotoes`
  (`idempotency.rs`). Main already holds `71c320c`, so neither file is in
  the slice's own diff (`git diff origin/main...03722dd -- crates/gotoes
  crates/gotoes-testkit` is empty). Slice T13's reviews cover them.
- **`2edf982`** removes the gate's "feature forms" and "feature docs"
  stages (`scripts/check`, `FACTORY.md`; decision 70). They linted and
  documented with `--no-default-features`. No test is removed or loosened:
  the `deadpool` feature no longer exists, so those stages built the same
  crate as the default stages.
- **`03722dd`** and the merge reword `MAPPING.md`, `TIDY.md` and `PLAN.md`.
  `MAPPING.md` changes only the E5b section's opening paragraph (citing
  decisions 67 and 70) and the gate-stages row ("removed by this slice").
  No Go-tests row changes.

All findings below, from round 3 at `43f5c5f`, stand unchanged at
`03722dd`.

# Round 3 (at `43f5c5f`)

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

Pass at `03722dd`: nothing is missing or weakened.
