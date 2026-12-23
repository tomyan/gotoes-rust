Commit: 5114f1a749e46ad39cf565590df261f68c2fd1c0
Verdict: pass

Note by the slice's builder, not the reviewer. The push's commit rules refused two unpushed commit kinds, so the commits after 9fda39e were rebuilt with the same trees. 65a0547 (`refactor:`) became 4414301 (`slice(Q2):`), because a refactor commit may not change test files' impl lines. f5d40c1 (`tidy:`) became a9579b2 (`test:`, the three test-file comments) and 5114f1a (`tidy:`, the module header), because a tidy commit may change no test file. abdd175, 511ad3a and 1fef638 became 791d3f4, fc45dc7 and 0c7d7c4. Each new commit's tree equals the old one's (`git diff` is empty), and 5114f1a's tree is f5d40c1's, the tree reviewed here. Line 1 names 5114f1a, and the text below keeps the old hashes.

Confirm fidelity review of slice Q2 at `f5d40c1`, against gotoesdev/gotoes at `d9c89c7`. The previous round passed at `511ad3a`. It had already checked the commits since `c3af986`: the `top_up_to_n` resume before the first event (decision 91, `PROTOCOL.md` section 6 at gotoes-meta `2181ce7`) and the rename of `gotoes::LiveStart` to `gotoes::QueryStart`. Two commits follow it, and both touch only `crates/`:

- `1fef638`: the `top_up_to_n` "cut off before any event" test in `resume_latest.rs` becomes a table of three cases.
- `f5d40c1`: comments only. "live start suite" becomes "query start suite" in three places, and the header of the kit's `query_start.rs` is rewrapped.

## Go tests and their status

The table of rounds 1 to 3 stands. Since `c3af986` no Go test file of the slice gained or lost a port.

| Go test | Status at f5d40c1 |
| --- | --- |
| Every Go test and table case of rounds 1 to 3 | Ported, unchanged. Every test function present at `c3af986` is present at `f5d40c1`, under the same name or the renamed name listed below. Every Go test name cited in a comment under `crates/` is still cited. |

Rust tests renamed or changed since `c3af986` (none is a Go port):

| Rust test | Change | Source named |
| --- | --- | --- |
| `gotoes-client` `resume_latest::given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window` | Replaces `..._then_the_request_is_sent_as_it_was`. At `f5d40c1` it is a table of three cases, each cut off after the start line and before any event. (a) `latest_n` 2, `limit` 4, window 5 to 6: resume `{"since_sequence": 4, "limit": 2}`, events `[5, 6]`. (b) `latest_n` 5, window 1 to 2: resume `{"limit": 5}` with no `since_sequence`, events 1 to 5. (c) `latest_n` 5, `limit` 3, window 3 to 5: resume `{"since_sequence": 2, "limit": 3}`, events `[3, 4, 5]`. Each case also checks the first request body exactly. | The comment cites `PROTOCOL.md` section 6 at gotoes-meta `2181ce7`, decision 91, slice Q1's earlier rule, and the cold review's finding 8 and the adversary's A7, A8 and A12. The file header says Go's client does not resume, so no Go test is ported there. |
| `gotoes-client` `resume_latest::given_an_empty_window_cut_off_with_top_up_to_n_then_it_is_not_resumed` | New. Window `count` 0, cut off: no events, one request. | The comment cites `PROTOCOL.md` section 6 at gotoes-meta `2181ce7`. |
| `gotoes-testkit` `fault_tests::query_start_tests::query_start_runs_each_case` | Renamed from `live_start_runs_each_case`. | The comment and module header are unchanged apart from "query start suite" (kit's own suite check, "Not in Go"). |
| `gotoes-testkit` `tests/memory_store.rs::the_memory_store_keeps_the_query_start_contract` | Renamed from `the_memory_store_keeps_the_live_start_contract`. | "New (slice T21): the query start suite". |

## Findings

1. **No ported test was lost.** The list of test functions under `crates/` (the `fn` after each `#[test]` or `#[tokio::test]`) is the same at `f5d40c1` as at `511ad3a`: 2820. Against `c3af986` (2819) it differs only by the four rows above. The table in `1fef638` stays in one test function. Its first case is the one test case of `511ad3a`, with the same inputs and the same expected bodies and events, so nothing is weakened.

2. **The Go names in comments were kept.** The `Test...` identifiers cited under `crates/` are the same multiset at `f5d40c1` as at `511ad3a` and `c3af986`: 771, and `diff` shows no difference. `f5d40c1` changes no comment that names Go.

3. **The new cases agree with their source.** `PROTOCOL.md` section 6 at gotoes-meta `2181ce7` (line 211) says that a `latest_n` query cut off after its start line and before its first event line resumes with `since_sequence` set to one below the window's `first.seq`. Each case checks this against that text:
   - Case (b): a window starting at 1 gives 0, which is the beginning, so no `since_sequence` is sent.
   - Case (c): 3 gives `since_sequence` 2.
   - The limit sent is the smaller of `latest_n` and `limit`, since nothing has been received: 2 in (a), 5 in (b) and 3 in (c). This is decision 88's rule, which `top_up_to_n` keeps (decision 90).
   - In (b), a window of 2 events is topped up to 5 by events appended since, as decision 88 allows.
   Go has no NDJSON client (decision 90; GO-FINDINGS 31), so no Go test covers this behaviour.

4. **The tests pass.** I ran the tests in the scratch worktree at `f5d40c1`, with `CARGO_TARGET_DIR=/tmp/claude-0/s/402399013521/scratchpad/target-fid` and `CARGO_BUILD_JOBS=2`. `cargo nextest run -p gotoes-client -p gotoes-testkit --all-targets --no-tests=fail`, under a 590 s timeout, exited 0: "551 tests run: 551 passed (1 slow), 0 skipped". These are the only two crates `1fef638` and `f5d40c1` touch. A filtered run (`top_up_to_n|query_start`) showed every renamed and changed test above passing. At `511ad3a` the whole workspace passed, 3008 of 3008, and `cargo test --workspace --doc` passed. No other crate changed since then.

5. **The two wording points of the previous round are fixed.** The comment above `the_memory_store_keeps_the_query_start_contract` now says "the query start suite". The header of `crates/gotoes-testkit/src/contract/query_start.rs` is rewrapped with the same words. No point is left open.
