Commit: 980cd1044d279348ff01a14b62ebfba74608cbe8
Verdict: pass

Confirm pass of the cold review of slice T20 (base 545e15b, Go reference
d9c89c7, which has no server binary or shutdown code, so there is no Go
behaviour to compare). The first review was of 2464e44 (verdict fail, F1 to
F4). Since then: `docs:` 678cede (first-round reports), `test:` b56c606 and
`test:` 980cd10.

## What was checked

- `scripts/check full` at 980cd10: exit 0 (2803 tests, 26.0 s for the test
  run, inside the gate's bound).
- `scripts/commit-check 545e15b 980cd10`: exit 0. The two new commits touch
  test files only; library code is unchanged since 2464e44 (the only
  non-test change in the slice is still the `refactor:` c463832 in
  `gotoes-dev-server/src/main.rs`, private to the binary). No public item
  and no `MAPPING.md` row changed.
- The adversary's round-1 survivors, each applied to 980cd10 from the diffs
  in `reviews/T20/adversary.md`, the crate's tests run, and reverted:
  - S6: `given_streams_ended_when_a_stream_whose_read_scope_is_refused_arrives_then_it_is_403` fails.
  - D7b: `given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1` fails.
  - D7c: the same test fails.
- The four-pair signal test runs four child processes in about 0.3 s in
  all, which bears out `STEP`'s new statement.

## Earlier findings

F1 (D8 test's waits without a stated source): fixed.
`crates/gotoes-dev-server/src/tests.rs`: `answering`'s 2 s (doc comment,
lines 125-128), the 100 ms sleep (comment, lines 175-178, says what it
waits for and points to the same pattern in `tests/signals/cases.rs` line
137), the 5 s `recv_timeout` (lines 187-188: above the 3 s runtime deadline,
below nextest's 10 s kill in `.config/nextest.toml`), and the `< 2 s` bound
(lines 196-197; 2 s - 300 ms = 1.7 s, as stated). Each statement is true.

F2 (`STEP`'s source not true of the child process): fixed.
`crates/gotoes-dev-server/src/shutdown/tests.rs` lines 23-27 now state the
child process's start, signal and exit as part of the reason.

F3 (`Alone::said` bound per line, not in total): fixed. Lines 268-279
compute one deadline and wait for what remains, matching "in all".

F4 (child's 3 s sleep without a source): fixed. Line 234 is
`STEP + 1 s`, with a comment (lines 231-233) stating why it must exceed
`STEP`.

## New changes

- b56c606: the S6 test builds the server with `Refusing` as the read-scope
  resolver, ends the streams, then opens a stream and expects 403. It tests
  behaviour present before the slice and refuses S6, as stated in the
  commit message.
- 980cd10: the D7 test is a loop over the four ordered pairs of TERM and
  INT; each pair starts a fresh child (dropped, and so killed, at the end of
  each iteration), and the failure messages name the pair. `Alone::signal`
  now takes the signal name, with a doc comment that matches.

No findings.

## Notes (not findings)

- The test run took 26.0 s against 22.5 s at 2464e44; the new tests add
  about 0.3 s, so the rest is variation between runs. It is close to the
  30 s bound that `scripts/check` enforces, which is worth watching in
  later slices.
- D7f (class (b), in H4 code this slice did not change) stays open, as
  `reviews/T20/adversary.md` records; it is outside this slice's brief.
- The notes in the first review on `signals_listened_for_alone` and on the
  D8 test signalling its own process still apply unchanged.
