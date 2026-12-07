Commit: 9222bba80b860c6c02dbaf6995025bd43f2409f7
Verdict: pass

Cold review of slice B5 (base 4937d00, Go `d9c89c7`, `PROTOCOL.md` gotoes-meta `fa21491`). This is the confirm pass on 9222bba. The first round, at 5f67c5e5722751599969ac3adfbd671bcf1af40d, failed with three findings. Each is kept below with its resolution.

## Gate

`scripts/check full` at 9222bba exited 0 ("full gate passed"), on its first run. At 5f67c5e it had also exited 0.

## First-round findings and their resolution

1. **The suite refused response fields that `PROTOCOL.md` lets a server add** (section 2, `PROTOCOL.md:23`). The places were `events.rs:90-91` and `102-112` (exact keys, and equality on the whole `metadata` object) and `queries.rs:67-68` (an NDJSON line's keys had to be exactly `event`).
   **Resolved.**
   - `event_object` (`events.rs:76-105`) now compares only the fields section 8 defines. It still checks that `erasure` and `origin.agent` are absent and that `origin.actor` is empty, which is what sections 3 and 8 say for a server without authorisation.
   - `event_lines` no longer checks the line's keys. `query_lines` checks only that the last line has `done: true` and no `event`.
   - `assert_event` (`streams.rs:155-175`) finds `id`, `event` and `data` by name, each present once, and allows other fields.
   - `Content-Type` is now read by its media type (`wire.rs:38-42`, `92-97`), with parameters and case ignored, in every check, the stream's headers included (`streams.rs:120-121`).
   - The row of `MAPPING.md` now says this.

2. **A rule this port chose was checked as if it were a protocol rule**: a stream request with no `query` parameter was expected to be 400 `invalid_request`.
   **Resolved.**
   - That case is removed. A comment at `streams.rs:291-292` says why, and `TIDY.md` "2026-12-07, slice B5" item 7 records it for the lead.
   - The malformed `query` cases that remain, not JSON (`%7B`) and not an object (`%5B%5D`), follow section 7 ("the URL-encoded JSON object of section 6") read with section 2's strictness.

3. **The heartbeat check was looser than its comment, its test name and its row said.** It allowed three intervals plus 5 s.
   **Resolved.**
   - The bound is now three stated intervals plus `HEARTBEAT_MARGIN`, 500 ms (`streams.rs:258-269`). The constant gives the reason for its number.
   - `Open::piece` no longer raises its timeout to at least 5 s (`wire.rs:63-74`), so the bound applies as written. Every other caller passes `DEADLINE` itself (`streams.rs:51`, `63`).
   - The doc comment states the margin.
   - The row's arithmetic is now correct: about 0.1 s waited and up to 0.8 s accepted at 100 ms, and up to 45.5 s at 15 s.
   - The row's "Checked" list says "within three of the intervals the server states" and leaves out the margin, but its "Deadlines" text states the margin in full in the same row. I do not count that as a finding.

## Other changes since 5f67c5e, checked

- **`TestWaitForSequence`** (`all_stores.rs:229-247`) matches Go's `eventstore_test.go:200-229`. The wait for the appended sequence must return. The wait for `seq + 1000` under Go's 100 ms deadline must not return `Ok`: a refusal or the deadline both pass, as Go's `require.Error` accepts either. The test runs on the memory store and on the client. The row and `TIDY.md` item 6 (16 tests) are updated to match.
- **`named_in_the_query`** (`streams.rs:304-314`) applies section 2 and W19 to the stream's `query`: an undefined field, and `7.0`, `1e0` and `-0`, must each be refused naming the field. That is `PROTOCOL.md`'s text.
- **`any_refusal`** now asks only that `message` is a string. Section 10 does not require it to be non-empty, so this is correct.
- **`other_methods`** checks the error body only when the status is 400 or above. That fits sections 2 and 10, which do not fix the status (Go's `sse` answers 405; `TIDY.md` B1 item 7). The doc comment says "when refused".
- **The SSE field parser** (`streams.rs:77-88`) splits at the first colon and drops one leading space, as the event-stream format does. A line with no colon is a field name with an empty value.
- **`TIDY.md`**: item 2 is marked accepted by the lead, and items 7 and 8 are added. These are statements for the lead. They make no change to code or to public items.
- **No public items**: the slice still adds no `pub` item, no `#[allow]` and no `#[expect]`.

## Observations (not findings)

- `batches.rs:287-296`: when the suite is pointed at a server that meets section 5, this test fails. `TIDY.md` B5 item 3 says so.
- The store lifecycle suite does not pass whole on the client, against phase B step 5's "the contract suites pass". The approved row records this, and `TIDY.md` B5 item 1 sends it to the founder.
- `all_stores.rs:235` uses `ITEM_DEADLINE` (2 s), whose doc comment speaks of a stream's items, as the deadline for the first wait. The number is fine, but the name does not describe this use.
