Commit: f857f8f21ab929dbbf2bba607e5b795b7106b2a5
Verdict: fail

Test adversary, round 1, slice B3 (the stream route `GET /v1/events/stream`). Base fab17f6. Go reference: /home/user/gotoes at d9c89c7, package `sse`. Behaviour read from `MAPPING.md` Area S, "The live stream route (slice B3)", and `TIDY.md` "2026-12-05, slice B3".

Method: each wrong implementation was applied alone to a worktree at f857f8f, then `timeout 600 cargo nextest run -p gotoes-server --no-fail-fast` was run (CARGO_BUILD_JOBS=4), and the edit was reverted. Baseline: 151 tests, all pass. 40 attempts compiled; 19 passed the suite, of which 2 do not change behaviour. Every edit is reverted, and the worktree is clean at f857f8f.

## Survivors, class (a)

1. **Missed heartbeats burst** (forgetting `set_missed_tick_behavior`; tokio's default is `Burst`). `frames.rs`:
   ```diff
   -        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
   +        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Burst);
   ```
   No test caught it. After a client stops reading for several intervals (back-pressure from a slow reader), the response sends one heartbeat for each missed tick in a row. The row says only one is sent, as Go's `time.Ticker` does. Test needed: with paused time (`#[tokio::test(start_paused = true)]`), heartbeat 10 ms, read the start frame, leave the body unread for 35 ms, then check that exactly one heartbeat is ready at once and the next comes at 40 ms.

2. **Missed heartbeats delay the schedule.** `frames.rs`:
   ```diff
   -        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
   +        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
   ```
   No test caught it. After a stall, the next heartbeats are counted from the late one and do not keep their times. This breaks the row's "the next keep their times". The test in item 1 refuses it: the second heartbeat must come at 40 ms, not at 45 ms.

3. **The heartbeat interval restarts at each event.** `frames.rs`, `Frames::frame_for`:
   ```diff
                    self.reached = reaches(Some(seq), self.to_seq);
   +                self.heartbeat.reset();
   ```
   No test caught it. A stream whose events come more often than the heartbeat interval then sends no heartbeats. Go's ticker is never reset (`sse/handler.go:90`), and the row says a heartbeat is written "each time the heartbeat interval passes". Every heartbeat test uses an idle stream. Test needed: with paused time, heartbeat 10 ms, append an event every 6 ms for 30 ms, and expect heartbeats at 10, 20 and 30 ms among the event frames.

4. **The maximum duration counted from the 200, not from the request's arrival.** `stream.rs`, `open`:
   ```diff
            shared.stream.heartbeat,
   -        closes_at,
   +        Instant::now() + shared.stream.max_connection_duration.get(),
   ```
   No test caught it. The connection lasts `max_connection_duration` plus the time of the historical reads and the live query's future, which is up to twice the limit when the store is slow. The row and TIDY B3 item 13 count the limit from the request's arrival. `given_a_store_that_does_not_answer_...` covers only a store that never answers. Test needed: with paused time, a store whose queries answer after 60 ms and a 100 ms limit; the body must end at 100 ms after the request, not at 160 ms.

5. **The deadline checked after the store's stream.** `frames.rs`, `poll_next`: the `closes_at` check moved below the events poll.
   ```diff
   -        if this.closes_at.as_mut().poll(context).is_ready() {
   -            this.ended = true;
   -            return Poll::Ready(None);
   -        }
            if this.reached { ... }
            if let Poll::Ready(item) = this.events.as_mut().poll_next(context) {
                return Poll::Ready(Some(Ok(this.frame_for(item))));
            }
   +        if this.closes_at.as_mut().poll(context).is_ready() {
   +            this.ended = true;
   +            return Poll::Ready(None);
   +        }
            if this.heartbeat.poll_tick(context).is_ready() {
   ```
   No test caught it. While the store's stream has an item ready, the maximum duration is never applied. A first connection over a large backlog, or a busy stream, outlives the limit until the stream goes idle. The duration tests use an idle store. Test needed: a store whose stream always has an event ready, with a short `max_connection_duration`; the body must end, with no final frame, once the limit has passed.

## Survivors, class (b)

6. **`without_start` forgets one field** (six variants, each passed alone). `stream.rs`; each variant deletes one of these lines:
   ```diff
    fn without_start(mut options: QueryRequestOptions) -> QueryRequestOptions {
   -    options.since_sequence = None;            // ws_since
   -    options.from_time = None;                 // ws_time
   -    options.from_interval = None;             // ws_interval
   -    options.from_now = false;                 // ws_now
   -    options.from_latest_schema_type = None;   // ws_lst
   -    options.latest_n = None;                  // ws_latest
        options
    }
   ```
   No test caught any of them. A selector left set is refused by `into_live` only when the request names a second selector (or a value `into_live` refuses), because `with_start` replaces the start afterwards. Go's `resumeAfter` (`sse/query_options.go:40-48`) clears all six before validation, so such a request with `Last-Event-ID` resumes. `given_conflicting_start_selectors_and_a_last_event_id_...` sets `from_now`, `since_sequence` and `latest_n`; any one of them left set is then the only selector. It is class (b) because the request would be refused without the header, so a client resuming its own accepted query never sends it. Test needed: one request naming all six start selectors with `Last-Event-ID: 1`, expecting 200, `id: 1` and `Start::AfterSeq(1)`.

7. **`;` not refused.** `parameter.rs`:
   ```diff
   -        if parameter.contains(';') {
   +        if false {
   ```
   No test caught it. The test's case `query={}; x=1` is refused anyway, because `{};x=1` is not JSON. Go's `ParseQuery` refuses `;` anywhere (TIDY B3 item 3). Test needed: `?query=%7B%7D&x=a;b` gets 400 `invalid_request`.

8. **A sign accepted in an escape.** `parameter.rs`, `hex_byte`:
   ```diff
   -    if !digits.iter().all(u8::is_ascii_hexdigit) {
   +    if false {
   ```
   No test caught it. The test's `%7B%+1%7D` gives `{\x01}`, which is refused as JSON anyway. Test needed: `?query=%7B%+9%7D` (with the edit, `{` TAB `}`, valid JSON) gets 400 `invalid_request`.

9. **A malformed escape kept as a literal `%`.** `parameter.rs`, `unescape`:
   ```diff
                        .and_then(|(digits, after)| Some((hex_byte(digits)?, after)))
   -                    .ok_or_else(|| {
   -                        refused(format!(
   -                            "the query string holds a malformed escape in {text:?}"
   -                        ))
   -                    })?;
   +                    .unwrap_or((b'%', rest));
   ```
   No test caught it. Every malformed-escape case in the test also makes the JSON invalid, or (`q%zzuery=`) leaves no `query` parameter, so it is refused for another reason. Test needed: `?%zz=1&query=%7B%7D` gets 400, or a JSON string holding `%zz`, for example the namespace `100%zz`.

10. **The parameter split at its last `=`.** `parameter.rs`:
    ```diff
    -        let (name, value) = parameter.split_once('=').unwrap_or((parameter, ""));
    +        let (name, value) = parameter.rsplit_once('=').unwrap_or((parameter, ""));
    ```
    No test caught it. A value holding a raw `=` is then read as no `query` parameter (400), where Go splits at the first `=`. Clients encode `=` as `%3D`, hence class (b). Test needed: a `query` value whose JSON holds a raw `=` (for example the namespace `a=b`, with `=` not escaped) gives 200 and that namespace.

11. **An error of the newest-event read ignored.** `start.rs`, `start_after`:
    ```diff
    -            let newest = newest(store, filters).await?;
    +            let newest = newest(store, filters).await.unwrap_or(None);
    ```
    No test caught it. `given_a_read_for_the_start_that_fails_...` uses a store on which every read fails, so the second read returns the error. With the edit, if only the `latest_n` 1 read fails (a transient store error) and the start selects nothing, the start frame says `id: 0` in place of the error response (row: "An error of either historical query is answered as B1's query route answers one"). Test needed: a store that refuses only the `Start::LatestN(1)` historical read, with a `from_time` start that selects nothing, gives that error's status and body.

12. **The `from_now` start read with the request's options.** `start.rs`:
    ```diff
    -        Start::Now => newest(store, filters).await,
    +        Start::Now => first_seq(store, filters, options.clone().with_delivery(Delivery::Historical(HistoricalRead::default())).with_start(Start::LatestN(NonZeroU32::MIN))).await,
    ```
    No test caught it. The row says the `from_now` read carries no `to_sequence`; with the edit it carries it. For `from_now` with a `to_sequence` below the newest match, the start frame names a lower sequence. When no match is at or below `to_sequence`, it sends `id: 0` and the stream stays open where it should end with `gotoes.stream_end`. Test needed: events 1 (`owner-b`), 2 and 3 (`owner-a`); filter `owner-a`, `from_now` and `to_sequence: 1`; expect `id: 3` then `gotoes.stream_end`.

## Survivors, class (c)

None.

## Passed the suite but not wrong

- `f_err_no_one_line`: `error_frame` without `one_line`. `serde_json::to_vec` of an `ErrorBody` never writes a raw line feed or carriage return (strings are escaped), so the output is the same.
- `f_hb_before_events`: the heartbeat polled before the store's stream. The order only matters when both are ready at once, which section 7 and Go (`select`) leave open; with `MissedTickBehavior::Skip` the heartbeat cannot starve the events.

## Caught

| Attempt | Edit | Caught by |
|---|---|---|
| hb_floor | `heartbeat_ms` rounds down | `the_heartbeat_header_is_whole_milliseconds_rounded_up` |
| hb_ceil_secs | rounds up only when `subsec_nanos() != 0` | same, and `given_an_idle_stream_...` |
| start_bound_ge | `seq >= MAX_SEQUENCE` refused | `given_a_start_above_the_protocols_highest_sequence_then_it_is_refused` |
| p_plus | `+` kept | `given_a_query_parameter_then_it_is_read_as_go_reads_a_query_string` |
| p_dup_first / p_dup_last | second `query` ignored / replaces the first | `given_a_query_string_that_cannot_be_read_...` |
| p_name_raw | name not unescaped | `given_a_query_parameter_...` |
| p_noquery_empty | no `query` read as `{}` | `given_a_query_string_that_cannot_be_read_...` |
| t_now_none | `from_now` starts at 0 | `given_from_now_then_the_stream_starts_after_the_newest_event_its_filters_match` |
| t_minus1 | start is the first selected, not one below | the `latest_n`, start-time and `from_latest_schema_type` start tests |
| t_none_zero | 0, not the newest, when none selected | `given_a_start_that_selects_nothing_...` |
| t_newest_nofilter / t_first_nofilter | reads without the filters | the `from_now`, `latest_n` and start-time start tests |
| s_live_from_start | live query from the found start | three start tests |
| s_bound_only_query | the start reads not bounded by the deadline | `given_a_store_that_does_not_answer_...` |
| s_hb_default | header from the default heartbeat | `given_an_idle_stream_...` |
| f_reach_eq | `to_sequence` reached only on equality | `given_a_start_at_or_after_to_sequence_...` |
| f_tick_now | first heartbeat at once | `given_an_idle_stream_...` |
| f_cr_only_lf | carriage return in a schema type allowed | `given_a_schema_type_with_a_line_break_...` |
| f_seq_check_none | no `MAX_SEQUENCE` check on events | `given_a_sequence_above_the_protocols_highest_...` |
| f_no_one_line | event data not on one line | `given_an_error_after_an_event_...` |
| f_data_only | `data` is the payload, not the event object | the frames test and four `live` tests |
| f_close_after_events | deadline check removed | `given_the_maximum_duration_...`, `live::given_the_server_closes_a_connection_...` |
| v_limits_reset_stream / v_stream_reset_limits / v_debug | `with_limits` drops the stream settings / `with_stream_settings` drops the limits / `Debug` leaves out the settings | `given_only_public_items_then_a_router_over_a_store_answers_an_append` |

Three attempts did not compile as first written: an `if let` on the moved `resume`, a struct literal of the non-exhaustive `QueryOptions`, and a field `payload` that `Event` does not have. The last two were rewritten (`t_now_req_opts`, `f_data_only`) and are counted above. The first was dropped, because the bound test already checks both the `since_sequence` and the `Last-Event-ID` path.

## Tests needed (round 1)

- Paused-time heartbeat tests: a stalled reader (items 1, 2) and a busy stream (item 3).
- The maximum duration counted from the request's arrival, with a slow store (item 4), and applied while the store's stream is always ready (item 5).
- A resume with every start selector set (item 6).
- The query-string refusals whose JSON would still be valid: `;` elsewhere, `%+9`, a malformed escape in another parameter's name, and a raw `=` inside the value (items 7-10).
- A store that fails only the newest-event read (item 11).
- `from_now` with a `to_sequence` below the newest match (item 12).
