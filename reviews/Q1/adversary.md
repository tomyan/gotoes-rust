Commit: a1915e911d09f081b026dc01aabe95c6497e5a08
Verdict: capped

Test-adversary review, round 2 (the last round), of slice Q1. Reviewed: commit a1915e9 and `git diff 8a4c457 a1915e9`. This round checks the round-1 survivors (H, B, C, S2, D2) against the new tests, and tries new wrong implementations of the code changed since round 1:
- the client's resume window, reset when the response opens (`historical.rs`);
- the PostgreSQL buffered event counted only when it reads (`live_stream.rs`, `ordered_reader/live.rs`);
- the rewritten `LiveStream::upper`.

Method: a scratch worktree at a1915e9 under the session scratch directory, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. Each wrong implementation was applied alone and run against the whole suite, `cargo nextest run --workspace --all-targets --no-fail-fast`, under `timeout` (PostgreSQL tests included). The unchanged commit passes: 2923 tests passed. For N2, a test written in the scratch worktree passed on a1915e9 and failed with the wrong implementation. The worktree has been removed.

Two wrong implementations passed: N2, class (a), and N5, class (b). This is round two, so the verdict is capped.

## Round-1 survivors: all refused now

| Survivor | Refused by |
|---|---|
| H, resume ignores `latest_n` under a larger `limit` (also tried with `max` in place of `min`) | `gotoes-client::client resume::given_latest_n_below_the_limit_when_cut_off_then_the_resume_asks_for_latest_n_less_received` (with `max`, also `resume::given_latest_n_and_a_smaller_limit_when_cut_off_then_the_resume_asks_for_the_smaller_less_received`) |
| B, memory live read counts errors against the limit | `gotoes-memorystore limit_tests::given_a_live_read_with_a_limit_when_closed_then_every_poll_is_closed` |
| C, PostgreSQL `at_limit` without `page.is_empty()` | `gotoes-postgres database_tests::live_tests::limit_tests::given_several_rows_below_the_buffer_when_streamed_with_a_limit_then_each_is_delivered` |
| S2, server filter/map count ends only on one more visible event | `gotoes-server routes::limit_tests::given_a_filter_map_when_the_limits_last_event_is_the_last_stored_then_the_stream_ends` |
| D2, `batch_size` without `min(100)` | `gotoes-postgres database_tests::live_tests::limit_tests::given_a_limit_then_a_batch_is_the_smaller_of_100_and_what_remains` (it covers no limit, 250, 100, 30, and 102 less 1 and less 3: a range of sizes) |

## Survivors

### N2. The opening resets the deadline but not the wait: class (a)

`crates/gotoes-client/src/stream/historical.rs`, `Historical::open`:

```diff
             Ok(()) => {
                 // The opening's attempts do not count against a resume.
                 historical.interrupted = None;
-                historical.delay = FIRST_WAIT;
                 Reader::Historical(Box::new(historical))
             }
```

Caught by: none; 2923 passed. `given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed` opens on the first attempt, so `delay` is still 100 ms. In the other tests that retry the opening, an event is yielded before any cut-off, and `yielded` resets `delay`.

With this change, an opening that needed k attempts after a 5xx or no response leaves `delay` at 100 ms × 2^k, up to 5 s. If the first response is then cut off before any event, the first wait of the resume is that inherited delay, not 100 ms, against the rule "waiting 100 ms doubling to 5 s" from the interruption. The opening may use up to `retry_deadline`, so the inherited delay can exceed `retry_deadline`. `may_start` then refuses the resume's first attempt, and the stream yields the cut-off error with no resume at all. A server under strain, which answers 5xx and cuts responses off, gives exactly this sequence.

Leaving out one of the two resets is an easy slip. Before this round the code had neither, so the author has already made a mistake of this kind once.

Confirmed in the scratch worktree. Responses: three 503s, then a response cut off with no event, then `[1]` and done; `retry_deadline` 10 s. The waits on a1915e9 were 100, 200, 400 and 100 ms. With N2 they were 100, 200, 400 and 800 ms.

Test that would refuse it: in `crates/gotoes-client/tests/client/resume.rs`, those responses, asserting that the wait before the fifth request is under 150 ms:

```rust
#[tokio::test(start_paused = true)]
async fn given_an_opening_after_5xx_when_cut_off_before_any_event_then_the_resume_waits_100_ms() {
    let server = Server::start(vec![
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, "{}"),
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, "{}"),
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, "{}"),
        response(&[], false),
        response(&[1], true),
    ])
    .await;
    let settings = Settings::default().with_retry_deadline(Duration::from_secs(10));
    let mut stream = server.client().with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default()).within().await;
    assert_eq!(read(&mut stream).await.expect("read"), [1]);
    let received = server.received();
    let waits: Vec<_> = received.windows(2).map(|p| p[1].at - p[0].at).collect();
    assert!(waits[3] < Duration::from_millis(150), "{waits:?}");
}
```

### N5. An unreadable buffered event counted at the call site: class (b)

`crates/gotoes-postgres/src/live_stream.rs`, `LiveStream::deliver`:

```diff
         let read = event_of(entry);
-        self.table.deliver_at(seq, read.is_ok());
+        self.table.deliver_at(seq, true);
```

Caught by: none; 2923 passed. `given_a_buffered_event_that_does_not_read_then_it_is_not_counted_against_the_limit` calls `OrderedReader::deliver_at` directly with `false`. No test goes through `deliver`, so the value the call site passes is not tested. This change puts back exactly the defect cold found in round 1.

Suppose the buffered entry that does not read is the limit-th event. The stream yields the read error once. It then ends (`None`, `is_terminated` true), where it should yield the error on every poll.

The inputs are outside realistic use. An entry fails to read only when its payload is not UTF-8 or not JSON, which PostgreSQL's `jsonb` does not produce. So this is class (b), not (a).

Test that would refuse it: in `crates/gotoes-postgres/src/live_stream/tests.rs`, or beside the existing test in `database_tests/live_tests/limit_tests.rs`, a `LiveStream` whose reader has limit 1, given a buffered entry that is not JSON (the file's `entry(&[0xff, 0xfe])`) through `deliver`. Assert that `deliver` returns the read error and that `at_limit()` is false afterwards.

## Class (c) survivors

None.

## New wrong implementations the tests refused

- **N1.** `Historical::open` does not reset `interrupted`. Caught by `resume::given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed`.
- **N3.** `OrderedReader::deliver_at` counts whether or not the event read. Caught by `limit_tests::given_a_buffered_event_that_does_not_read_then_it_is_not_counted_against_the_limit`.
- **N4.** `LiveStream::upper` ignores `to_seq` (`limit` alone). Caught by `stream_tests::given_a_to_seq_below_the_floor_then_the_stream_reads_the_table_up_to_it_and_then_waits`.
- **N6.** `LiveStream::upper` takes the larger of the floor and `to_seq`. Caught by the same test as N4.

## Entries for TIDY.md

- `reviews/Q1/adversary.md`, survivor N2, class (a): `Historical::open` can leave out `historical.delay = FIRST_WAIT` and the tests still pass. After an opening that needed retries, a resume before any event waits the doubled delay, not 100 ms, and gives up with no attempt when that delay exceeds `retry_deadline`. Test that would refuse it: `crates/gotoes-client/tests/client/resume.rs`, three 503s, a response cut off with no event, then `[1]` and done; assert that the wait before the fifth request is under 150 ms.
- `reviews/Q1/adversary.md`, survivor N5, class (b): `LiveStream::deliver` can pass `true` to `deliver_at` in place of `read.is_ok()` and the tests still pass, since the test calls `deliver_at` directly. An unreadable buffered event that is the limit-th then ends the stream after one error. Test that would refuse it: in `crates/gotoes-postgres/src/live_stream/tests.rs` (or `database_tests/live_tests/limit_tests.rs`), a stream with limit 1 given a non-JSON buffered entry through `deliver`; assert the read error and `!at_limit()`.
