Commit: 84961930e14f6e80553ea8b19e19a69671fbffa0
Verdict: fail

Cold review of slice K2 (`gotoes-client`: historical query, live stream, `impl EventStore` and `ConsistentSnapshotStore` for `Client`, `UnsupportedQuery`/`UnsupportedReason`). Base ad52644; diff `git diff ad52644 8496193`. Go reference d9c89c7; protocol gotoes-meta fa21491.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at 8496193 exited 0 ("full gate passed").

## Findings

1. **A `Start::Time` whose UTC form is past the year 9999 panics.** `crates/gotoes-client/src/query.rs:147-151` calls `OffsetDateTime::to_offset(UtcOffset::UTC)`. That call panics when the date in UTC is outside the range `time` holds, and the workspace does not turn on `time`'s `large-dates` feature (`cargo tree -e features -i time`). I reproduced it with a scratch binary that calls `Client::query_events` with `Start::Time(9999-12-31T23:00-05:00)`. The result is `panicked at crates/gotoes-client/src/query.rs:149:18: local datetime out of valid range`. MAPPING.md:782 says "a year RFC 3339 cannot write is `Error::Encode`", and so does TIDY K2 item 8. The other crates use `checked_to_offset` for this (`gotoes/src/prepare.rs:230`, `gotoes-protocol/src/time_text.rs:59`). The time can be built with safe code, so this is a panic in library code where the row promises an error. No test covers it.

2. **A non-5xx error response is retried when its body cannot be read.** In `crates/gotoes-client/src/stream/live.rs:178-182`, the error from `read_whole` becomes `Interruption::Retry` whatever the status is. So a 4xx response is made again in either of these cases:
   - its body breaks or is quiet for `request_timeout`;
   - its body is longer than `max_response_bytes` (`exchange.rs:238`, a `ResponseError`).

   While the stream is opening, this goes on until `retry_deadline` and then yields a transport error, not the refusal. After the stream has opened, it goes on without end and yields nothing. PROTOCOL.md section 7 (line 241) says the client "gives up ... when a reconnect is answered with an error response that is not 5xx". The status line has already said which kind of response it is. MAPPING.md:783 says "an error response that is not 5xx [is] an error after which the stream reads nothing more".

3. **A heartbeat header above 2^53 − 1 gets 15 s, not 5 minutes.** `crates/gotoes-client/src/stream/connection.rs:78-87` reads `GoToES-Heartbeat-Ms` with `parse_id` (`stream/frame.rs:127-132`). That function returns `None` for a value above `MAX_SEQUENCE` or above `i64::MAX`, and `None` falls back to `DEFAULT_HEARTBEAT` (15 s). MAPPING.md:783 and TIDY K2 item 6 say something else: an interval that is not an integer of 1 or above is 15 s, and a stated interval above 5 minutes is taken as 5 minutes. A header of `9007199254740992` is an integer above 5 minutes. The code gives it 45 s of allowed silence, where the row says 15 minutes. No test sends a value above the cap (`tests/client/live.rs:261` covers only 0 and non-integers).

4. **The public docs of `Settings` and `Client` were not updated for the streams.**
   - `crates/gotoes-client/src/settings.rs:32-35` says `request_timeout` is "from sending the request to reading the whole response". For a query, MAPPING.md:758 makes it the deadline up to the headers, and then the wait for each piece of the body. A live stream's body has no `request_timeout` at all.
   - `settings.rs:46-47` says "A response body longer than this ... is not read". For a query the bound applies to each line or frame (MAPPING.md:758).
   - `settings.rs:38-39` says no attempt starts once `retry_deadline` has passed. An open live stream reconnects without end (MAPPING.md:783).
   - The "Retries" section of `crates/gotoes-client/src/client.rs:24-34` says "a response, of any status, never is [made again]". A live stream is made again after a 5xx, and after a 200 that closes. The same doc says "Each method sends one request" (`client.rs:18`). The reshaped K1 retries row (MAPPING.md:770) states these exceptions, but the doc does not.

5. **The snapshot stream's position differs from Go.** The builder's stream is `QueryStream::read(events)` (`crates/gotoes-client/src/store.rs:148-150`). Its items come from `stream_event` (`stream.rs:211-212`), which sets `position.seq` to each event's sequence. Go's PostgreSQL store, which PROTOCOL.md follows, gives the builder `stream.NewSliceStream(snapshot)` (`postgresstore/snapshot_append.go:71`). That stream does not set `IncludePosition`, so the position stays 0 (`internal/stream/slice_stream.go:31-39,73-75`). MAPPING.md:154 records this as `None` in Rust. MAPPING.md:785 ("each with the state it was read with") approves the client's form, and slice M2's memory store does the same (`gotoes-memorystore/src/stream.rs`, `offline`). It is still a difference from Go that no row or TIDY item names as one. It should be named as a difference and go to the founder, or be brought into line with Go.

6. **An event frame before the start frame is accepted.** PROTOCOL.md section 7 (line 216) says the server "must send one frame holding only `id:` ... before any event frame". In `Live::open` (`stream/live.rs:74-81`), an event frame that comes before any start frame is accepted and becomes the first item. `Live::event` (`live.rs:234`) checks the `id` only against a `last_id` that is still `None`. The input is accepted without being recognised, and this is not among the choices in TIDY K2. The row and TIDY item 4 say the future completes on "the first frame that is not a comment (the start frame)". In the code, a control frame of another name before the start frame does not complete it (`live.rs:76`), while an event frame does.

7. **A historical response whose last line has no line feed is "cut off".** In `crates/gotoes-client/src/stream/historical.rs:83-86`, when the body ends, the bytes after the last line feed are not read. A body ending `{"done":true}` with no trailing `\n` is therefore `Error::Response` ("cut off"). Section 6 says only "one JSON value per line" and "a response that ends with neither line was cut off". Whether a final line needs its terminator is left open, and the slice decided it without a TIDY item (item 14 covers blank lines only). No test covers it.

8. **`QueryStream`'s `Debug` says "events already read" for a stream that read nothing.** `Reader::reads` (`crates/gotoes-client/src/stream.rs:62-66`) returns "events already read" for `Reader::Failed`. That is the reader of a query refused before sending (`UnsupportedQuery`, `EncodeError`), of a historical query answered with an error status, and of a live stream that failed to open. MAPPING.md:784 says `Debug` shows whether the stream "reads a historical response, a live stream or events already read". For these streams it reports the wrong one.

## Checked and found consistent

- The public items (`public-items.txt`, `public-surface.txt`) match the K2 rows and the reshaped K1 rows. The inherent `add_event`, `append_batch`, `event_by_seq` and `wait_for_sequence` are removed, and `health` stays.
- `UnsupportedQuery` (private field, not `#[non_exhaustive]`, with the reason in its row) and `UnsupportedReason` (`#[non_exhaustive]`, `Copy`, `Hash`) are as their row says. Their Display, `StoreError` kind, and `Error::NotSupported` with `From` are also as the row says.
- The request object of section 6: owners, namespace, aggregate type (an empty string is a value), lists, every start selector, `to_sequence`, and `from_primary`/`at_least_sequence` only for a historical read. An unknown `Start` or `Delivery` is refused. The interval is rounded up and saturates. The percent-encoding is of the unreserved set.
- Historical lines: last value wins, blank lines are skipped, and the event > done > error precedence holds. A non-200 status and a wrong `Content-Type` each give one error. An error line is a `Refusal` with status 200.
- Frames: CR, LF and CRLF line ends, a CR split across reads, the frame size bound, and an unknown control frame is skipped. `gotoes.error` is a refusal. An event `id` must be above the last id and must agree with the event's sequence and schema type. A resumed start frame must equal `Last-Event-ID`.
- `QueryStream` yields an error again on every poll, `is_terminated` is true only after `None`, and dropping it drops the connection.
- `append_event_from_snapshot` reads the snapshot whole from the primary, calls the builder once, and maps the errors as the row says.
- No `#[allow]` or new `#[expect]` was added.
