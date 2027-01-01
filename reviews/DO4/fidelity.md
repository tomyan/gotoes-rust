Commit: f904079151afc5dab4cf62d24fd4abf77af89bd5
Verdict: pass

Fidelity review of slice DO4 (diff `origin/main..f9040791`). First round passed at 5aa48e06, confirm pass at d0337a0c, merge confirm at f9040791.

Go source: there is no Go checkout under /home/user, and `gh api` cannot read the contents of gotoesdev/gotoes (403, repository not enabled for this session). GitHub code search worked and returned fragments, but only from the default branch, not from reference `8fb72a1`. The findings below rest on those fragments: `postgresstore/health_evaluate.go` (`erasureOverdueAlerting`), `health_inputs.go` (`recordErasureRun`), `shared_reader_erasure.go`, `reader_error.go`, `STORE_HEALTH_PLAN.md` 2.3.4, `memorystore/erase_expired_test.go`, `postgresstore/erasure_test.go` and `erasure_run_test.go`.

## Durable Object alarm clamp

| Go test | Status |
|---|---|
| Go tests of erasure at very early or very late expiries | None found. Code searches for far-future expiries (`9999`, "far future", `2262`, expiries in contract tests) found no Go test on such expiries. The Go erasure tests (`TestEraseExpired_*` in memorystore; `TestEraseExpiredEvents*` in postgresstore) cover the five-minute margin, the batch size, the buffer and non-UTC instants. Nothing in them depends on an alarm's time range, so no Go test is lost. |

The Rust tests added for the clamp are in `alarm/tests.rs`, `alarm/calls_tests.rs`, `store/run_tests.rs` and the workers checks `alarm-limits`, `alarm-late` and `alarm-early`. Each is marked "Not in Go" and rests on founder decision 116 and the early end the lead approved (`MAPPING.md` Area O, `TIDY.md` "2027-01-01, slice DO4"). None of them asserts anything that contradicts Go. Go's stores accept an append whatever its expiry, and that is what the clamp restores. It is a workerd constraint with no Go counterpart, so it is not an assertion without support.

## gotoes-sqlite health: SQ3 survivor (TIDY "2027-01-01, slice SQ3", item 11)

Go's rule (`erasureOverdueAlerting`):
- when the age was measured, the condition needs both this run and the previous one to measure more than 1 h;
- only when the age could not be measured (`ErasureOverdueUnknown`) does it use `At - Since > 1h`.

`recordErasureRun` clears the condition when a run is not alerting, and sets it when a run is alerting and the condition is not already set. So a failed run that measures zero is never alerting, however long the problem has lasted.

| Go test / rule | Rust test | Status |
|---|---|---|
| `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds` (measured zero clears) | `given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run` (existing, refactored onto helpers with its assertions unchanged) | ported |
| Same rule, problem over 1 h old (measured zero clears; an unknown age would keep it) | `given_erasure_overdue_for_over_an_hour_when_a_failed_run_finds_nothing_due_then_it_clears` | ported (extension of the Go case). It expects `Ok` since the clearing run, which is what Go gives. |
| `erasureOverdueAlerting`, measured branch: zero is not alerting, so a problem older than 1 h is not set | `given_a_problem_over_an_hour_old_when_a_failed_run_finds_nothing_due_then_erasure_overdue_is_not_set` | ported. It expects `Ok` and the health's `since` unchanged (ZERO_TIME), which is what Go gives. |

Checked in a scratch worktree (`CARGO_TARGET_DIR` of its own, `CARGO_BUILD_JOBS=4`, under a timeout; since removed): `cargo test -p gotoes-sqlite --lib nothing_due` passes all 3 tests. With the survivor applied (`.ok().filter(|age| !age.is_zero())` on the measure in `lifecycle.rs`), the two new tests fail and the old one still passes, as TIDY says.

## Findings

Nothing missing, nothing weakened, and no Rust assertion without support. The only limit on this review is the one stated above: the Go source was read from default-branch search fragments, not from `8fb72a1`.

## Confirm pass at d0337a0c (changes since 5aa48e06, `reviews/` excluded)

- The three tests at the latest time moved from `store/run_tests.rs` to `store/run_tests/limit_tests.rs`. Their bodies are identical to those at 5aa48e06 (compared line by line, leading whitespace ignored), so nothing is weakened.
- Two native tests are added for adversary variant A5: `alarm/calls_tests.rs` `given_the_alarm_at_the_latest_time_then_an_earlier_ask_still_after_it_makes_no_call` and `limit_tests.rs` `given_the_alarm_at_the_latest_time_and_an_earlier_own_alarm_when_a_quote_past_it_asks_then_the_own_is_kept`. Both are marked "Not in Go" and rest on decision 116 and TIDY "2027-01-01, slice DO4" entry 4 (the clamp is applied before the state decides). No Go test covers this and none contradicts it.
- `MAPPING.md` and `TIDY.md`: the wording changed, with no test or behaviour claim that bears on fidelity.
- gotoes-sqlite: no change (`git diff 5aa48e06..d0337a0c -- crates/gotoes-sqlite` is empty), so the findings above still hold.
- In a scratch worktree at d0337a0c (its own target directory, `CARGO_BUILD_JOBS=4`, under a timeout; since removed), `cargo test -p gotoes-durableobject --lib latest` passes 12 tests.

Verdict unchanged: nothing missing or weakened.

## Merge of main after slice T27 (f9040791)

- `git diff d0337a0c f9040791 -- crates/gotoes-durableobject crates/gotoes-sqlite` changes only `gotoes-sqlite/src/health/tests.rs`: the `nothing_due_and_locked` helper now also sets the store's connection to `busy_timeout(Duration::ZERO)` (slice T27), and two comments are reworded. The setting lives in the test, not the library. The run still fails on the other connection's write lock, just without the 1 s wait. The assertions of the three nothing-due tests are unchanged, and the Durable Object crate is unchanged.
- In a scratch worktree at f9040791 (its own target directory, `CARGO_BUILD_JOBS=4`, under a timeout; since removed), all 3 `nothing_due` tests pass, in 0.01 s. With the SQ3 survivor applied (`.ok().filter(|age| !age.is_zero())` at `lifecycle.rs:155`), the two survivor tests still fail and the original one passes.

Verdict unchanged: nothing missing or weakened.
