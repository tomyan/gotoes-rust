Commit: 5fc4c44a9f003ea22b951d279c2b45c7dd7233ce
Verdict: pass

# Fidelity review, slice SQ4: confirm pass

This is a confirm pass over `git diff 8474765e 5fc4c44a`, the changes since the first pass (commit 8474765e, verdict pass). Those changes are c40104d9, which answers the first pass's findings, and 5fc4c44a, which adds tests for the adversary's round 1 survivors. Base c466c387 (origin/main). Go reference `/home/user/gotoes` at 8fb72a1.

I ran the tests in a scratch worktree at 5fc4c44a, with its own target directory, and removed both afterwards. Every run had a timeout:

- `gotoes-sqlite --test served`: 13 passed. The shutdown test alone, run three more times: passed each time (0.32 s).
- `gotoes-protocol` start tests: 32 passed.
- `gotoes-server --lib routes::window`: 6 passed, including the two new tests.
- `gotoes-client --test client live_window`: 9 passed, including the new test.

## Go tests and their status

Nothing the first pass mapped has changed. The diff touches no test that ports a Go test. It removes no test and no table case. The only changed assertion is the restarted sequence in `tests/served/shutdown.rs`, which goes from 3 to 4. It changes because the held append now takes sequence 3. The test also reads 3 and then 4 from the resumed stream, so it checks more than before, not less. Every row of the first pass's table (`TestAddEvent` through `TestExample_NewStyle` under `assert_all_stores`, the served factory, the nine contracts, the served health route for `postgresstore/health_erasure_test.go:55`, the RFC 3339 cases) keeps the Rust test it had at 8474765e. No Go test is missing or weakened.

## Earlier findings

1. **Provenance comments that were not true: answered.** The five protocol read tests now say "New (slice SQ4): the checks of the client's `read_window` (slices Q2 and R1)". The module comment says that the client's old unit test checked only the count against `latest_n` and `limit`, and that the cases are new. This matches the base, where the client's window tests held only that test and the section 2 integer test. The comment in the client's `stream/window/tests.rs` no longer says the checks moved. It now says they are `gotoes_protocol`'s and tested there, and that the integer test went with the reading of integers. That is accurate.
2. **`-0` and the missing number forms: answered.** `after` refuses `-1`, `-0`, `1.0`, `1e3` and `"4"`. `count` refuses `-1`, `1.0`, `1e0`, `-0` and `"1"`. `seq` refuses `0`, `-1`, `-0`, `3.0`, `3e0`, 2^53, `null` and `"3"`. So each of the three refuses a fraction, an exponent, both signs and a string, as TIDY.md "2027-01-02, slice SQ4" item 6 now says.
3. **SQLite served shutdown without an append in flight: answered.** The test now sends an append's head and all of its body but the last byte before it sends the signal. After 100 ms it checks that the serve task has not finished. It then sends the last byte and checks for `200 OK` and `{"seq":3}`, and only after that awaits the serve task. This is the "waits" check of `gotoes-postgres`'s `served_shutdown_tests.rs`. There the append is held by a table lock; here it is held in its request. TIDY.md item 3 records the reason, and the new point (d) for the founder records the early `database is locked` refusal that ruled out a lock. Go has no shutdown, so no Go provenance applies. The test's comment says "New (module comment)".
4. **Year 0 test without its own comment: answered.** `given_an_end_created_before_year_0_then_it_is_written_from_year_0` now says it is new in SQ4 and that the old `time_json` wrote from year 0. TIDY.md item 5 supports this.

## New tests (5fc4c44a) and where they come from

| Rust test | Says where it comes from | Go support |
|---|---|---|
| gotoes-server `routes/window/tests.rs` `given_one_end_whose_sequence_and_time_are_refused_then_the_sequence_is_named` | "New (adversary, slice SQ4, survivor 2)" | None needed. Go has no window (GO-FINDINGS.md 31; the module comment says so). It checks the order TIDY.md item 5 describes: an end's sequence, then its time. |
| gotoes-server `routes/window/tests.rs` `given_a_filter_map_then_the_window_it_counts_is_checked_as_the_stores_is` | "New (adversary, slice SQ4, survivor 1)" | None needed, for the same reason. It checks the same clamp and refusal as the store's window (decision 110). |
| gotoes-client `tests/client/live_window.rs` `given_a_reconnects_start_frame_whose_data_is_not_an_object_then_it_is_a_malformed_response` | "New (adversary, slice SQ4, survivor 3)" | None needed. Go has no start frame. It cites the `StartExpected` row. |

Each new test names its source. None asserts behaviour that contradicts Go, because Go has none of these features. The MAPPING.md dependency row now lists `tokio`'s `io-util`, which the new shutdown test uses. That is test code only and not a fidelity matter.

## New findings

None that affect fidelity. One cosmetic point: the first two lines of the module comment in `gotoes-sqlite/tests/served/shutdown.rs` are no longer wrapped to the width of the rest of the comment. That is for the cold review or TIDY.md, not this review.
