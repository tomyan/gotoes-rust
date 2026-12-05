Commit: 260edb5fd6ac6589e3fb18a22817ba49f9905331
Verdict: pass

Confirm pass of the rows-first review of slice B3 (founder decision 24). The first pass was at 1d07781fc1e6919e5545a6780f28546fccc659a5 (verdict fail, 8 findings). Read from the commits only: `git diff 1d07781 9a462d6 -- MAPPING.md TIDY.md`, Area S "The live stream route (slice B3)" of `git show 9a462d6:MAPPING.md` (the §7 route row, MAPPING.md:399), and TIDY.md "2026-12-05, slice B3" items 7 and 9-13. Go reference: /home/user/gotoes at d9c89c7, package `sse`.

Earlier findings:
1. Reads before the 200 without a deadline: answered. The row now counts `max_connection_duration` from the request's arrival, bounds the historical reads and the live query's future by it, and answers 500 `internal` when they have not finished; TIDY B3 item 13 records this for the lead, beside Go's answer (403 with the error text, which matches `sse/handler.go:61-66`).
2. Start frame above 2^53 - 1: answered. The row refuses a start from `since_sequence` or `Last-Event-ID` above `MAX_SEQUENCE` with 400 `invalid_request`, and answers a start found from the store above it with 500 `internal`; TIDY B3 item 11 records it.
3. `Connection: keep-alive`: answered. The row says the header is not set; TIDY B3 item 12 records the choice and the reason for the lead. (The claim that section 7 does not list the header cannot be checked here: `PROTOCOL.md` is not in the checkout.)
4. Missed heartbeats: answered. The row states Go's `time.Ticker` behaviour (one heartbeat for a stall, later ones keep their times) and names `MissedTickBehavior::Skip`, which does that.
5. `from_now` start with no match, and its `to_sequence`: answered. The row states 0 when none matches and that the `from_now` historical read carries no `to_sequence`; the fallback for the other starts refers to that same read.
6. Order of `Last-Event-ID` and the filter limits: answered in substance. The header is now read first, then the query parameter, its JSON, the filter limits and the options, as Go reads `streamOptions` (`sse/handler.go:44`) before the narrowing and the query; TIDY B3 item 7 states the order. But see new finding A on the row's wording.
7. TIDY B3 item 9 on `wait_for_sequence`: answered. The item now says the memory store's `wait_for_sequence` does answer whether `to_sequence` has been assigned (true at 9a462d6, `crates/gotoes-memorystore/src/traits.rs:117-123`), and gives the real limit: assigned is not the same as passed by this stream.
8. Schema type holding a line end: answered. TIDY B3 item 10 records it for the founder as a Go finding (`sse/protocol.go:13-15`), and the row refers to it.

New finding:
A. MAPPING.md:399 (the §7 route row, "Request") says "`Last-Event-ID` is read first, as Go's handler reads it before anything else of the request (`sse/handler.go:44`)". That is not true of Go: the handler calls `h.config.Subscriber(request)` (`sse/handler.go:39`), which reads the request to authenticate the subscriber, before `streamOptions` at line 44. TIDY B3 item 7 states it correctly ("before the narrowing and the query"). The row should say the same, for example "as Go's handler reads it before the narrowing and the query (`sse/handler.go:44`; the authentication Go does first is not part of this route)". This is a wording fix only; the order the row decides is right.

No new idiom problem: the public items (`Server::with_stream_settings`, `Server::stream_settings`) did not change. The new choices in the row (items 11, 12, 13 and the order of item 7) are each recorded in TIDY B3.

Second confirm pass, at 260edb5fd6ac6589e3fb18a22817ba49f9905331. Read from the commits only: `git diff 9a462d6 260edb5 -- MAPPING.md`. The only change to MAPPING.md is the route row's wording on Go's order, which now reads "as Go's handler reads it before the narrowing and the query (`sse/handler.go:44`; Go's earlier subscriber resolution is authorisation, phase C)".
A. Answered. This is true of Go at d9c89c7: `h.config.Subscriber(request)` runs at `sse/handler.go:39`, before `streamOptions` at line 44, which runs before the narrowing (lines 51-57) and the query (lines 61-63). The phrase "phase C" agrees with the tests row, which leaves the authorisation tests to phase C. Nothing else in MAPPING.md or TIDY.md changed. I have no remaining finding.
