Commit: abd87e8a794f9136ec6ff78c05f6458904b12ff9
Verdict: pass

Confirm pass of slice K2's cold review. The first round failed at 84961930e14f6e80553ea8b19e19a69671fbffa0 with eight findings. The fixes are in abd87e8; c1d2f48 commits the first-round reports.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at abd87e8 exited 0 ("full gate passed").

## Earlier findings

1. **A `Start::Time` whose UTC form is past the year 9999 panicked.** Resolved.
   - `query.rs` `utc_text` now uses `checked_to_offset` and returns `Error::Encode` when the time has no form in UTC.
   - The new test `query_request::given_a_start_time_after_9999_in_utc_then_it_is_an_encode_error` covers it.
   - I re-ran my scratch probe (`Start::Time(9999-12-31T23:00-05:00)`) against abd87e8. It no longer panics: the stream's first item is the error.
2. **A non-5xx error response whose body could not be read was retried.** Resolved.
   - `live.rs` `connect` now picks `Retry` or `Final` from the status before it reads the body, and applies that choice to a failed read as well. This agrees with section 7 and MAPPING.md:783.
   - Test: `live_errors::given_an_error_response_not_5xx_whose_body_is_not_read_then_it_is_not_made_again`.
3. **A heartbeat header above 2^53 − 1 fell back to 15 s.** Resolved.
   - `connection.rs` `milliseconds` reads digits only as a `u64`, and reads a value too large for a `u64` as `u64::MAX`. That value is then capped at 5 minutes.
   - The unit table in `stream/connection/tests.rs` checks that `9007199254740992` and a 23-digit value give 15 minutes, which is three 5-minute intervals. It checks that 0, a sign, a unit suffix and an empty value give 45 s.
4. **The `Settings` and `Client` docs were stale.** Resolved.
   - `settings.rs` now says what `request_timeout`, `retry_deadline` and `max_response_bytes` mean for a query.
   - The "Retries" section of `client.rs` names the exceptions for a live stream.
   - `QueryStream` has a new "Live streams" section, and it agrees with MAPPING.md:783.
5. **The snapshot stream's position differed from Go without being recorded.** Resolved as a record, as asked. TIDY K2 item 16 names the difference from `postgresstore/snapshot_append.go:71` and gives it to the founder, with A8's item. The snapshot row (MAPPING.md) now states it.
6. **An event frame before the start frame was accepted without record.** Resolved as a record. TIDY K2 item 17 (lead) states the choice. The live row now says that such a frame completes the future and is the first item, and that a control frame of another name read first does not complete it. The code is unchanged and does what the row says.
7. **A last line with no line feed was "cut off".** Resolved.
   - The body's end now calls `Lines::end`, which makes the remaining bytes a line (`historical.rs`, `lines.rs`).
   - TIDY K2 item 18 and the historical row record the choice.
   - Test: `query::given_a_last_line_without_a_line_feed_then_it_is_read_as_a_line`.
   - I checked that the `Lines::end` change keeps the live stream correct:
     - A trailing CR still ends its line.
     - An unended partial frame at the end of the body is still left out, and the connection is treated as closed.
     - After the final line is read, a second end of the body still reports a historical response that is cut off.
8. **`QueryStream`'s `Debug` said "events already read" for a failed stream.** Resolved. `Reader::Failed` now reads "no response: the query was refused or not sent". The stream row now lists that case, and also the `failed` field that `Debug` writes.

## New in abd87e8

I read the rest of the commit's source changes. The only other source change is a constant renamed from `LAST_RETRY_DELAY` to `LONGEST_RETRY_DELAY`. TIDY item 19 records that the client waits on Tokio's clock. Neither adds a public item: the public surface is unchanged since the first round. I found no new finding.
