Commit: 0ea91270ee9e157a100ab63795ea0195b989e4bb
Verdict: pass

Rows-first review (founder decision 24) of slice B5, second confirm pass at 0ea9127 (`0ea91270ee9e157a100ab63795ea0195b989e4bb`), reading `git diff c1e1973 0ea9127 -- MAPPING.md`. Every finding of both earlier rounds is resolved; see "Second confirm pass" at the end. The first confirm pass, at c1e1973 (`c1e1973cda043b72caad3ebfa1b641057fff3aa9`), follows as it was written.

First confirm pass: Round 1 reviewed 246497d (`246497dcbdab8b81ffb1e1fe0896a94724012f5c`) and failed it with eight findings. This pass reads `git diff 246497d c1e1973 -- MAPPING.md TIDY.md` and checks each of those findings against the rows at c1e1973. Where a row's claim depends on code or configuration already in the tree, I read that too: `crates/gotoes-client/tests/contracts/lifecycle.rs` at c1e1973, `.config/nextest.toml`, and the slice B4 rows (`MAPPING.md:248`, `:436`). `scripts/check` was not run, because this is a rows review.

Item 4 (Rust idiom): the section still adds no public item, and none of its rows describes one, so there is nothing to check for idiom. Using `GOTOES_PROTOCOL_BASE_URL` to point the suite at another server is test-crate input, not a library option, so it is not test-only behaviour in library code. The row hands that choice to the lead (`TIDY.md` "2026-12-07, slice B5", item 2), and it names the alternative that would need rows.

## Round 1 findings, at c1e1973

1. **The protocol suite could not be pointed at another server: resolved.** The row now has the tests read `GOTOES_PROTOCOL_BASE_URL`. When it is set they run against that URL. When it is unset they serve the Rust server, and that is what the gate runs, so no test is skipped. No library reads the variable. The choice is recorded as TIDY item 2, with the public-entry alternative named. One new problem with the command the row gives is new finding A below.
2. **The lifecycle record stopped at the first failing case: resolved.** The row (`MAPPING.md:978`) now states three things:
   - which cases pass on the client: the refusals for each of the seven selectors, and delivery while started;
   - that the cases after the first close case do not run;
   - that one suite does not pass, against phase B step 5.

   TIDY item 1 puts this to the founder with options (a) to (c). The test at c1e1973 expects the whole panic message, `...: the blocked read: Some(Err(Other)), want Some(Err(StreamClosed))` (`crates/gotoes-client/tests/contracts/lifecycle.rs:17`). So a timeout, or any kind other than `Other`, fails the test.
3. **`sequence_not_committed` was listed as a kind a client cannot cause: resolved.** It now appears under section 10's checks: a historical query whose `at_least_sequence` is above every stored sequence, answered with `wanted` and `highest`. It has been removed from the not-checked list.
4. **The section 3 check asserted a rule `PROTOCOL.md` does not state: resolved.** The `Authorization` check is gone. What remains, that the owner named is stored and the origin is empty, is `PROTOCOL.md:66` and `:73`.
5. **The `TIDY.md` entry did not exist: resolved.** "2026-12-07, slice B5" now exists, with items 1 and 2 (`TIDY.md:885-890`). The 408 row cites that entry for something it does not hold; that is new finding B.
6. **Finding 101 was claimed by this slice: resolved.** The section text and the finding-101 row now credit slice B3 (`TIDY.md` "2026-12-06, factoring review c92c29f"). This slice is described as adding to B3's work.
7. **Waits had no deadlines: partly resolved.** The deadlines are now stated with their sources:
   - 5 s for a response or for the next frame of a stream, which is nextest's slow-test report, `.config/nextest.toml:12`;
   - for the heartbeat, three intervals as the server states them, plus those 5 s, which is section 7's rule for a client.

   But the row's claim about a run against a server stating 15 s is not true under the command it gives. That is new finding A.
8. **What happens when the server fails to serve was not stated: resolved.** The row now says that if the serving task ends, the client's requests fail with `Error::Transport` and the case fails on that error.

## New findings at c1e1973

A. **The command the row gives for pointing the suite at another server kills the heartbeat check against a server with a 15 s interval (items 5 and 7; `MAPPING.md:980`).** The row gives `GOTOES_PROTOCOL_BASE_URL=http://host:port cargo nextest run -p gotoes-server --test protocol` as the way to point the suite at another server. It says that against "section 11's 15 s it waits up to 50 s, which is a run outside the gate". That command uses nextest's default profile. In that profile, `slow-timeout = { period = "5s", terminate-after = 2 }` (`.config/nextest.toml:12`, with the comment at lines 1-2) kills every test still running after 10 s, whether or not the gate is the one running it. The first heartbeat from a server whose interval is 15 s comes at about 15 s, so nextest kills the check before then. That is exactly the case PLAN step 5 has in mind, the Go server, whose heartbeat is 15 s (`PROTOCOL.md` section 11, from Go's `sse` defaults). So the check fails against that server whatever the server does. The row should do one of these:
   - name a nextest profile with a longer deadline for that run. A new profile is a change under `.config/` that `CLAUDE.md` asks to be recorded in `FACTORY.md`.
   - bound the heartbeat check so it fits within 10 s. For example, it could check the stated header and wait for a heartbeat only when three intervals fit within the deadline, and the row should say which.
   - state that a server with a heartbeat interval above about 1.5 s cannot be checked by this command, and send that to the lead.

B. **The 408 row cites a `TIDY.md` entry that does not record it (item 7; `MAPPING.md:980`).** The not-checked list says the wait's 408 `wait_timeout` is not reached on the memory store, which "refuses a sequence not yet assigned at once, slice B4's row, so the Rust run would answer 500". It cites `TIDY.md` "2026-12-07, slice B5" for this. That entry holds only items 1 (lifecycle) and 2 (base URL), and neither mentions the wait. The behaviour itself is already recorded: slice B4's rows (`MAPPING.md:248`, and `:436`, where Go's `TestServer_WaitForSequence_Timeout` is ported as "500 with the store's text ... not a timeout"). The reference should either point there, or a TIDY item should be added that says what is left open. One such open point: on a server whose store refuses at once, a client cannot cause the 408 in section 9. The same edit should also fix the clause "which `gotoes-server`'s tests check through stand-in stores". It now follows the 408 parenthesis, so it no longer clearly covers the kinds in the list before it. Before this change it did.

## Checked and correct at c1e1973

- The section still adds no public item. The rows that could have needed one (the lifecycle gap, and a public entry point for the protocol suite) now name the public alternative and give the choice to the founder or the lead.
- `sequence_not_committed` can be caused on the memory store (`crates/gotoes-memorystore/src/query.rs:80-87`). It can also be caused on any store without assuming what the store holds.
- The 5 s source is correct: `.config/nextest.toml:12` reports a test as slow at 5 s.

## Second confirm pass, at 0ea9127

- **A, resolved.** The command for another server is now `GOTOES_PROTOCOL_BASE_URL=http://host:port cargo test -p gotoes-server --test protocol`, and the row gives the reason: against a server stating 15 s, the heartbeat check waits up to 50 s, past the 10 s at which the workspace's nextest profile kills a test (`.config/nextest.toml:12`). `cargo test`'s libtest harness only reports a long-running test and never kills one. The check's own wait is still bounded: three stated intervals plus 5 s. So the wait has a deadline, and the documented run can complete. The gate's run serves the Rust server with a 100 ms heartbeat and stays under nextest's limit.
- **B, resolved.** The 408 `wait_timeout` exclusion now cites area S, slice B4's rows, and Go's `TestServer_WaitForSequence_Timeout`. That matches `MAPPING.md:248` (the memory store's wait refuses at once) and `MAPPING.md:436` (500 with the store's text, plus the 408 checked through a stand-in store). It no longer cites the B5 `TIDY.md` entry. The clause "which `gotoes-server`'s tests check through stand-in stores" now follows the list of kinds it covers.
- No other line of the section changed between c1e1973 and 0ea9127. The section still adds no public item, so there is nothing to check for idiom, and I have no remaining finding that changes behaviour, the public API or the truth of a statement. The questions the rows send on are for the founder (`TIDY.md` "2026-12-07, slice B5", item 1, the lifecycle suite on the client) and the lead (item 2, the environment variable). They are not open findings of this review.
