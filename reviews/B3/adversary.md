Commit: 79113bfaef2920f29140e14ba36aef7285c44d5b
Verdict: capped

Confirm of the round-2 report, slice B3, not a third round (`FACTORY.md` caps the adversary at two). The round-2 report reviewed the merge 9d4c2c2. Commit 79113bf adds three tests to `crates/gotoes-server/src/routes/stream/request_tests.rs`. The merge 3931742 between them brings only the `gotoes-projection` crate from another slice. As briefed, this confirm reran only the two class (a) survivors (1 and 2) and the class (b) survivors 4 and 5. It did not look for new survivors.

Method: each edit was applied alone to the main checkout at 79113bf. Then `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-server --no-fail-fast` was run, and the edit was reverted with `git checkout -- crates`. Baseline: 160 tests, all pass.

## Confirm at 79113bf

| Round 2 | Class | Edit | Now |
|---|---|---|---|
| 1 | (a) | `.head(not_found)` dropped (`n_no_head`) | **refused** by `request_tests::given_head_or_put_on_the_stream_path_then_it_is_not_found_before_any_query` |
| 2 | (a) | `;` checked after unescaping, raw check removed (`n_semicolon_moved`) | **refused** by `request_tests::given_an_escaped_semicolon_in_the_query_then_it_is_part_of_the_value` |
| 2 | (a) | `;` checked after unescaping, raw check kept (`n_semicolon_unescaped`) | **refused** by the same test |
| 3 | (b) | error of the second start read ignored (`n_first_err`) | **still surviving** (not rerun, as briefed; none of the three new tests makes a historical read fail) |
| 4 | (b) | `without_start` leaves `latest_n` (`r1_ws_latest`) | **refused** by `request_tests::given_every_start_selector_and_a_last_event_id_then_each_is_replaced` |
| 5 | (b) | `without_start` leaves `from_time` and `latest_n` (`ws_time_latest`) | **refused** by the same test |
| 5 | (b) | `without_start` leaves `from_interval` and `from_latest_schema_type` (`ws_interval_lst`) | **refused** by the same test |
| 6 | (b) | parameter unescaped before it is split at `=` (`n_unescape_then_split`) | **still surviving** (not rerun, as briefed; none of the three new tests sends an escaped `=` in a name) |

No class (a) survivor remains. Two class (b) survivors remain, 3 and 6, so the verdict is `capped`.

The round-2 report follows unchanged apart from its "Entries for TIDY.md", which now lists only the survivors that remain.

---

# Round-2 report (at 9d4c2c2)

Test adversary, round 2 (the last; `FACTORY.md` caps the adversary at two rounds), slice B3, the stream route `GET /v1/events/stream`. Round 1 reviewed f857f8f. The fixes are in 268f532; the commit reviewed is the merge 9d4c2c2. Behaviour is read from `MAPPING.md` Area S, "The live stream route (slice B3)", and `TIDY.md` "2026-12-05, slice B3", items 1-15.

Method: each wrong implementation was applied alone to the main checkout at 9d4c2c2. Then `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-server --no-fail-fast` was run, and the edit was reverted with `git checkout -- crates`. Baseline: 157 tests, all pass. To check that a survivor changes behaviour, a few probe tests were appended to `request_tests.rs` for that run only (listed below). They were reverted with the edit and are not part of the slice.

## Round-1 survivors

| Round 1 | Edit | Now |
|---|---|---|
| 1 | `MissedTickBehavior::Burst` | caught by `timing_tests::given_a_body_not_read_for_several_intervals_then_one_heartbeat_is_sent_and_the_next_keep_their_times` |
| 2 | `MissedTickBehavior::Delay` | caught by the same test |
| 3 | `self.heartbeat.reset()` at each event | caught by `timing_tests::given_events_more_often_than_the_heartbeat_then_heartbeats_keep_their_interval` |
| 4 | the maximum duration counted from the 200 | caught by `timing_tests::given_a_store_that_answers_slowly_then_the_maximum_duration_is_counted_from_the_request` |
| 5 | the deadline checked after the store's stream | caught by `timing_tests::given_a_store_with_an_event_always_ready_then_the_maximum_duration_still_ends_the_body` |
| 6 | `without_start` forgets one field (six variants) | **5 of 6 are not wrong; `latest_n` still survives.** See survivor 4 and the correction below |
| 7 | `;` not refused | caught by `request_tests::given_a_query_string_that_cannot_be_read_then_it_is_refused_before_any_query` (`x=a;b`) |
| 8 | a sign accepted in an escape | caught by the same test (`%7B%+9%7D`) |
| 9 | a malformed escape kept as a literal `%` | caught by the same test (`%zz=1&query=...`) |
| 10 | split at the last `=` | caught by `request_tests::given_a_query_parameter_then_it_is_read_as_go_reads_a_query_string` (raw `a=b`) |
| 11 | the newest-event read's error ignored | caught by `start_tests::given_a_read_for_the_start_that_fails_then_the_error_is_the_response` |
| 12 | `from_now` read with the request's options | caught by `start_tests::given_from_now_and_a_to_sequence_below_the_newest_match_then_the_stream_ends_at_once` |

**Correction to round 1, item 6.** When `without_start` leaves out any one of `since_sequence`, `from_time`, `from_interval`, `from_now` or `from_latest_schema_type`, the variant is equivalent to the original. The other five fields are still cleared, so `validate` sees at most one selector, and `latest_n` is cleared too. `with_start` then replaces that start. The variant cannot be told apart from the original: a probe with that selector and `Last-Event-ID` gives 200 with or without the edit. Round 1 was wrong to list these five as survivors. Only `latest_n` can be seen alone (survivor 4), and so can a variant that leaves out two fields (survivor 5).

## Survivors, class (a)

1. **`HEAD` served as a `GET`** (`n_no_head`). `server.rs`:
   ```diff
   -            .route("/v1/events/stream", get(stream::<S>).head(not_found))
   +            .route("/v1/events/stream", get(stream::<S>))
   ```
   No test caught it. `TIDY.md` B3 item 14 (added in 268f532) says `HEAD` gets 404 `not_found` with nothing read and no query made. With the edit, `axum` answers `HEAD` as a `GET`. It reads the query, makes the historical reads and the live query, and holds them until the client closes the connection. `request_tests::given_another_method_on_the_stream_path_then_it_is_not_found` sends only `POST`. An author who adds the route with `get(...)` alone makes this mistake, and monitors and link checkers send `HEAD`. A probe (`HEAD /v1/events/stream?query=%7B%7D` expects 404 and `spy.queries()` empty) fails with the edit and passes without it. Test needed: that probe, in `given_another_method_on_the_stream_path_then_it_is_not_found` or beside it.

2. **`;` checked after unescaping, so `%3B` is refused** (`n_semicolon_moved`). `parameter.rs`:
   ```diff
   -        if parameter.contains(';') {
   +        if false {
   ...
            let (name, value) = (unescape(name)?, unescape(value)?);
   +        if name.contains(&b';') || value.contains(&b';') {
   +            return Err(refused("the query string holds `;`"));
   +        }
   ```
   No test caught it. Adding the second check and keeping the first (`n_semicolon_unescaped`) also passed. Go's `parseQuery` looks for `;` in the raw parameter, before unescaping, so `%3B` is accepted. With the edit, any query whose JSON holds `;` in a string is refused with 400. Examples are a namespace or schema type holding `;`. `encodeURIComponent` and Go's `url.QueryEscape` both write that `;` as `%3B`. Every `;` case in the tests is a raw `;`, which both versions refuse. Test needed: in `given_a_query_parameter_then_it_is_read_as_go_reads_a_query_string`, a query whose namespace is `a;b`, encoded as `%3B`, gives 200 and that namespace.

## Survivors, class (b)

3. **The error of the second start read ignored** (`n_first_err`). `start.rs`, `start_after`:
   ```diff
   -            let first = first_seq(store, filters, historical).await?;
   +            let first = first_seq(store, filters, historical).await.unwrap_or(None);
   ```
   No test caught it. This is the twin of round-1 item 11. That item's fix covers only the first read: the scripted store gives its error to the first query, the newest-event read, and the second read finds nothing. If the newest-event read succeeds and the selector's historical read fails (a transient store error), the edit sends 200 with `id: <newest>`. The row says the error should be answered as B1's query route answers it. That start is also wrong: a resume from it skips the events the start selects. It is class (b) like item 11, because only one of the two reads fails. Test needed: a store that answers `Start::LatestN(1)` with an event and refuses the next historical query. With a `from_time` (or `latest_n` 2) start, expect the refusal's status and body.

4. **`without_start` leaves `latest_n`** (`r1_ws_latest`). `stream.rs`:
   ```diff
   -    options.latest_n = None;
   ```
   No test caught it. With `Last-Event-ID`, a `latest_n` above `u32::MAX` is then refused (`LatestNTooLarge`, 400 `invalid_query_options`). Go's `resumeAfter` clears `LatestN`, so Go resumes after the header's sequence. Class (b): the request is refused without the header too, so a client that resumes its own accepted query never sends it. A probe (`{"options": {"latest_n": 5000000000}}` with `Last-Event-ID: 1` expects 200) fails with the edit. Test needed: that case added to `request_tests::given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it` or `given_conflicting_start_selectors_and_a_last_event_id_then_the_resume_replaces_them`.

5. **`without_start` leaves two fields** (`ws_time_latest`, and the same for any two fields where one is `from_time`, `from_interval` or `from_latest_schema_type`). `stream.rs`:
   ```diff
   -    options.from_time = None;
   ...
   -    options.latest_n = None;
   ```
   No test caught it. Two selectors left set (or one with `latest_n`) are refused as `StartSelectorConflict` where Go resumes. The conflict test names only `from_now`, `since_sequence` and `latest_n`, so leaving out two of those three is caught, and other pairs are not. Class (b) for the reason given in item 4. A probe (`from_time` with `latest_n: 2` and `Last-Event-ID: 1` expects 200) fails with the edit. Test needed: one request naming all six start fields, with `latest_n` above `u32::MAX`, and `Last-Event-ID: 1`, expecting 200, `id: 1` and `Start::AfterSeq(1)`. With all six present, every pair is covered, and so is item 4.

6. **The parameter unescaped before it is split at `=`** (`n_unescape_then_split`). `parameter.rs`:
   ```diff
   -        let (name, value) = parameter.split_once('=').unwrap_or((parameter, ""));
   -        let (name, value) = (unescape(name)?, unescape(value)?);
   +        let whole = unescape(parameter)?;
   +        let at = whole.iter().position(|b| *b == b'=').unwrap_or(whole.len());
   +        let (name, value) = (whole[..at].to_vec(), whole.get(at + 1..).unwrap_or_default().to_vec());
   ```
   No test caught it. An escaped `%3D` in a name becomes a separator, so `?query%3D%7B%7D` is read as the query `{}` and opens a stream. Go reads the name `query={}` and refuses the request because it has no `query` parameter. In the same way, `?query%3Dx=1&query=...` no longer has a second `query` parameter. Class (b): no client encodes the `=` that ends a name. A probe (`?query%3D%7B%7D` expects 400) fails with the edit. Test needed: that path added to `given_a_query_string_that_cannot_be_read_then_it_is_refused_before_any_query`.

## Survivors, class (c)

None.

## Passed the suite but not wrong

- `r1_ws_since`, `r1_ws_time`, `r1_ws_interval`, `r1_ws_now`, `r1_ws_lst`: equivalent (see the correction above).
- `n_gt`: `Instant::now() > this.closes_at` in place of `>=`. The difference is one instant, and at that instant the `closing` timer is ready as well.
- `n_hb_interval_uncapped`: `Frames::new` drops `.min(LONGEST_WAIT)` from the interval's period and keeps it on the first tick (`after`). The period is first used when that tick fires, 30 years after the connection opens, so nothing can see the difference. The header (`n_header_uncapped`) and the deadline (`n_after_uncapped`) without the cap are caught by `given_the_longest_durations_then_a_stream_is_served`.
- `n_reached_before_deadline`: `gotoes.stream_end` checked before the deadline. The two differ only when `to_sequence` has been reached and the deadline has passed at the same poll. Which of the two wins is left open there, as Go's `select` leaves it open.

## Caught (new attempts on the changed code)

| Attempt | Edit | Caught by |
|---|---|---|
| n_no_instant_check | deadline read only from the `closing` timer | `given_a_store_with_an_event_always_ready_then_the_maximum_duration_still_ends_the_body` |
| n_no_sleep | deadline read only from the clock (no timer to wake an idle body) | `given_a_store_that_answers_slowly_then_the_maximum_duration_is_counted_from_the_request` |
| n_value_lazy | value unescaped only for `query` (the round-1 code) | `given_a_query_string_that_cannot_be_read_...` (`x=%zz`, `x=%+9`) |
| n_semicolon_query_only | `;` refused only in the `query` parameter | same (`x=a;b`) |
| n_header_uncapped | `GoToES-Heartbeat-Ms` not capped at 30 years | `given_the_longest_durations_then_a_stream_is_served` |
| n_after_uncapped | `after` not capped (instant overflow) | same |

Every edit and probe is reverted, and `git status` shows no change under `crates`. `reviews/B3/cold.md` and `reviews/B3/fidelity.md` show as modified, but other reviewers changed them, not this review.

## Entries for TIDY.md

Updated at 79113bf. Survivors 1, 2, 4 and 5 are refused by the tests that 79113bf adds, and are removed from this list.

- `reviews/B3/adversary.md`, survivor 3, class (b): an error of the selector's historical read (the second start read) ignored, with the newest sequence used as the start, passes. Test that would refuse it: a store that answers the `latest_n` 1 read and refuses the next historical read; a `from_time` start gives the refusal's status and body.
- `reviews/B3/adversary.md`, survivor 6, class (b): a parameter unescaped before it is split at `=` passes. Test that would refuse it: `?query%3D%7B%7D` gives 400 `invalid_request`.
