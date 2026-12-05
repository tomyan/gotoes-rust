Commit: dc1244133e54e1376341b8199db91c253f955bb3
Verdict: fail

Confirm pass on slice K2's proposed rows (founder decision 24): `MAPPING.md` lines 728-765 at dc12441 (K1 rows reshaped by K2, and the section "HTTP client, the streams and the store traits"), and `TIDY.md` "2026-12-05, slice K2". The first review was of 3f26abc. Go reference `gotoesdev/gotoes` at d9c89c7; protocol gotoes-meta fa21491. No code was judged and the gate was not run.

## Earlier findings, checked against dc12441

1. Error ending the stream: resolved, apart from leftover wording (new finding A). The stream row (MAPPING.md:756) now yields the error again on every poll, as Go's `ErrorStream` and A8's trait do. `is_terminated` is never true after an error. TIDY item 1 is now the lead's and follows Go.
2. `Refusal::status` made up from the kind: resolved. MAPPING.md:759 keeps the status received (200), and TIDY item 9 agrees.
3. Wrong kind for a query the wire cannot carry, and no reason accessor: resolved. MAPPING.md:760 adds `UnsupportedQuery` with `reason() -> UnsupportedReason` (`#[non_exhaustive]`, with the filter position as data), kind `NotSupported`, Go's `<operation> is not supported` text, and `Error::NotSupported`. This matches `client.go:133-138` and M2. The K1 `Error` row was not updated (new finding B).
4. `EncodeError` source: resolved. MAPPING.md:740 now covers the query's start time and says what the source is.
5. K1 retries row: resolved. MAPPING.md:742 names the live-stream exceptions and the historical `POST`.
6. K1 `Settings` row: resolved. MAPPING.md:730 gives `request_timeout` and `max_response_bytes` their meaning for queries.
7. Waits without a deadline: resolved. Each live attempt has `request_timeout` up to its status and headers. The heartbeat is capped at 5 minutes, and the cap and its source are recorded in TIDY item 6. The duplicated 0 in the wording is gone. Reconnecting without end stays, as section 7 requires, and is TIDY item 2 for the founder.
8. Start frame on a reconnect: resolved. It must equal the `Last-Event-ID` sent (MAPPING.md:755; TIDY item 15).
9. Blank lines and line precedence: resolved. Recorded in TIDY item 14 and stated in MAPPING.md:753.
10. `FusedStream`: resolved. MAPPING.md:756 states when `is_terminated` is true.
11. Stale K1 batch row: resolved. MAPPING.md:733 has been rewritten.

## New findings

A. **Rows and TIDY items still say an error ends the stream (item 7).** The stream row (MAPPING.md:756) now says an error is yielded again on every poll and the stream does not end after it. These passages still say the opposite:
   - MAPPING.md:753: "`{"error": ...}` is an `Error::Refused` item, then the end", and "each is the last item". The added sentence "The error ends the reading (the stream row says what is yielded after it)" contradicts these but does not replace them. Also "the stream's only item" for a status other than 200.
   - MAPPING.md:755: "the last failure is the stream's only item"; "`gotoes.error` is an `Error::Refused` item, then the end"; "otherwise it is `Error::Response`, the last item"; "are each the last item".
   - TIDY K2 item 3 ("the stream's only item"), item 7 ("ends the stream with `Error::Transport`"), item 13 and item 15 ("ends the stream with `Error::Response`").

   Each should say that the error ends the reading and is then yielded on every poll, as the stream row says. Otherwise the rows tell the builder and the test writer two different behaviours.

B. **The K1 `Error` row lists the variants without `NotSupported` (item 3).** MAPPING.md:737 still lists `Refused`, `Response`, `Transport`, `Prepare`, `Encode` and `BaseUrl`. Only MAPPING.md:760 says the enum gains `NotSupported(UnsupportedQuery)`. Other K1 rows changed by K2 are marked "(reshaped by slice K2: ...)". This row should get the same treatment, so that the approved row for `gotoes_client::Error` matches the public enum.

C. **The TIDY K2 preamble no longer matches its items (item 7).** It says "Items 1 to 9 are for the founder; the rest are the lead's". Item 1 is now marked "Lead; follows Go".

No other new finding. `UnsupportedQuery`, `UnsupportedReason` and `Error::NotSupported` follow the `BaseUrlError`/`BaseUrlReason` precedent and Rust idiom (private field, reason enum `#[non_exhaustive]` with its reason stated, standard derives, `From` into `Error`).
