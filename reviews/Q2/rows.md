Commit: a247a4416b82870fa2b425aa7e49269123c0519d
Verdict: pass

Confirm pass of the rows-first review (founder decision 24) of slice Q2's proposed rows: `MAPPING.md` area A, "The start window, and resuming a cut-off `latest_n` query to a fixed end (slice Q2)", and `TIDY.md` "2026-12-18, slice Q2" items 1 to 6, at a247a44. The first pass was at fa956affe5d0517af552c48e41dc844687ec41b6 and failed with nine findings. Each is checked below against `git diff fa956af a247a44 -- MAPPING.md TIDY.md`. Nothing was built or run, as asked.

## Earlier findings

1. **`TIDY.md` entries the rows cite did not exist: resolved.** `TIDY.md` now has "2026-12-18, slice Q2" with items 1 to 6. The rows cite item 1 (the rename of `LiveStart`), item 2 (a cut-off before the first event), item 3 (PostgreSQL's departure), and item 4 (the server holding events). Items 5 and 6 record the `from_now` start and the end at the count.

2. **A historical `from_now` query's `after` was 0, against section 6: resolved.** The memory row now gives the highest sequence assigned when the query is made. The PostgreSQL row gives the table's highest assigned sequence (`readSequenceBounds`), read when the query is made, and a failure of that read refuses the stream. Both match section 6's "as section 7's start frame gives it". `TIDY.md` item 5 records the extra PostgreSQL query.

3. **A cut-off before the first event changed the result: resolved.** The resume row now says what happens when no event has been yielded:
   - an empty window ends the stream;
   - a window with events resumes with `since_sequence` = `first.seq` − 1 (absent when that is 0) and `to_sequence` = `last.seq`.

   This selects the set first selected, because a window is a contiguous run of the matching events and `limit` keeps the oldest of them. With `top_up_to_n`, Q1's repeat is kept, as decision 88 has it. The protocol's silence on this case is put in `TIDY.md` item 2 and sent to the lead.

4. **The client accepted a window it could not use: resolved.** The start-line row now requires a `window` when the request has `latest_n`, with `count` at most n and at most the request's `limit`; a start line without one is `Error::Response`. A window on a request without `latest_n`, which includes every resumed request, is neither read nor kept, so `window()` stays `None` as the `LiveStart` row says. The start-frame row applies the same rules to the first start frame and to reconnects.

5. **The default resume was not bounded by the window: resolved.** The client now ends the stream once it has yielded the window's count (by default), or n or the `limit` (with `top_up_to_n`, and for a query with `limit`), without reading further. This is section 6's Rust-client text, and it also covers `limit`. A resumed response therefore cannot add events beyond the window. The change from Q1 (an error line after the last event is no longer seen) is stated in the row and in `TIDY.md` item 6.

6. **PostgreSQL's historical read was not tied to its window: resolved.** A historical `LatestN` read's upper bound is now the smaller of `to_seq` and the window's last sequence, and an empty window ends the read with no further query. This is recorded as a departure from Go in `TIDY.md` item 3 and for `GO-FINDINGS.md`. On `to_seq`: the latest-n query that the window is read from already applies `to_seq`. `resolve_start` passes `to_seq: self.selection.to_seq` (crates/gotoes-postgres/src/ordered_reader/start.rs:82-91 at a247a44), so the window counts after `to_seq`, as the `LiveStart` row requires.

7. **The server holds up to n events under a filter/map: resolved as a founder question.** The row now states why the events are held rather than read twice: a second pass would run the caller's filter/map again and could pass other events, so the window would not describe what is sent. That reason holds. The cost, bounded only by the caller's n, is put to the founder in `TIDY.md` item 4. The choice is no longer made silently.

8. **A window `seq` above 2^53 − 1 was not handled: resolved.** On the historical route a start, `first.seq` or `last.seq` above 2^53 − 1 is answered 500 `internal` before the 200. On the stream route a window sequence above that limit is sent as `gotoes.error` `internal`, as such a start is.

9. **`LiveStart` and its texts no longer described what they do: resolved, with the rename open.**
   - The trait keeps its name. Its documentation says it serves any query's stream and that the name comes from the live start frame. The rename is put to the founder in `TIDY.md` item 1.
   - `UnsupportedReason::NotLive` is renamed `SnapshotStart`, displayed as `the start of a snapshot's stream is not supported`. This is a breaking change, and the row says so.
   - The stores' operation text becomes `the start of a snapshot's stream`, and each store's `Error::NotSupported` documentation says so.
   - No inherent `window` or `start_after` is added on `gotoes_client::QueryStream`. Whether historical callers should reach the window through a trait with this name now rests with the item 1 question. I do not count it as a separate finding.

## New findings

None.

## Notes (not findings)

- The resumed response is still not checked for an event above the `to_sequence` the client sent. The client stops at the count, so such an event can only replace one of the window's own events. That needs a server outside the protocol. Q1 and K2 did not check `to_sequence` either, so this slice does not introduce it.
- "Cut off before any event" is read as after the start line. A response cut off before its start line has given no window, and is an attempt of the opening (the future completes only after the start line). The rows imply this but do not say it.
