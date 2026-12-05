Commit: 483e1b06faac32968671b9f38a4c393357d3cf3f
Verdict: pass

Second confirm pass on slice K2's proposed rows (founder decision 24): `MAPPING.md` lines 728-765 at 483e1b0 (K1 rows reshaped by K2, and the section "HTTP client, the streams and the store traits"), and `TIDY.md` "2026-12-05, slice K2". The first review was of 3f26abc and the first confirm pass of dc12441. Go reference `gotoesdev/gotoes` at d9c89c7; protocol gotoes-meta fa21491. No code was judged and the gate was not run.

## Findings of the first review (3f26abc)

1. An error ending the stream, against Go and A8's trait: resolved at dc12441. The stream row (MAPPING.md:756) yields the error again on every poll, and `is_terminated` is never true after an error.
2. `Refusal::status` made up from the kind: resolved at dc12441 (MAPPING.md:759, 200 as received).
3. A query the wire cannot carry: resolved at dc12441. `UnsupportedQuery`/`UnsupportedReason` (MAPPING.md:760), kind `NotSupported`, as Go's `client.go:133-138` and M2.
4. `EncodeError` source: resolved at dc12441 (MAPPING.md:740).
5. K1 retries row: resolved at dc12441 (MAPPING.md:742).
6. K1 `Settings` row: resolved at dc12441 (MAPPING.md:730).
7. Waits without a deadline: resolved at dc12441. Each live attempt has `request_timeout` up to its headers, and the heartbeat is capped at 5 minutes (TIDY item 6). Reconnecting without end is section 7's rule and is TIDY item 2 for the founder.
8. Start frame on a reconnect: resolved at dc12441 (it must equal `Last-Event-ID`; TIDY item 15).
9. Blank lines and line precedence: resolved at dc12441 (MAPPING.md:753; TIDY item 14).
10. `FusedStream`: resolved at dc12441 (MAPPING.md:756).
11. Stale K1 batch row: resolved at dc12441 (MAPPING.md:733).

## Findings of the first confirm pass (dc12441)

A. Wording that said an error ends the stream: resolved. MAPPING.md:753 and 755, and TIDY items 3, 7, 13 and 15, now say the error is yielded and the stream reads nothing more after it, which agrees with the stream row (MAPPING.md:756) and TIDY item 1 (yielded again on every poll). "Ends the stream" remains only for `{"done": true}` and `gotoes.stream_end`, which is correct.
B. K1 `Error` row: resolved. MAPPING.md:737 lists `NotSupported(UnsupportedQuery)` with the "reshaped by slice K2" note.
C. TIDY K2 preamble: resolved. It now says items marked "Founder" are the founder's.

No new finding.
