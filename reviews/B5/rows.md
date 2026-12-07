Commit: 246497dcbdab8b81ffb1e1fe0896a94724012f5c
Verdict: fail

Rows-first review (founder decision 24) of slice B5: the new section of `MAPPING.md`, "The contract suites over HTTP, and the protocol suite (slice B5)" (`MAPPING.md:970-984` at 246497d, `git diff 4937d00 246497d -- MAPPING.md`). Read against `PLAN.md` phase B step 5 (`PLAN.md:136`), Go `d9c89c7` (`internal/testutil/harness.go`, `eventstore_test.go`, `example_migration_test.go`), `PROTOCOL.md` at gotoes-meta `fa21491`, and the kit's API at 246497d (`crates/gotoes-testkit/src/factory.rs`, `contract/lifecycle.rs`, `contract/support.rs`). `scripts/check` was not run, because there is no code to check yet.

Item 4 (Rust idiom): the section adds no public item, and none of its rows describes one, so there is nothing to check for idiom. The findings below are on items 2, 3, 5 and 7, and on the claim that no public item is needed.

## Findings

1. **The protocol suite cannot be pointed at another server, which is what `PLAN.md` asks for (items 2 and 3; `MAPPING.md:980`, `PLAN.md:136`).** `PLAN.md` phase B step 5: "A protocol test suite that takes a base URL is kept separate, so that it can be pointed at the Go server when that exists." In the row, each check is "an `async fn` of the test crate taking the server's base URL ..., not public", and the only thing that calls it is a `#[tokio::test]` that starts `gotoes_server::Server` over a `MemoryStore` on `127.0.0.1:0`. Nothing outside `gotoes-server`'s test crate can call those functions, and nothing gives them a base URL from outside. So the suite can be pointed at a server only by editing test code. The suite also sits inside `gotoes-server`'s own test crate, so it is not "kept separate" in any sense beyond being in its own directory. The row still says "the same checks can be pointed at the Go server's base URL when it exists". Making that true needs one of these:
   - a public item: a crate (unpublished) or a binary whose entry point takes a base URL. That needs rows.
   - an input read by test code, such as an environment variable. That raises the question of what the test does when the input is unset, which `CLAUDE.md` ("do not skip") touches.

   Either way the choice belongs to the founder. The slice's statement that it "adds no public item" settles it without asking. The row needs to name how the suite is pointed at a server other than the one the test starts, and to send that choice to the founder.

2. **The lifecycle record stops at the first failing case, so the cases after it never run on the client, yet the row says they pass (items 5 and 7; `MAPPING.md:978`).** `assert_store_lifecycle` (`crates/gotoes-testkit/src/contract/lifecycle.rs:26-33`) runs, in order: `refusal_cases`, `delivered_while_started`, `close_cases`, `historical_without_start`, `historical_after_close`, `transition_cases`. A test under `#[should_panic]` passes at the first panic. That panic is in the first case of `close_cases` (`contract/lifecycle_close.rs:27`). So these never run over the client:
   - the other two close cases;
   - both historical cases;
   - every transition case.

   The row says "The other two close cases fail the same way; every other case passes (... the historical cases and the transitions)". Nothing checks that. The record also does not pin why the case fails. `named` panics with `contract case failed: <name>: <message>` (`contract/support.rs:77`). An `expected` that names only the case would also pass on a timeout, a hang up to the kit's deadline, or a kind other than `Other`. The row also has to be weighed against `PLAN.md:136`, "The contract suites pass on the client": one suite does not pass. Whether step 5 is met with that suite failing is the founder's call, and the row should say so outright, not only point to a `TIDY.md` entry (see finding 5). Two honest ways out:
   - the kit exposes its lifecycle cases one by one, or a way to leave one out. That is a public item, so it needs a row.
   - the founder accepts the gap.

   Both go to the founder, which again contradicts "adds no public item". At the least, `expected` should name the case and the kind it reads (`Other`), and the row should state which cases are not run.

3. **`sequence_not_committed` is listed as a kind a client cannot cause over HTTP, but it can (item 7; `MAPPING.md:980`).** The row leaves out of the protocol suite the "kinds a client cannot cause over HTTP on a running store (..., `sequence_not_committed`, ...)". Section 6 carries `at_least_sequence`. The memory store refuses a read whose target is above the highest sequence it has assigned with `Error::SequenceNotCommitted` (`crates/gotoes-memorystore/src/query.rs:80-87`, Go's `refuseUncommitted`). The server answers that kind (B2, `TIDY.md:645`, item 6 done). Section 10 gives it 409 with `wanted` and `highest` (`PROTOCOL.md:312`). A check can cause it without assuming what the store holds, for example with `at_least_sequence` of 2^53 − 1. So either the list is wrong or the check is missing. Bring it into the suite, or give the true reason it is left out.

4. **The section 3 check asserts a rule `PROTOCOL.md` does not state (item 2; `MAPPING.md:980`).** The row checks that "an `Authorization` header is not interpreted" on a server without authorisation. Section 3 (`PROTOCOL.md:32-34`) says the protocol does not interpret the header, and that how a server turns it into a caller "is the server's configuration". A server "may run with no authorisation at all". It does not say that such a server must accept and ignore the header. The row itself says "what a check sends and expects is what `PROTOCOL.md` says". This check would decide a rule the protocol leaves open, and would then hold the Go server to it. Either cite the text that requires it, send it to the founder as a protocol question, or drop it.

5. **The row points to a `TIDY.md` entry that does not exist at this commit (item 7; `MAPPING.md:972`, `:978`).** The section and the lifecycle row send the founder to `TIDY.md`, "2026-12-07, slice B5". At 246497d `TIDY.md` has no such entry (`grep -n "slice B5\|2026-12-07" TIDY.md` finds only the T12 item at line 800). The founder questions these rows depend on cannot be reviewed with them: the lifecycle gap, and whatever the protocol suite finds. The rows should state those questions themselves, or the entry should be written in the same commit as the rows.

6. **Finding 101 is presented as answered by this slice, but `TIDY.md` already records it as met (item 7; `MAPPING.md:972`, `:982`).** `TIDY.md:857` records finding 101 as met by slice B3: `gotoes-server`'s integration tests call every route through `gotoes-client`, `public_api_routes.rs` included. The B5 row says the slice "answers" finding 101. Its finding-101 row says the kit's suites cover "every route but health", which reads as though health were left unchecked, although B3's tests already run it through the client. The row should say that B5 adds to a finding that is already met (the protocol suite now checks the server without the client) and should not claim to close it.

7. **Waits in the protocol suite are described without deadlines (item 5; `MAPPING.md:980`).** `CLAUDE.md`: "Every wait has a deadline, and the code says where the number came from." The row describes several waits:
   - the NDJSON end;
   - the stream's start frame and event frames;
   - `gotoes.stream_end`;
   - the wait route's 408;
   - the heartbeat, for which the check "waits for the interval the server states".

   It gives no deadline for any of them, and no source for the numbers. For the heartbeat, a server that states section 11's 15 s would use more than half of the suite's 30 s budget on that one check, and the row means the suite to run against such servers. The row should give each deadline and where it comes from.

8. **What happens when the server fails to serve is not stated (item 5; `MAPPING.md:976`, `:980`).** Both rows serve with `axum::serve` "in a task of the test's runtime". Neither says what becomes of that task's result. If the spawned future's error is dropped, a failure to serve shows up later, and indirectly, as a client connection error in some case. The row should say that a serve error fails the test.

## Checked and correct

- **The memory store's start.** `NOW_START = AfterNewest`, and the provided `caught_up`, hold for the client. `Client::query_events` completes only once the start frame has been read (`crates/gotoes-client/src/store.rs:78-85`), and the server opens the memory store's stream before it writes that frame.
- **Refusals over the client.** They repeat on every poll (`crates/gotoes-client/src/stream.rs:177-180`). So the kit's `live_refused`, which reads twice, can pass for `StoreNotStarted` and `StoreClosed`.
- **The closed-store case.** Answering a closed store's `StreamClosed` with `internal` is slice B2's row (`MAPPING.md:407`). `PROTOCOL.md` section 10 has no kind for it, so the client reads it as `Other`, as the row says.
- **`TestIdempotency`.** Accepting either outcome matches Go (`eventstore_test.go:78-89`).
- **Go tests left out.** The reasons for leaving out `TestExample_OldStyle` and `TestExample_Specific` hold (`example_migration_test.go:22-84`). Leaving `TestWaitForSequence` to slice B4 is consistent with that slice.
- **Dependencies.** At 246497d, `gotoes-server` already dev-depends on `gotoes-client`. `gotoes-client` already takes `hyper` and `hyper-util`. The dependencies the row lists as new are new at this commit.
