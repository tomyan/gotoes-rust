Commit: 5f67c5e5722751599969ac3adfbd671bcf1af40d
Verdict: fail

Cold review of slice B5 (base 4937d00, Go `d9c89c7`, `PROTOCOL.md` gotoes-meta `fa21491`).

## Gate

`scripts/check full` at 5f67c5e: exit 0 ("full gate passed"). It passed on the first run, so the tests stage did not have to be run again.

## Scope checked

- Public surface: the diff adds no `pub` item, no `#[allow]` and no `#[expect]`. The new dev-dependencies match the last row of the section. There is nothing to check for idiom (item 4).
- `gotoes-client/tests/contracts/`: `Remote` matches its row. `NOW_START` is `AfterNewest`, which agrees with the start frame slice B3's route sends for `from_now`. `caught_up` and `buffer` are the kit's defaults, which fits because `Client::query_events` completes only once the start frame is read (`crates/gotoes-client/src/store.rs:78-87`). Lifecycle goes through the served `MemoryStore`. The eight suites and the `#[should_panic]` lifecycle record match their rows: the expected panic text is the whole case message, and the kit's order (`lifecycle.rs:26-33`) bears out the claims about which cases run and which do not.
- `all_stores.rs` compared with `internal/testutil/eventstore_test.go` and `example_migration_test.go`. Each port agrees with Go, or is stricter as its comments say: `TestStreaming` wants all three events, and Go's test accepts at least one. `TestIdempotency` accepts both of Go's forms (`eventstore_test.go:82-89`).
- The protocol suite compared with `PROTOCOL.md` sections 2 to 10. Most checks quote the protocol's rules correctly: the seq_ref structural and finding rules, W19, the batch's 409 fields, section 6's filter table and options, section 7's headers, start frame, `gotoes.stream_end` and `Last-Event-ID`, section 9, and the section 10 kind/status table. The exceptions are below.

## Findings

1. **The suite refuses response fields that `PROTOCOL.md` lets a server add.** Section 2 (`PROTOCOL.md:23`) says: "A client must ignore a response field this document does not define, so that a server may add response fields." The suite does not allow that:
   - `crates/gotoes-server/tests/protocol/events.rs:90-91` requires the event object's keys to be exactly `["data", "metadata"]`;
   - `events.rs:102-112` compares the whole `metadata` object for equality with the eight fields it expects;
   - `queries.rs:67-68` requires each NDJSON line's keys to be exactly `["event"]`.

   A server that meets the protocol and adds a field, such as the Go server it is meant to be pointed at, fails `given_an_append_then_its_event_object_is_section_8s` and `given_a_query_then_each_line_is_an_event_object_and_the_last_is_done`. The section's row says "What a check sends and expects is what PROTOCOL.md says, so that the same checks can be pointed at the Go server". These checks go further than the protocol. To check section 8 and still allow additions, they should compare the fields section 8 defines and ignore any others.

2. **A rule this port chose is checked as if it were a protocol rule.** `streams.rs:276-284` (`refused_streams`) expects `GET /v1/events/stream` with no `query` parameter to be refused with 400 `invalid_request`. Section 7 (`PROTOCOL.md:208-210`) does not say what a request with no `query` parameter gets. That refusal is slice B3's choice, recorded as an open lead item (`TIDY.md` slice B3 entry, item 3, line 667: "A request with no `query` parameter is refused rather than read as `{}`"). Go's natural reading (`Query().Get` returns `""`) differs. Pointed at another server, the suite would report a protocol failure where the protocol leaves the behaviour open. `TIDY.md` "2026-12-07, slice B5" does not list it. Either take that case out of the suite, or record it in B5's TIDY entry as a port rule that the suite checks.

3. **The heartbeat check is looser than its comment, its test name and its row say.**
   - `streams.rs:248-249` (doc) and the test name at `streams.rs:303` say "a heartbeat comment comes within three of the intervals the server states". The code allows `stated_interval * 3 + DEADLINE` (`streams.rs:254`), which is three intervals plus 5 s.
   - With the Rust run's 100 ms heartbeat (`target.rs:46`), the check accepts a first heartbeat up to 5.3 s after the start frame, which is 53 intervals. So it does not check section 7's rule.
   - `MAPPING.md`'s row lists "a heartbeat within the interval the server states" among what is checked, which is not true.
   - The same row says "The Rust run serves with a heartbeat of 100 ms, so that check waits about 0.3 s". It waits about one interval, 0.1 s, since B3's route sends the first heartbeat one interval after the 200, and it accepts up to 5.3 s.

   Either tighten the bound, for example three intervals plus a small fixed margin with the number explained, or make the doc comment, the test name and the row state the bound the code uses.

## Observations (not findings)

- `queries.rs:16` and `streams.rs:119` require `Content-Type` to equal the bare media type. The JSON checks (`events.rs:38-42`) accept parameters (`starts_with`). A server that sends `application/x-ndjson; charset=utf-8` fails. `PROTOCOL.md` writes the bare value, so this follows the text, but the two kinds of check are inconsistent.
- `conventions.rs:24-38` (`other_methods`) requires a section 10 kind for a known path asked with another method. That rules out the 405 that Go's `sse` handler answers (`TIDY.md` B3 item 14). This is the literal reading of sections 2 and 10, and `TIDY.md` "2026-12-05, slice B1" item 7 holds it open for the founder. If that item adds a 405 kind, this check has to change.
- `batches.rs:291-300`: when the suite is pointed at a server that meets section 5, this test fails. `TIDY.md` B5 item 3 says so, but a person running the suite against the Go server has to know that one failure is expected. The lead may want the test to skip itself when `GOTOES_PROTOCOL_BASE_URL` is set.
- Requirement: the store lifecycle suite does not pass on the client, against phase B step 5's "the contract suites pass". The approved row records this, and `TIDY.md` B5 item 1 sends it to the founder. It is not a finding of this review.
- `remote.rs:30` and `target.rs:65` drop the serving task's result. The row states this, and when the server stops the client's or the suite's requests fail under their deadlines, so the failure is not hidden.
