Commit: aebdd0f0462f7bd1b18b32c2222d39518820ba0a
Verdict: fail

Confirm pass of the rows review of slice R1 (founder decision 24) at `aebdd0f`, on `git diff c901493 aebdd0f -- MAPPING.md TIDY.md`, the rows read from the commit. The first pass was at `c90149394b79abe37245bb20cfdb696f143f7b20` (verdict fail, four findings). No build or test was run, as asked. Go reference `d9c89c7`.

## Earlier findings

1. **The client's `start_time` for `Start::Time` (fixed).** The server now sends `from_time` for `from_time` starts as well as `from_interval_ms` (stream route and historical route rows), and the client's `start_time` is the server's `from_time`, "the time the server's store compares with (so rounded to the microsecond on a PostgreSQL server)". This matches the trait row, and the kit's `start_time` cases use a whole microsecond, so every store and the client give one value. The client requires `from_time` on the first start of either time start (client row; `TIDY.md` item 4 tells the lead).
2. **`start_after` of `LatestOfSchemaType` (fixed).** The stores now report one below the boundary only when there is at most one filter and its `schema_types` is empty or holds the type, and `None` otherwise. That is the condition the server uses to send the `id`, so the stores and the client agree. The condition holds exactly where `since_sequence` reproduces the stream (Go `latest_schema.go:52`: the boundary event is selected whatever the filter's `schema_types`). The PostgreSQL read position is limited to the one-filter case, which is not observable. The kit adds a case where two filters give `None`.
3. **The founder's point (open, recorded).** `TIDY.md` "2026-12-23, slice R1" item 1 is still for the founder, and the `LatestOfSchemaType` row and the stream route row cite it. The rows now say what is built under option (a) and that it is the founder's to accept. This is no longer a finding against the rows. One condition stands: the founder's answer on item 1, and on the proposed `PROTOCOL.md` text, is needed before the slice lands, as the brief arranges.
4. **An interval reaching before year 0 (fixed, sent to the lead).** Both routes now write such a `from_time` as `0000-01-01T00:00:00Z` and no longer refuse it as `internal`. The historical route row now says so. `TIDY.md` item 5 puts the choice to the lead with its alternative. Not-blocking note from the first pass (fixed): the kit reopens with `Start::Beginning` when `start_after` is `None`.

The changed row for the test streams (`Faulty` forwards `start_time`; `ScriptedStream` fails the test if it is called) matches their `window` at `aebdd0f` (`gotoes-bench/src/test_store_tests.rs:135-137`, `gotoes-projection/tests/projection/scripted.rs:71-73`).

## Findings

1. **The proposed `PROTOCOL.md` text in `TIDY.md` contradicts itself, and its section 12 entry was not updated for `from_time` starts.** The founder is to approve this text.
   - In the section 7 **Client** bullet (`TIDY.md`, "2026-12-23, slice R1", the third bullet of the proposed text), the edit kept the old replacement and appended the new one. The bullet now says the parenthesis "becomes: '(none after a start frame with an empty `id:` and no event since, and then, for a `from_interval_ms` query, with `from_time` set to the first start frame's `from_time` in place of `from_interval_ms`)'; and the parenthesis says 'with `from_time` set to the first start frame's `from_time` in place of `from_time` or `from_interval_ms`'". These are two different texts for the same parenthesis, and the first leaves out `from_time` queries, which the rows now cover.
   - The proposed section 12 entry, Q4, still reads "A `from_interval_ms` start frame and start line carry the time the server resolved". Under the changed rows and the changed section 6 and 7 text, the start frame and start line of a `from_time` query carry `from_time` too (the time as the store holds it), so Q4 understates what the protocol change does. It also does not mention the year-0 writing.

   Fix: make the bullet say once what the parenthesis becomes, naming `from_time` and `from_interval_ms`, and extend Q4 to match. This changes text only; no row needs to change.

## Not blocking

- With an interval reaching before year 0, the store's `start_time` is the saturated earliest `OffsetDateTime`, while the client's is `0000-01-01T00:00:00Z`. Every event the protocol can carry gives the same selection under either time, and `TIDY.md` item 5 says so. Still, the trait row says "the time the store compares with" without this exception. A clause in the client row would make the row exact.
