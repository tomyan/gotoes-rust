Commit: b8b9d06ee920cf8be5cb2bb4a1c53b10111a609a
Verdict: pass

Cold review of slice B8, confirm pass (base
ec64ed49f91b338b553e3231affe551686352165). Go reference gotoesdev/gotoes
d9c89c7, which has no client of PROTOCOL.md section 7 and no server
binary, so the reference for behaviour is PROTOCOL.md section 7 at
gotoes-meta a61a75a.

## Round 1 (a7e3dc98de50c40aec91cc399c95e77299a51b5a): pass

- Gate: `scripts/check full` exited 0.
- Checked: the decision 83 guard (`Live::step`, `event_before_start`) on
  the first connection and on every reconnect, with a scratch variant that
  failed four tests. Removing the "last id received" branch and the `sent`
  field, which could no longer be reached. Removing the wait reset from
  `event()`, which changes no behaviour. The doc of `start()`'s last arm.
  The MAPPING.md section 7 row notes. The D7l and D7f tests, each checked
  against its variant. Using nix in place of libc, since
  `unsafe_code = "forbid"` rules out `libc::raise`. The test-time changes,
  which leave every assertion and deadline as it was.
- Finding 1: the nix dev-dependency was recorded "for the founder to
  note". PLAN.md decision 22 asks for the founder's approval of any added
  dependency. Did not fail the slice.
- Notes that changed no verdict: the times in commit 7199755's message
  differ from the TIDY table (different runs). The message of
  unreachable_tests.rs no longer names which start failed; the tuple it
  prints shows which.

## Round 2 (a7e3dc9..b8b9d06)

Commits: 57cd054 (round-1 reports), 5d540d1 (`test:`), b8b9d06 (`docs:`,
TIDY.md). No library source, Cargo.toml, Cargo.lock or MAPPING.md
changed. Only crates/gotoes-client/tests/client/live_start.rs,
crates/gotoes-dev-server/src/shutdown/tests.rs, TIDY.md and reviews/
changed.

### Gate

`CARGO_BUILD_JOBS=4 scripts/check full` at b8b9d06: the first run exited
1, only because the test run hit the 30 s budget ("FAILED: tests (31s)",
137 tests killed by SIGTERM, with no other test failing). Another
reviewer's cargo runs were going at the same time. The second run exited
0 ("full gate passed"; cargo deny: advisories, bans, licences and sources
ok).

### Finding 1: fixed

TIDY.md "2026-12-16, slice B8" item 2 now reads "founder: approval asked",
cites PLAN.md decision 22 and this finding, and asks the founder to
approve `nix` in place of `libc`. It also says what follows if the
founder refuses: the D7f test is removed and D7f goes back to being a
capped survivor. Merging still waits on that answer, which is the
founder's to give and not this review's.

### The new tests

- A5 (live_start.rs:132 and :169). Both decision 83 tests now assert that
  `response.body()` equals `event_object(n).as_bytes()`. `event(n)` sends
  `data: {event_object(n)}`, and `event_before_start` passes the frame's
  `data` as the body (start.rs:82-88). So the assertions hold at the slice
  commit, and they would fail with the adversary's empty-body variant. In
  the reconnect test the cases now name the early event's seq (`early`) and
  build the second connection as `[event(early)] + rest`. All four cases
  send the same frames as before (4, 4, 6, 1). The `matches!` check is now a
  `let ... else` that still panics on any other error, so nothing is
  loosened.
- D3 (shutdown/tests.rs:261-279 and :416-433). The child
  `signals_dropped_alone` drops the receiver that `os_signals` returns,
  as `serve_until_signal` does when serving ends first. Then it sleeps
  longer than the parent's 2 s wait, so only `process::exit(1)` from the
  signal thread can end it with status 1 within the deadline. `os_signals`
  returns only after `ready` is sent, after both signal streams exist
  (shutdown.rs:118-135, 140-152), so "listening" is printed only once
  both signals are being listened for. The test's comment says TERM and
  INT "of different kinds" reach the thread "however close together they
  arrive". That is true: each kind has its own Tokio `Signal`, and the
  loop (shutdown.rs:153-163) takes one in its first pass and the other in
  its second, so one signal cannot absorb the other. With the adversary's
  variant (`return` when forwarding fails) the thread ends at the first
  signal. Tokio's handler stays installed, so the second signal is ignored
  and the child outlives the 2 s wait. The commit message reports that
  failure in 3 runs of 3. The test asserts the exit code and the stderr
  line. The child's comment follows the form of the other children, and
  the test names its origin.
- TIDY.md items 4 and 5. Item 4 matches reviews/B8/adversary.md (A5 and
  D3 refused as described; D4 is class (c)). Item 5's statement about the
  agent definitions is true: .claude/agents/test-adversary.md:10-15 asks
  for a worktree and its own `CARGO_TARGET_DIR`, and cold-reviewer.md
  does not.

### The slice as a whole

The library code and the public surface are the same as in round 1, so
the round 1 checks still hold. The new tests use no new public item and
no new dependency. No `#[expect]` was added beyond the
`clippy::print_stdout` on the new child, whose reason (it tells its
parent on standard output how far it has got) is true. I applied no
variant this round and edited no source file.

## Findings

None that change behaviour, public API or the truth of a statement.
Finding 1 is fixed as worded: approval is asked. The founder's answer is
still needed before merge, as TIDY.md item 2 records.
